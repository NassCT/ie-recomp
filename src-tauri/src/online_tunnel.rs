//! Local WebSocket tunnel for IE1 online play (roadmap 5.2).
//!
//! The DS engine speaks RFC 6455 itself but has no TLS: it accepts `ws://` only to a loopback
//! host and expects the launcher to carry the connection to the real `wss://` server (engine
//! `docs/online/IE1-PROTOCOL.md`, section 2, « local launcher TLS proxy »). This module listens on
//! `127.0.0.1:<free port>`, takes the game's HTTP upgrade request for the gateway path only,
//! rewrites its `Host` for the server, opens the TLS connection (rustls, the system's root
//! certificates, the same as the launcher's HTTPS requests) and then copies bytes both ways until
//! one side closes. The one-time ticket travels inside the WebSocket and is never read here.
//!
//! It also answers the game's ticket refresh itself (`GET /v1/online/ticket-refresh`, engine
//! `docs/online/IE1-RECONNECT.md`): after a drop, the game asks for a new one-time ticket with the
//! per-launch key it was given (`NTR_ONLINE_TICKET_KEY`), and the launcher, which holds the
//! account, gets it from the server. Neither the key nor a ticket is ever logged. With the same key
//! the game asks for the friends list and a few actions (`/v1/online/social`, engine
//! `docs/online/IE1-SOCIAL.md`), answered by `account::online_game_social`.

use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
#[cfg(test)]
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, OnceLock, TryLockError};
use std::time::{Duration, Instant};

#[path = "online_tunnel_lifetime.rs"]
mod lifetime;
use lifetime::{ConnectionLease, TunnelLifetime};

const MAX_HEAD_BYTES: usize = 8 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const HEAD_TIMEOUT: Duration = Duration::from_secs(10);

/// The path the game asks a new ticket on; never forwarded to the server.
pub const TICKET_REFRESH_PATH: &str = "/v1/online/ticket-refresh";
/// The path of the game's friends, blocks and reports; never forwarded to the server.
pub const SOCIAL_PATH: &str = "/v1/online/social";
/// The game's questions are a few hundred bytes.
const MAX_SOCIAL_BODY: usize = 8 * 1024;
/// At most one ticket refresh per this interval (the game asks far less often).
const TICKET_REFRESH_INTERVAL: Duration = Duration::from_secs(1);

/// What the tunnel answers a ticket refresh with: the server's status and JSON body as they are,
/// or that the account is gone (`401`), or that the server cannot be reached (`503`).
pub use crate::account::TicketRefresh;

type Social = dyn Fn(Option<&[u8]>) -> (u16, Vec<u8>) + Send + Sync;

/// The game's ticket refresh: the per-launch key and how to get a ticket from the server.
#[derive(Clone)]
pub struct TicketRefresher {
    key: Arc<str>,
    fetch: Arc<dyn Fn() -> TicketRefresh + Send + Sync>,
    last: Arc<Mutex<Option<Instant>>>,
    social: Option<Arc<Social>>,
}

impl TicketRefresher {
    /// A refresher with a fresh random key (32 bytes from the system, in hex).
    pub fn new(fetch: impl Fn() -> TicketRefresh + Send + Sync + 'static) -> Self {
        use rand_core06::{OsRng, RngCore};
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        bytes.fill(0);
        Self::with_key(key, fetch)
    }

    fn with_key(key: String, fetch: impl Fn() -> TicketRefresh + Send + Sync + 'static) -> Self {
        Self { key: key.into(), fetch: Arc::new(fetch), last: Arc::new(Mutex::new(None)), social: None }
    }

    /// Also answers the game's friends, blocks and reports (`None`: the lists, else one action).
    pub fn with_social(mut self, answer: impl Fn(Option<&[u8]>) -> (u16, Vec<u8>) + Send + Sync + 'static) -> Self {
        self.social = Some(Arc::new(answer));
        self
    }

    fn knows(&self, head: &str) -> bool {
        bearer_of(head).is_some_and(|k| same_secret(k.as_bytes(), self.key.as_bytes()))
    }

    /// The key given to the game (`NTR_ONLINE_TICKET_KEY`).
    pub fn key(&self) -> &str {
        &self.key
    }
}

impl std::fmt::Debug for TicketRefresher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TicketRefresher { key: <hidden> }")
    }
}

/// Compares two secrets in a time that does not depend on where they differ.
fn same_secret(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The `Authorization: Bearer` value of a request head, if any.
fn bearer_of(head: &str) -> Option<&str> {
    head.split("\r\n").skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        if !name.trim().eq_ignore_ascii_case("authorization") {
            return None;
        }
        let value = value.trim();
        let (scheme, token) = value.split_once(' ')?;
        scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
    })
}

fn reason_of(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Content Too Large",
        429 => "Too Many Requests",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

/// A complete HTTP answer with a JSON body (empty body: no content type).
fn http_answer(status: u16, body: &[u8], extra: &str) -> Vec<u8> {
    let kind = if body.is_empty() { "" } else { "Content-Type: application/json\r\n" };
    let mut out = format!(
        "HTTP/1.1 {status} {}\r\n{kind}{extra}Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        reason_of(status),
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(body);
    out
}

/// The answer to a ticket-refresh request head (the caller already checked its path).
pub fn answer_ticket_refresh(head: &[u8], refresher: &TicketRefresher) -> Vec<u8> {
    answer_ticket_refresh_active(head, refresher, || true)
}

fn answer_ticket_refresh_active(head: &[u8], refresher: &TicketRefresher, active: impl Fn() -> bool) -> Vec<u8> {
    let text = std::str::from_utf8(head).unwrap_or("");
    if !text.starts_with("GET ") {
        return http_answer(405, b"", "Allow: GET\r\n");
    }
    if !refresher.knows(text) {
        return http_answer(401, b"", "");
    }
    // A one-time ticket request can take several seconds on a weak connection.
    // Do not request another while it is outstanding, even after the cooldown.
    // A concurrent retry gets the existing retry response, rather than queueing
    // behind a request whose ticket it could inadvertently replace.
    let mut last = match refresher.last.try_lock() {
        Ok(lock) => lock,
        Err(TryLockError::Poisoned(e)) => e.into_inner(),
        Err(TryLockError::WouldBlock) => return http_answer(429, b"", "Retry-After: 1\r\n"),
    };
    if last.is_some_and(|t| t.elapsed() < TICKET_REFRESH_INTERVAL) {
        return http_answer(429, b"", "Retry-After: 1\r\n");
    }
    if !active() { return http_answer(503, b"", ""); }
    let answer = match (refresher.fetch)() {
        TicketRefresh::Server { status, body } => http_answer(status, &body, ""),
        TicketRefresh::SignedOut => http_answer(401, b"", ""),
        TicketRefresh::Unavailable => http_answer(503, b"", ""),
    };
    *last = Some(Instant::now());
    answer
}

/// The length of a request's body, from its head.
fn content_length(head: &str) -> Option<usize> {
    head.split("\r\n").skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case("content-length").then(|| value.trim().parse().ok())?
    })
}

/// The answer to a request on [`SOCIAL_PATH`]; the body is read from `more` after what came with
/// the head (`rest`), only once the key is right.
pub fn answer_social(head: &[u8], rest: Vec<u8>, more: &mut impl Read, refresher: &TicketRefresher) -> io::Result<Vec<u8>> {
    answer_social_active(head, rest, more, refresher, || true)
}

fn answer_social_active(head: &[u8], rest: Vec<u8>, more: &mut impl Read, refresher: &TicketRefresher, active: impl Fn() -> bool) -> io::Result<Vec<u8>> {
    let text = std::str::from_utf8(head).unwrap_or("");
    let Some(social) = &refresher.social else { return Ok(http_answer(404, b"", "")) };
    if !refresher.knows(text) {
        return Ok(http_answer(401, b"", ""));
    }
    let (status, body) = if text.starts_with("GET ") {
        if !active() { return Ok(http_answer(503, b"", "")); }
        social(None)
    } else if text.starts_with("POST ") {
        let len = content_length(text).unwrap_or(0);
        if len > MAX_SOCIAL_BODY {
            return Ok(http_answer(413, b"", ""));
        }
        let mut ask = rest;
        ask.truncate(len);
        let have = ask.len();
        ask.resize(len, 0);
        more.read_exact(&mut ask[have..])?;
        if !active() { return Ok(http_answer(503, b"", "")); }
        social(Some(&ask))
    } else {
        return Ok(http_answer(405, b"", "Allow: GET, POST\r\n"));
    };
    Ok(http_answer(status, &body, ""))
}

/// The path of a request head (without its query), if the request line is well formed.
fn path_of(head: &[u8]) -> Option<&str> {
    let line = std::str::from_utf8(head).ok()?.split("\r\n").next()?;
    let target = line.split(' ').nth(1)?;
    target.split('?').next()
}

/// Where the tunnel goes: the account server's host, its port, and whether it speaks TLS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    pub host: String,
    pub port: u16,
    pub tls: bool,
}

/// The server to reach, from the launcher's validated server address (`https://host[:port]`, or
/// `http://` on a loopback host for a local development server).
pub fn upstream_of(base_url: &str) -> Result<Upstream, String> {
    let url = reqwest::Url::parse(base_url.trim()).map_err(|e| e.to_string())?;
    let host = url.host_str().ok_or("server address without host")?.trim_matches(['[', ']']).to_string();
    let tls = match url.scheme() {
        "https" => true,
        "http" if is_loopback_host(&host) => false,
        other => return Err(format!("unsupported server scheme {other}")),
    };
    let port = url.port_or_known_default().ok_or("server address without port")?;
    Ok(Upstream { host, port, tls })
}

fn is_loopback_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

/// A running tunnel; dropping it stops admission and closes active transports.
pub struct Tunnel {
    port: u16,
    lifetime: Arc<TunnelLifetime>,
}

impl Tunnel {
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The address given to the game (`NTR_ONLINE_SERVER`).
    pub fn ws_url(&self, ws_path: &str) -> String {
        format!("ws://127.0.0.1:{}{}", self.port, ws_path)
    }

    /// The address the game asks a new ticket on (`NTR_ONLINE_TICKET_URL`).
    pub fn ticket_refresh_url(&self) -> String {
        format!("http://127.0.0.1:{}{}", self.port, TICKET_REFRESH_PATH)
    }

    /// The address of the game's friends, blocks and reports (`NTR_ONLINE_SOCIAL_URL`).
    pub fn social_url(&self) -> String {
        format!("http://127.0.0.1:{}{}", self.port, SOCIAL_PATH)
    }

    pub fn stop(&self) {
        if self.lifetime.stop() {
            // Wakes the accept loop so it sees the flag.
            let _ = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], self.port)), Duration::from_millis(300));
        }
    }
}

impl Drop for Tunnel {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Starts the tunnel for the gateway path `ws_path` (`/v1/online/ws`), answering the game's
/// ticket refresh with `refresher` when given.
pub fn start(upstream: Upstream, ws_path: &str, refresher: Option<TicketRefresher>) -> io::Result<Tunnel> {
    if !ws_path.starts_with('/') || ws_path.contains(['\r', '\n', ' ']) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad gateway path"));
    }
    let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))?;
    let port = listener.local_addr()?.port();
    let lifetime = Arc::new(TunnelLifetime::default());
    let serving = lifetime.clone();
    let ws_path = ws_path.to_string();
    let upstream = Arc::new(upstream);
    std::thread::spawn(move || {
        for conn in listener.incoming() {
            if !serving.running() {
                break;
            }
            let Ok(game) = conn else { continue };
            if !game.peer_addr().is_ok_and(|a| a.ip().is_loopback()) {
                continue;
            }
            let Ok(Some(lease)) = serving.register(&game) else { continue };
            let (upstream, ws_path, refresher) = (upstream.clone(), ws_path.clone(), refresher.clone());
            std::thread::spawn(move || {
                if let Err(e) = handle(game, &upstream, &ws_path, refresher.as_ref(), &lease) {
                    if lease.active() { eprintln!("[online] tunnel connection ended: {e}"); }
                }
            });
        }
    });
    Ok(Tunnel { port, lifetime })
}

/// Reads the game's HTTP request head (up to the blank line). Returns the head and any bytes
/// read past it.
fn read_head(game: &mut TcpStream) -> io::Result<(Vec<u8>, Vec<u8>)> {
    read_head_for(game, HEAD_TIMEOUT)
}

fn read_head_for(game: &mut TcpStream, timeout: Duration) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let deadline = Instant::now() + timeout;
    let mut data = Vec::with_capacity(1024);
    let mut buf = [0u8; 1024];
    loop {
        if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            if end + 4 > MAX_HEAD_BYTES {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "request head too large"));
            }
            let rest = data.split_off(end + 4);
            return Ok((data, rest));
        }
        if data.len() >= MAX_HEAD_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "request head too large"));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "request head timed out"));
        }
        game.set_read_timeout(Some(remaining))?;
        let want = (MAX_HEAD_BYTES - data.len()).min(buf.len());
        let n = game.read(&mut buf[..want])?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "game closed before its request"));
        }
        data.extend_from_slice(&buf[..n]);
    }
}

/// For a local authenticated social body, use an absolute read deadline too.
/// A client dripping bytes cannot keep a handler alive until session exit.
struct RequestBody<'a> {
    game: &'a mut TcpStream,
    deadline: Instant,
    lease: &'a ConnectionLease,
}

impl Read for RequestBody<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.lease.ensure_active()?;
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() { return Err(io::ErrorKind::TimedOut.into()); }
        self.game.set_read_timeout(Some(remaining))?;
        self.game.read(buf)
    }
}

/// The request for the server: the same request line and headers, with the server's `Host`.
/// Only `GET <ws_path>` (optionally with a query) is let through.
pub fn rewrite_head(head: &[u8], upstream: &Upstream, ws_path: &str) -> Result<Vec<u8>, &'static str> {
    let text = std::str::from_utf8(head).map_err(|_| "request head is not text")?;
    let mut lines = text.split("\r\n");
    let request_line = lines.next().ok_or("empty request")?;
    let mut parts = request_line.split(' ');
    let (method, target, version) = (parts.next(), parts.next(), parts.next());
    if method != Some("GET") || parts.next().is_some() || !version.is_some_and(|v| v.starts_with("HTTP/1.")) {
        return Err("not a WebSocket upgrade request");
    }
    let target = target.unwrap_or("");
    let path = target.split('?').next().unwrap_or("");
    if path != ws_path {
        return Err("only the online gateway goes through the tunnel");
    }
    let default_port = if upstream.tls { 443 } else { 80 };
    let host = if upstream.host.contains(':') { format!("[{}]", upstream.host) } else { upstream.host.clone() };
    let host = if upstream.port == default_port { host } else { format!("{host}:{}", upstream.port) };
    let mut out = format!("{request_line}\r\nHost: {host}\r\n");
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let name = line.split(':').next().unwrap_or("").trim();
        if name.eq_ignore_ascii_case("host") {
            continue;
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out.push_str("\r\n");
    Ok(out.into_bytes())
}

fn connect(upstream: &Upstream, lease: &ConnectionLease) -> io::Result<TcpStream> {
    lease.ensure_active()?;
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    let mut last = io::Error::new(io::ErrorKind::NotFound, "server address not found");
    for addr in (upstream.host.as_str(), upstream.port).to_socket_addrs()? {
        lease.ensure_active()?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() { return Err(io::ErrorKind::TimedOut.into()); }
        match TcpStream::connect_timeout(&addr, remaining) {
            Ok(s) => {
                let _ = s.set_nodelay(true);
                return Ok(s);
            }
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn handle(mut game: TcpStream, upstream: &Upstream, ws_path: &str, refresher: Option<&TicketRefresher>, lease: &ConnectionLease) -> io::Result<()> {
    lease.ensure_active()?;
    let _ = game.set_nodelay(true);
    let (head, rest) = read_head(&mut game)?;
    lease.ensure_active()?;
    game.set_write_timeout(Some(HEAD_TIMEOUT))?;
    if path_of(&head) == Some(TICKET_REFRESH_PATH) {
        let answer = match refresher {
            Some(r) => answer_ticket_refresh_active(&head, r, || lease.active()),
            None => http_answer(404, b"", ""),
        };
        lease.ensure_active()?;
        game.write_all(&answer)?;
        let _ = game.flush();
        let _ = game.shutdown(std::net::Shutdown::Both);
        return Ok(());
    }
    if path_of(&head) == Some(SOCIAL_PATH) {
        let answer = match refresher {
            Some(r) => {
                let mut body = RequestBody { game: &mut game, deadline: Instant::now() + HEAD_TIMEOUT, lease };
                answer_social_active(&head, rest, &mut body, r, || lease.active())?
            }
            None => http_answer(404, b"", ""),
        };
        lease.ensure_active()?;
        game.write_all(&answer)?;
        let _ = game.flush();
        let _ = game.shutdown(std::net::Shutdown::Both);
        return Ok(());
    }
    let request = match rewrite_head(&head, upstream, ws_path) {
        Ok(r) => r,
        Err(why) => {
            let _ = game.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return Err(io::Error::new(io::ErrorKind::InvalidData, why));
        }
    };
    let server = match connect(upstream, lease) {
        Ok(s) => s,
        Err(e) => {
            let _ = game.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return Err(e);
        }
    };
    lease.attach_upstream(&server)?;
    lease.ensure_active()?;
    game.set_read_timeout(None)?;
    game.set_write_timeout(None)?;
    let mut first = request;
    first.extend_from_slice(&rest);
    if upstream.tls {
        pump_tls(game, server, &upstream.host, &first, lease)
    } else {
        pump_plain(game, server, &first)
    }
}

fn pump_plain(game: TcpStream, mut server: TcpStream, first: &[u8]) -> io::Result<()> {
    server.write_all(first)?;
    let (mut game_r, mut server_w) = (game.try_clone()?, server.try_clone()?);
    let up = std::thread::spawn(move || {
        let _ = io::copy(&mut game_r, &mut server_w);
        let _ = server_w.shutdown(std::net::Shutdown::Write);
    });
    let (mut server_r, mut game_w) = (server, game);
    let _ = io::copy(&mut server_r, &mut game_w);
    let _ = game_w.shutdown(std::net::Shutdown::Both);
    let _ = up.join();
    Ok(())
}

fn tls_config() -> io::Result<Arc<rustls::ClientConfig>> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut roots = rustls::RootCertStore::empty();
            let found = rustls_native_certs::load_native_certs();
            let (added, _) = roots.add_parsable_certificates(found.certs);
            if added == 0 {
                return Err("no root certificate found on this system".to_string());
            }
            // ring, as reqwest uses here (its post-quantum-ready successor needs aws-lc, a C build).
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map(|b| Arc::new(b.with_root_certificates(roots).with_no_client_auth()))
                .map_err(|e| e.to_string())
        })
        .clone()
        .map_err(io::Error::other)
}

fn would_block(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted)
}

/// Writes everything to a non-blocking socket, waiting while its buffer is full (10 s at most).
fn write_all_nb(out: &mut TcpStream, mut data: &[u8], lease: &ConnectionLease) -> io::Result<()> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !data.is_empty() {
        lease.ensure_active()?;
        match out.write(data) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => data = &data[n..],
            Err(e) if would_block(&e) && Instant::now() < deadline => std::thread::sleep(Duration::from_millis(1)),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// One thread drives both directions over non-blocking sockets (a rustls connection cannot be
/// shared between two threads).
fn pump_tls(mut game: TcpStream, mut sock: TcpStream, host: &str, first: &[u8], lease: &ConnectionLease) -> io::Result<()> {
    let name = rustls::pki_types::ServerName::try_from(host.to_string())
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    let mut conn = rustls::ClientConnection::new(tls_config()?, name).map_err(io::Error::other)?;
    sock.set_read_timeout(Some(CONNECT_TIMEOUT))?;
    sock.set_write_timeout(Some(CONNECT_TIMEOUT))?;
    while conn.is_handshaking() {
        lease.ensure_active()?;
        conn.complete_io(&mut sock)?;
    }
    conn.writer().write_all(first)?;
    sock.set_read_timeout(None)?;
    sock.set_write_timeout(None)?;
    game.set_nonblocking(true)?;
    sock.set_nonblocking(true)?;
    let mut buf = vec![0u8; 16 * 1024];
    let mut game_open = true;
    loop {
        lease.ensure_active()?;
        let mut idle = true;
        // Let pending encrypted bytes drain first. If the upstream is slow,
        // applying TCP backpressure to the game keeps rustls' bounded send
        // buffer from filling and rejecting an otherwise valid write.
        if game_open && !conn.wants_write() {
            match game.read(&mut buf) {
                Ok(0) => {
                    game_open = false;
                    conn.send_close_notify();
                }
                Ok(n) => {
                    conn.writer().write_all(&buf[..n])?;
                    idle = false;
                }
                Err(e) if would_block(&e) => {}
                Err(e) => return Err(e),
            }
        }
        while conn.wants_write() {
            lease.ensure_active()?;
            match conn.write_tls(&mut sock) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(_) => idle = false,
                Err(e) if would_block(&e) => break,
                Err(e) => return Err(e),
            }
        }
        if !game_open && !conn.wants_write() {
            return Ok(());
        }
        let mut server_eof = false;
        match conn.read_tls(&mut sock) {
            Ok(0) => server_eof = true,
            Ok(_) => idle = false,
            Err(e) if would_block(&e) => {}
            Err(e) => return Err(e),
        }
        conn.process_new_packets().map_err(io::Error::other)?;
        loop {
            match conn.reader().read(&mut buf) {
                Ok(0) => {
                    let _ = game.shutdown(std::net::Shutdown::Both);
                    return Ok(());
                }
                Ok(n) => {
                    write_all_nb(&mut game, &buf[..n], lease)?;
                    idle = false;
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => {
                    let _ = game.shutdown(std::net::Shutdown::Both);
                    return Err(e);
                }
            }
        }
        if server_eof {
            let _ = game.shutdown(std::net::Shutdown::Both);
            return Ok(());
        }
        if idle {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_from_server_address() {
        assert_eq!(
            upstream_of("https://api.example.org").unwrap(),
            Upstream { host: "api.example.org".into(), port: 443, tls: true }
        );
        assert_eq!(
            upstream_of("https://api.example.org:8443/").unwrap(),
            Upstream { host: "api.example.org".into(), port: 8443, tls: true }
        );
        assert_eq!(
            upstream_of("http://127.0.0.1:8080").unwrap(),
            Upstream { host: "127.0.0.1".into(), port: 8080, tls: false }
        );
        assert!(upstream_of("http://api.example.org").is_err(), "plaintext only to a loopback server");
        assert!(upstream_of("ftp://127.0.0.1").is_err());
    }

    #[test]
    fn head_rewrite_sets_the_server_host_and_refuses_other_paths() {
        let up = Upstream { host: "api.example.org".into(), port: 443, tls: true };
        let head = b"GET /v1/online/ws HTTP/1.1\r\nHost: 127.0.0.1:5000\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: abc\r\nSec-WebSocket-Version: 13\r\n\r\n";
        let out = String::from_utf8(rewrite_head(head, &up, "/v1/online/ws").unwrap()).unwrap();
        assert!(out.starts_with("GET /v1/online/ws HTTP/1.1\r\nHost: api.example.org\r\n"), "{out}");
        assert!(!out.contains("127.0.0.1"));
        assert!(out.contains("Sec-WebSocket-Key: abc\r\n"));
        assert!(out.ends_with("\r\n\r\n"));
        let dev = Upstream { host: "127.0.0.1".into(), port: 8080, tls: false };
        let out = String::from_utf8(rewrite_head(head, &dev, "/v1/online/ws").unwrap()).unwrap();
        assert!(out.contains("Host: 127.0.0.1:8080\r\n"));
        assert!(rewrite_head(b"GET /v1/me HTTP/1.1\r\nHost: x\r\n\r\n", &up, "/v1/online/ws").is_err());
        assert!(rewrite_head(b"POST /v1/online/ws HTTP/1.1\r\n\r\n", &up, "/v1/online/ws").is_err());
        assert!(rewrite_head(b"GET /v1/online/ws/../x HTTP/1.1\r\n\r\n", &up, "/v1/online/ws").is_err());
    }

    #[test]
    fn plain_tunnel_carries_bytes_both_ways_with_the_server_host() {
        // A stand-in for the server: checks the rewritten request, answers the upgrade, echoes.
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let server_port = server.local_addr().unwrap().port();
        let server_thread = std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let (head, _) = read_head(&mut s).unwrap();
            let head = String::from_utf8(head).unwrap();
            assert!(head.contains(&format!("Host: 127.0.0.1:{server_port}\r\n")), "{head}");
            s.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\r\n").unwrap();
            let mut buf = [0u8; 5];
            s.read_exact(&mut buf).unwrap();
            assert_eq!(&buf, b"hello");
            s.write_all(b"world").unwrap();
        });
        let tunnel = start(Upstream { host: "127.0.0.1".into(), port: server_port, tls: false }, "/v1/online/ws", None).unwrap();
        let mut game = TcpStream::connect(("127.0.0.1", tunnel.port())).unwrap();
        game.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        game.write_all(b"GET /v1/online/ws HTTP/1.1\r\nHost: 127.0.0.1\r\nUpgrade: websocket\r\n\r\n").unwrap();
        let (answer, rest) = read_head(&mut game).unwrap();
        assert!(String::from_utf8(answer).unwrap().starts_with("HTTP/1.1 101"));
        assert!(rest.is_empty());
        game.write_all(b"hello").unwrap();
        let mut buf = [0u8; 5];
        game.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"world");
        server_thread.join().unwrap();
        assert!(tunnel.ws_url("/v1/online/ws").starts_with("ws://127.0.0.1:"));

        // Another path is answered 404 by the tunnel itself.
        let mut other = TcpStream::connect(("127.0.0.1", tunnel.port())).unwrap();
        other.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        other.write_all(b"GET /v1/me HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut answer = String::new();
        let _ = other.read_to_string(&mut answer);
        assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
        tunnel.stop();
    }

    fn ask(port: u16, head: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(head.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn same_secret_compares_whole_values() {
        assert!(same_secret(b"abcd", b"abcd"));
        assert!(!same_secret(b"abcd", b"abce"));
        assert!(!same_secret(b"abcd", b"abc"));
        assert!(!same_secret(b"", b"a"));
    }

    #[test]
    fn refresher_key_is_random_hex_of_32_bytes_and_hidden_from_debug() {
        let a = TicketRefresher::new(|| TicketRefresh::Unavailable);
        let b = TicketRefresher::new(|| TicketRefresh::Unavailable);
        assert_eq!(a.key().len(), 64);
        assert!(a.key().bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a.key(), b.key());
        assert!(!format!("{a:?}").contains(a.key()));
    }

    #[test]
    fn ticket_refresh_checks_the_key_and_returns_the_server_answer_verbatim() {
        let calls = Arc::new(Mutex::new(0u32));
        let counted = calls.clone();
        let r = TicketRefresher::with_key("k3y".into(), move || {
            *counted.lock().unwrap() += 1;
            TicketRefresh::Server { status: 200, body: br#"{"status":"admitted","ticket":"iet_x","ws_path":"/v1/online/ws"}"#.to_vec() }
        });
        let get = |auth: &str| format!("GET /v1/online/ticket-refresh HTTP/1.1\r\nHost: 127.0.0.1\r\n{auth}\r\n");
        // No key, a wrong key, another scheme: 401, and the server is not asked.
        for auth in ["", "Authorization: Bearer nope\r\n", "Authorization: Basic k3y\r\n", "Authorization: Bearer k3y0\r\n"] {
            let a = String::from_utf8(answer_ticket_refresh(get(auth).as_bytes(), &r)).unwrap();
            assert!(a.starts_with("HTTP/1.1 401 "), "{a}");
        }
        assert_eq!(*calls.lock().unwrap(), 0);
        let post = answer_ticket_refresh(b"POST /v1/online/ticket-refresh HTTP/1.1\r\nAuthorization: Bearer k3y\r\n\r\n", &r);
        assert!(String::from_utf8(post).unwrap().starts_with("HTTP/1.1 405 "));
        let a = String::from_utf8(answer_ticket_refresh(get("authorization: bearer k3y\r\n").as_bytes(), &r)).unwrap();
        assert!(a.starts_with("HTTP/1.1 200 OK\r\n"), "{a}");
        assert!(a.contains("Connection: close\r\n"));
        assert!(a.ends_with(concat!("\r\n\r\n", r#"{"status":"admitted","ticket":"iet_x","ws_path":"/v1/online/ws"}"#)), "{a}");
        let body_len = a.split("\r\n\r\n").nth(1).unwrap().len();
        assert!(a.contains(&format!("Content-Length: {body_len}\r\n")));
        // A second ask within a second is refused without asking the server.
        let a = String::from_utf8(answer_ticket_refresh(get("Authorization: Bearer k3y\r\n").as_bytes(), &r)).unwrap();
        assert!(a.starts_with("HTTP/1.1 429 "), "{a}");
        assert_eq!(*calls.lock().unwrap(), 1);
    }

    #[test]
    fn ticket_refresh_is_single_flight_and_cools_down_after_completion() {
        use std::sync::mpsc;
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let release_rx = Mutex::new(release_rx);
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = calls.clone();
        let r = TicketRefresher::with_key("k".into(), move || {
            count.fetch_add(1, Ordering::SeqCst);
            entered_tx.send(()).unwrap();
            release_rx.lock().unwrap().recv_timeout(Duration::from_secs(5)).unwrap();
            TicketRefresh::Unavailable
        });
        let get = b"GET /v1/online/ticket-refresh HTTP/1.1\r\nAuthorization: Bearer k\r\n\r\n";
        let ongoing = r.clone();
        let first = std::thread::spawn(move || answer_ticket_refresh(get, &ongoing));
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        // A slow request lasts beyond the normal cooldown, but is still in flight.
        std::thread::sleep(TICKET_REFRESH_INTERVAL + Duration::from_millis(10));
        let another = answer_ticket_refresh(get, &r);
        assert!(String::from_utf8(another).unwrap().starts_with("HTTP/1.1 429 "));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        release_tx.send(()).unwrap();
        assert!(String::from_utf8(first.join().unwrap()).unwrap().starts_with("HTTP/1.1 503 "));
        // A failed request can be retried, after the cooldown measured from completion.
        assert!(String::from_utf8(answer_ticket_refresh(get, &r)).unwrap().starts_with("HTTP/1.1 429 "));
        *r.last.lock().unwrap() = Some(Instant::now() - TICKET_REFRESH_INTERVAL);
        release_tx.send(()).unwrap();
        assert!(String::from_utf8(answer_ticket_refresh(get, &r)).unwrap().starts_with("HTTP/1.1 503 "));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn ticket_refresh_maps_queue_signed_out_and_unavailable() {
        let get = b"GET /v1/online/ticket-refresh HTTP/1.1\r\nAuthorization: Bearer k\r\n\r\n";
        let queued = TicketRefresher::with_key("k".into(), || TicketRefresh::Server { status: 202, body: br#"{"status":"queued","position":2}"#.to_vec() });
        let a = String::from_utf8(answer_ticket_refresh(get, &queued)).unwrap();
        assert!(a.starts_with("HTTP/1.1 202 Accepted\r\n") && a.ends_with(r#"{"status":"queued","position":2}"#), "{a}");
        let out = TicketRefresher::with_key("k".into(), || TicketRefresh::SignedOut);
        assert!(String::from_utf8(answer_ticket_refresh(get, &out)).unwrap().starts_with("HTTP/1.1 401 "));
        let down = TicketRefresher::with_key("k".into(), || TicketRefresh::Unavailable);
        assert!(String::from_utf8(answer_ticket_refresh(get, &down)).unwrap().starts_with("HTTP/1.1 503 "));
    }

    #[test]
    fn social_needs_the_key_and_passes_one_small_body() {
        let r = TicketRefresher::with_key("k3y".into(), || TicketRefresh::Unavailable);
        let get = "GET /v1/online/social HTTP/1.1\r\nAuthorization: Bearer k3y\r\n\r\n";
        let ask = |head: &str, rest: &str, more: &str, r: &TicketRefresher| {
            String::from_utf8(answer_social(head.as_bytes(), rest.as_bytes().to_vec(), &mut more.as_bytes(), r).unwrap()).unwrap()
        };
        assert!(ask(get, "", "", &r).starts_with("HTTP/1.1 404 "));
        let r = r.with_social(|a| match a {
            None => (200, b"lists".to_vec()),
            Some(b) => (409, b.to_vec()),
        });
        assert!(ask(get, "", "", &r).ends_with("\r\n\r\nlists"));
        assert!(ask(&get.replace("k3y", "key"), "", "", &r).starts_with("HTTP/1.1 401 "));
        assert!(ask(&get.replace("GET", "PUT"), "", "", &r).starts_with("HTTP/1.1 405 "));
        // The body in two pieces, and nothing after its length.
        let post = "POST /v1/online/social HTTP/1.1\r\nauthorization: bearer k3y\r\ncontent-length: 6\r\n\r\n";
        let a = ask(post, "abc", "defgh", &r);
        assert!(a.starts_with("HTTP/1.1 409 Conflict\r\n") && a.ends_with("\r\n\r\nabcdef"), "{a}");
        assert!(ask(&post.replace(": 6", ": 99999"), "", "", &r).starts_with("HTTP/1.1 413 "));
        assert!(answer_social(post.as_bytes(), vec![], &mut &b"abc"[..], &r).is_err());
    }

    fn wait_connections(tunnel: &Tunnel, count: usize) {
        let deadline = Instant::now() + Duration::from_secs(2);
        while tunnel.lifetime.active_count() != count && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(tunnel.lifetime.active_count(), count);
    }

    fn assert_transport_closed(mut stream: TcpStream) {
        stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        match stream.read(&mut [0u8; 1]) {
            Ok(0) => {}
            Err(e) if matches!(e.kind(), io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted | io::ErrorKind::NotConnected) => {}
            other => panic!("stopped tunnel kept the transport open or replied: {other:?}"),
        }
    }

    #[test]
    fn stop_closes_accepted_incomplete_ticket_and_social_requests_without_callbacks() {
        use std::sync::atomic::AtomicUsize;
        let upstream = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = upstream.local_addr().unwrap().port();
        upstream.set_nonblocking(true).unwrap();
        let calls = Arc::new(AtomicUsize::new(0));
        let ticket_calls = calls.clone();
        let social_calls = calls.clone();
        let r = TicketRefresher::with_key("fixture".into(), move || {
            ticket_calls.fetch_add(1, Ordering::SeqCst);
            TicketRefresh::Unavailable
        }).with_social(move |_| {
            social_calls.fetch_add(1, Ordering::SeqCst);
            (200, b"fixture".to_vec())
        });
        let tunnel = start(Upstream { host: "127.0.0.1".into(), port, tls: false }, "/v1/online/ws", Some(r)).unwrap();
        let mut ticket = TcpStream::connect(("127.0.0.1", tunnel.port())).unwrap();
        ticket.write_all(b"GET /v1/online/ticket-refresh HTTP/1.1\r\nAuthorization: Bearer fixture\r\n").unwrap();
        let mut social = TcpStream::connect(("127.0.0.1", tunnel.port())).unwrap();
        social.write_all(b"POST /v1/online/social HTTP/1.1\r\nAuthorization: Bearer fixture\r\nContent-Length: 6\r\n\r\nabc").unwrap();
        wait_connections(&tunnel, 2);
        tunnel.stop();
        let _ = ticket.write_all(b"\r\n");
        let _ = social.write_all(b"def");
        assert_transport_closed(ticket);
        assert_transport_closed(social);
        wait_connections(&tunnel, 0);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert!(upstream.accept().is_err());
    }

    #[test]
    fn stop_discards_a_callback_already_in_flight_without_waiting_for_it() {
        use std::sync::mpsc;
        let upstream = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = upstream.local_addr().unwrap().port();
        let (entered, observed) = mpsc::channel();
        let (release, proceed) = mpsc::channel();
        let proceed = Mutex::new(proceed);
        let r = TicketRefresher::with_key("fixture".into(), move || {
            entered.send(()).unwrap();
            proceed.lock().unwrap().recv_timeout(Duration::from_secs(5)).unwrap();
            TicketRefresh::Server { status: 200, body: b"synthetic-reply".to_vec() }
        });
        let tunnel = start(Upstream { host: "127.0.0.1".into(), port, tls: false }, "/v1/online/ws", Some(r)).unwrap();
        let mut game = TcpStream::connect(("127.0.0.1", tunnel.port())).unwrap();
        game.write_all(b"GET /v1/online/ticket-refresh HTTP/1.1\r\nAuthorization: Bearer fixture\r\n\r\n").unwrap();
        observed.recv_timeout(Duration::from_secs(2)).unwrap();
        tunnel.stop();
        assert_transport_closed(game);
        release.send(()).unwrap();
        wait_connections(&tunnel, 0);
    }

    #[test]
    fn stale_social_body_completion_never_calls_the_account_handler() {
        use std::sync::atomic::{AtomicBool, AtomicUsize};
        struct StopsOnRead<'a>(&'a AtomicBool);
        impl Read for StopsOnRead<'_> {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                out.copy_from_slice(b"def");
                self.0.store(false, Ordering::SeqCst);
                Ok(out.len())
            }
        }
        let active = AtomicBool::new(true);
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let r = TicketRefresher::with_key("fixture".into(), || TicketRefresh::Unavailable)
            .with_social(move |_| { count.fetch_add(1, Ordering::SeqCst); (200, Vec::new()) });
        let head = b"POST /v1/online/social HTTP/1.1\r\nAuthorization: Bearer fixture\r\nContent-Length: 6\r\n\r\n";
        let reply = answer_social_active(head, b"abc".to_vec(), &mut StopsOnRead(&active), &r, || active.load(Ordering::SeqCst)).unwrap();
        assert!(reply.starts_with(b"HTTP/1.1 503 "));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn stop_wakes_an_idle_plain_transport_at_both_ends() {
        let upstream = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = upstream.local_addr().unwrap().port();
        let worker = std::thread::spawn(move || {
            let (mut stream, _) = upstream.accept().unwrap();
            read_head(&mut stream).unwrap();
            stream.write_all(b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n").unwrap();
            assert_transport_closed(stream);
        });
        let tunnel = start(Upstream { host: "127.0.0.1".into(), port, tls: false }, "/v1/online/ws", None).unwrap();
        let mut game = TcpStream::connect(("127.0.0.1", tunnel.port())).unwrap();
        game.write_all(b"GET /v1/online/ws HTTP/1.1\r\nHost: local\r\n\r\n").unwrap();
        let (head, _) = read_head(&mut game).unwrap();
        assert!(head.starts_with(b"HTTP/1.1 101"));
        tunnel.stop();
        assert_transport_closed(game);
        worker.join().unwrap();
        wait_connections(&tunnel, 0);
    }

    #[test]
    fn request_head_limit_includes_terminator_and_has_an_absolute_deadline() {
        for extra in [0, 1] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let mut writer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let (mut reader, _) = listener.accept().unwrap();
            let mut head = vec![b'x'; MAX_HEAD_BYTES + extra - 4];
            head.extend_from_slice(b"\r\n\r\n");
            writer.write_all(&head).unwrap();
            let result = read_head_for(&mut reader, Duration::from_secs(1));
            if extra == 0 { assert_eq!(result.unwrap().0.len(), MAX_HEAD_BYTES); }
            else { assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData); }
        }
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut writer = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut reader, _) = listener.accept().unwrap();
        let slow = std::thread::spawn(move || {
            for _ in 0..15 {
                if writer.write_all(b"x").is_err() { break; }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        let err = read_head_for(&mut reader, Duration::from_millis(75)).unwrap_err();
        assert!(matches!(err.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock), "{err}");
        let _ = reader.shutdown(std::net::Shutdown::Both);
        slow.join().unwrap();
    }

    #[test]
    fn tunnel_answers_ticket_refresh_locally_and_never_forwards_it() {
        // An upstream that must never be reached: the refresh is answered by the tunnel itself.
        let upstream = TcpListener::bind("127.0.0.1:0").unwrap();
        let up_port = upstream.local_addr().unwrap().port();
        upstream.set_nonblocking(true).unwrap();
        let r = TicketRefresher::new(|| TicketRefresh::Server { status: 200, body: br#"{"ticket":"iet_y"}"#.to_vec() });
        let key = r.key().to_string();
        let tunnel = start(Upstream { host: "127.0.0.1".into(), port: up_port, tls: false }, "/v1/online/ws", Some(r)).unwrap();
        assert_eq!(tunnel.ticket_refresh_url(), format!("http://127.0.0.1:{}/v1/online/ticket-refresh", tunnel.port()));
        let bad = ask(tunnel.port(), "GET /v1/online/ticket-refresh HTTP/1.1\r\nAuthorization: Bearer wrong\r\n\r\n");
        assert!(bad.starts_with("HTTP/1.1 401 "), "{bad}");
        let good = ask(tunnel.port(), &format!("GET /v1/online/ticket-refresh HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer {key}\r\n\r\n"));
        assert!(good.starts_with("HTTP/1.1 200 ") && good.ends_with(r#"{"ticket":"iet_y"}"#), "{good}");
        assert!(upstream.accept().is_err(), "the refresh must not reach the server");
        tunnel.stop();

        // Without a refresher (older callers) the path is unknown: 404.
        let plain = start(Upstream { host: "127.0.0.1".into(), port: up_port, tls: false }, "/v1/online/ws", None).unwrap();
        let none = ask(plain.port(), &format!("GET /v1/online/ticket-refresh HTTP/1.1\r\nAuthorization: Bearer {key}\r\n\r\n"));
        assert!(none.starts_with("HTTP/1.1 404 "), "{none}");
        plain.stop();
    }
}
