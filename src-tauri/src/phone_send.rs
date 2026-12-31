//! Sends the game modules built on this PC to the player's phone over the local network
//! (roadmap 2.7.e, decision 0015, "by the PC"): no server, no account, nothing leaves the home.
//!
//! The launcher shows a QR code (`Offer::code`), the IE Recomp Android app reads it, connects to
//! this PC and downloads the modules, which it checks as any imported `.iemod`:
//!
//! ```text
//! IERECOMP:1:<port>:<address>[+<address>…]:<SHA-256 of the certificate, hex>:<secret, hex>
//! ```
//!
//! - TLS 1.2 or 1.3 with a key and certificate made for this offer. The phone accepts only the
//!   certificate whose SHA-256 is in the code, so nobody on the network can stand in between.
//! - The secret (128 bits) is asked before anything else, and the first phone that gives it is
//!   the only one served, by its address: whoever reads the code first gets the games, so the
//!   code is not to be shown around.
//! - An offer ends when it is dropped, or after [`LIFETIME`] unless a phone is being served.
//!
//! Requests (HTTP/1.1, one per connection, `X-IE-Recomp-Code: <secret>`): `GET /modules` lists
//! the modules (`{"modules":[{"file","title","subtitle","size","engine_version","game_code","signer"}]}`),
//! `GET /modules/<file>` gives one, `GET /installed/<file>` says that the phone checked and
//! installed it.

use crate::apk;
use crate::error::fail;
use p256::pkcs8::EncodePrivateKey;
use rand_core06::{OsRng, RngCore};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const LIFETIME: Duration = Duration::from_secs(15 * 60);
/// How long a phone may stay silent: a request to come, or a block it does not take.
const SILENCE: Duration = Duration::from_secs(20);
const MAX_REQUEST: usize = 4096;
/// The whole time a connection has to agree on its keys and ask for something.
const TO_ASK: Duration = Duration::from_secs(10);
/// An offer whose time is up stays open this long after the phone's last sign: it may be checking
/// a large module before it asks for the next one.
const GRACE: Duration = Duration::from_secs(3 * 60);
const MAX_CONNECTIONS: usize = 8;
const MAX_PER_ADDRESS: usize = 2;
const MAX_ADDRESSES: usize = 4;
const BLOCK: usize = 64 * 1024;

/// A module offered to the phone.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub file: String,
    pub title: String,
    pub subtitle: String,
    pub size: u64,
    /// The phone refuses another version than its own before it downloads anything.
    pub engine_version: String,
    /// The app knows the title with its accents.
    pub game_code: String,
    /// The key that signed the module: the phone asks the player before it trusts a second PC.
    pub signer: String,
    #[serde(skip)]
    pub path: PathBuf,
}

/// What happens during an offer, for the window or the console.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The phone gave the right code.
    Connected,
    /// `sent` of `size` bytes of `file`.
    Progress { file: String, sent: u64, size: u64 },
    /// The whole module left; the phone checks it.
    Sent { file: String },
    /// The phone says it is installed.
    Installed { file: String },
}

pub type OnEvent = Arc<dyn Fn(Event) + Send + Sync>;

/// The modules of the folder made for this version of the game kit. A module of another version is
/// left out: the phone's app would refuse it after a long download.
pub fn modules(dir: &Path, engine_version: Option<&str>) -> Vec<Item> {
    let mut out: Vec<Item> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let file = entry.file_name().into_string().ok()?;
            let stem = file.strip_suffix(".iemod")?;
            if !crate::android::is_safe_module_id(stem) {
                return None;
            }
            let manifest = crate::android::read_manifest(&path).ok()?;
            if engine_version.is_some_and(|v| v != manifest.engine_version) {
                return None;
            }
            let size = std::fs::metadata(&path).ok()?.len();
            Some(Item { file, title: manifest.title, subtitle: manifest.subtitle, size, engine_version: manifest.engine_version, game_code: manifest.game_code, signer: manifest.signer_fingerprint, path })
        })
        .collect();
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

struct Shared {
    items: Vec<Item>,
    secret: String,
    tls: Arc<rustls::ServerConfig>,
    stop: AtomicBool,
    until: Mutex<Instant>,
    /// The first phone that gave the secret: the only one served after that.
    phone: Mutex<Option<IpAddr>>,
    /// The address of each open connection.
    connections: Mutex<Vec<IpAddr>>,
    on_event: OnEvent,
}

impl Shared {
    fn over(&self) -> bool {
        self.stop.load(Ordering::Relaxed) || Instant::now() >= *lock(&self.until)
    }

    /// The phone is there: the offer does not end in the middle of its work.
    fn seen(&self) {
        let mut until = lock(&self.until);
        *until = (*until).max(Instant::now() + GRACE);
    }

    /// Room for one more connection from this address? Nobody but the known phone is let in, and
    /// one address cannot take every place before it is known.
    fn enter(&self, from: IpAddr) -> bool {
        if lock(&self.phone).is_some_and(|phone| phone != from) {
            return false;
        }
        let mut open = lock(&self.connections);
        if open.len() >= MAX_CONNECTIONS || open.iter().filter(|a| **a == from).count() >= MAX_PER_ADDRESS {
            return false;
        }
        open.push(from);
        true
    }

    fn leave(&self, from: IpAddr) {
        let mut open = lock(&self.connections);
        if let Some(i) = open.iter().position(|a| *a == from) {
            open.swap_remove(i);
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Modules on offer; dropping it closes the door, transfers under way included.
pub struct Offer {
    pub code: String,
    pub port: u16,
    shared: Arc<Shared>,
}

impl Drop for Offer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Offer {
    /// Opens a port on the local network for `items`.
    pub fn open(items: Vec<Item>, on_event: OnEvent) -> Result<Offer, String> {
        let addresses = local_addresses();
        if addresses.is_empty() {
            return Err(fail("android.noNetwork").into());
        }
        Offer::open_on(items, &addresses, Ipv4Addr::UNSPECIFIED, on_event)
    }

    fn open_on(items: Vec<Item>, addresses: &[Ipv4Addr], bind: Ipv4Addr, on_event: OnEvent) -> Result<Offer, String> {
        if items.is_empty() {
            return Err(fail("android.noModule").into());
        }
        let (tls, fingerprint) = tls_config()?;
        let mut raw = [0u8; 16];
        OsRng.fill_bytes(&mut raw);
        let secret = hex(&raw);
        let listener = TcpListener::bind((bind, 0)).map_err(|e| String::from(fail("android.noPort").detail(e)))?;
        listener.set_nonblocking(true).map_err(|e| String::from(fail("android.noPort").detail(e)))?;
        let port = listener.local_addr().map_err(|e| String::from(fail("android.noPort").detail(e)))?.port();
        let list: Vec<String> = addresses.iter().take(MAX_ADDRESSES).map(|a| a.to_string()).collect();
        // Capitals and digits only: a QR code writes them in half the room.
        let code = format!("IERECOMP:1:{port}:{}:{fingerprint}:{secret}", list.join("+"));
        let shared = Arc::new(Shared {
            items,
            secret,
            tls,
            stop: AtomicBool::new(false),
            until: Mutex::new(Instant::now() + LIFETIME),
            phone: Mutex::new(None),
            connections: Mutex::new(Vec::new()),
            on_event,
        });
        let door = shared.clone();
        std::thread::spawn(move || accept(listener, door));
        Ok(Offer { code, port, shared })
    }

    /// Its time is up, or it was closed.
    pub fn over(&self) -> bool {
        self.shared.over()
    }

    /// The code as a picture for the window.
    pub fn svg(&self) -> Result<String, String> {
        let code = qrcode::QrCode::new(self.code.as_bytes()).map_err(|e| e.to_string())?;
        Ok(code.render::<qrcode::render::svg::Color>().min_dimensions(240, 240).quiet_zone(true).build())
    }

    /// The code drawn with characters, for a console with a dark background.
    pub fn text(&self) -> Result<String, String> {
        use qrcode::render::unicode::Dense1x2;
        let code = qrcode::QrCode::new(self.code.as_bytes()).map_err(|e| e.to_string())?;
        // The characters are the light of such a console: they draw the light squares.
        Ok(code.render::<Dense1x2>().dark_color(Dense1x2::Light).light_color(Dense1x2::Dark).quiet_zone(true).build())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// A key and certificate for one offer, and the certificate's SHA-256.
fn tls_config() -> Result<(Arc<rustls::ServerConfig>, String), String> {
    let bad = |e: String| String::from(fail("android.noPort").detail(e));
    let key = apk::new_key();
    let cert = apk::certificate(&key, "IE Recomp")?;
    let fingerprint = hex(&Sha256::digest(&cert));
    let der = key.to_pkcs8_der().map_err(|e| bad(e.to_string()))?;
    let der = rustls::pki_types::PrivatePkcs8KeyDer::from(der.as_bytes().to_vec());
    // ring, as online_tunnel.rs (its post-quantum-ready successor needs aws-lc, a C build).
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .and_then(|b| b.with_no_client_auth().with_single_cert(vec![cert.into()], der.into()))
        .map_err(|e| bad(e.to_string()))?;
    Ok((Arc::new(config), fingerprint))
}

/// This PC's addresses on private networks, the one used first in front. A PC may have several
/// (Wi-Fi and cable, a virtual machine's): the phone tries each.
pub fn local_addresses() -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = Vec::new();
    let mut add = |ip: IpAddr| {
        if let IpAddr::V4(v4) = ip {
            if (v4.is_private() || v4.is_link_local()) && !out.contains(&v4) {
                out.push(v4);
            }
        }
    };
    // Nothing is sent: "connecting" a UDP socket only makes the system choose the way out.
    for target in ["192.0.2.1:9", "192.168.255.254:9", "10.255.255.254:9", "172.31.255.254:9"] {
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            if socket.connect(target).is_ok() {
                if let Ok(address) = socket.local_addr() {
                    add(address.ip());
                }
            }
        }
    }
    // Linux lists them all: with a VPN, every way out above may be the VPN's.
    #[cfg(target_os = "linux")]
    for ip in linux_addresses(&std::fs::read_to_string("/proc/net/fib_trie").unwrap_or_default()) {
        add(IpAddr::V4(ip));
    }
    // Windows gives every adapter's address for the PC's own name.
    if let Some(name) = std::env::var_os("COMPUTERNAME").and_then(|n| n.into_string().ok()) {
        for address in (name.as_str(), 0u16).to_socket_addrs().into_iter().flatten() {
            add(address.ip());
        }
    }
    out
}

/// The addresses of this PC in the kernel's table: each is followed by its "/32 host LOCAL" line.
/// The usual home networks come first (a container's bridge is often in 172.16/12).
#[cfg(target_os = "linux")]
fn linux_addresses(table: &str) -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    let mut last = None;
    for line in table.lines() {
        if let Some(address) = line.trim_start().strip_prefix("|-- ") {
            last = address.trim().parse::<Ipv4Addr>().ok();
        } else if line.trim() == "/32 host LOCAL" {
            out.extend(last);
        }
    }
    out.sort_by_key(|a| (match a.octets()[0] { 192 => 0, 10 => 1, _ => 2 }, *a));
    out.dedup();
    out
}

fn accept(listener: TcpListener, shared: Arc<Shared>) {
    while !shared.over() {
        match listener.accept() {
            Ok((stream, from)) => {
                if !shared.enter(from.ip()) {
                    continue;
                }
                let shared = shared.clone();
                std::thread::spawn(move || {
                    // A phone that leaves or speaks nonsense only ends its own connection.
                    let _ = serve(stream, from, &shared);
                    shared.leave(from.ip());
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(50)),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// The socket under TLS, with a time for everything read: rustls reads again and again until it
/// has a whole message, so a timeout per read alone lets one byte at a time hold a place forever.
struct Timed {
    stream: TcpStream,
    end: Instant,
}

impl Read for Timed {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let left = self.end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(std::io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(buffer)
    }
}

impl Write for Timed {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.stream.write(buffer)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

fn serve(stream: TcpStream, from: SocketAddr, shared: &Shared) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(SILENCE))?;
    let session = rustls::ServerConnection::new(shared.tls.clone()).map_err(std::io::Error::other)?;
    let mut tls = rustls::StreamOwned::new(session, Timed { stream, end: Instant::now() + TO_ASK });
    let request = read_request(&mut tls)?;
    // Closed while the phone was asking: no answer, no event.
    if shared.stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    let answer = Request::parse(&request).filter(|r| allowed(shared, r, from.ip()));
    let Some(request) = answer else {
        return finish(tls, "403 Forbidden", b"");
    };
    if request.path == "/modules" {
        let body = serde_json::json!({ "modules": shared.items }).to_string();
        return finish(tls, "200 OK", body.as_bytes());
    }
    let named = |file: &str| shared.items.iter().find(|i| i.file == file);
    if let Some(item) = request.path.strip_prefix("/installed/").and_then(named) {
        finish(tls, "200 OK", b"{}")?;
        (shared.on_event)(Event::Installed { file: item.file.clone() });
        return Ok(());
    }
    let item = request.path.strip_prefix("/modules/").and_then(named);
    match item {
        Some(item) => send(tls, item, shared),
        None => finish(tls, "404 Not Found", b""),
    }
}

/// The head of the request, up to its empty line ([`Timed`] bounds the wait).
fn read_request(tls: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut head = Vec::new();
    let mut block = [0u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = tls.read(&mut block)?;
        if n == 0 || head.len() + n > MAX_REQUEST {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        head.extend_from_slice(&block[..n]);
    }
    Ok(head)
}

struct Request {
    path: String,
    secret: String,
}

impl Request {
    fn parse(head: &[u8]) -> Option<Request> {
        let text = std::str::from_utf8(head).ok()?;
        let mut lines = text.split("\r\n");
        let mut first = lines.next()?.split(' ');
        if first.next()? != "GET" {
            return None;
        }
        let path = first.next()?.to_string();
        let secret = lines.filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case("X-IE-Recomp-Code"))?.1.trim().to_string();
        Some(Request { path, secret })
    }
}

fn allowed(shared: &Shared, request: &Request, from: IpAddr) -> bool {
    // Every character is compared, whatever the first wrong one.
    let (a, b) = (request.secret.as_bytes(), shared.secret.as_bytes());
    if a.len() != b.len() || a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) != 0 {
        return false;
    }
    let mut phone = lock(&shared.phone);
    match *phone {
        Some(known) if known == from => {
            shared.seen();
            true
        }
        Some(_) => false,
        None => {
            *phone = Some(from);
            drop(phone);
            shared.seen();
            (shared.on_event)(Event::Connected);
            true
        }
    }
}

type Tls = rustls::StreamOwned<rustls::ServerConnection, Timed>;

fn head(status: &str, kind: &str, length: u64) -> String {
    format!("HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n")
}

fn finish(mut tls: Tls, status: &str, body: &[u8]) -> std::io::Result<()> {
    tls.write_all(head(status, "application/json", body.len() as u64).as_bytes())?;
    tls.write_all(body)?;
    close(tls)
}

fn close(mut tls: Tls) -> std::io::Result<()> {
    tls.conn.send_close_notify();
    tls.flush()?;
    tls.sock.stream.shutdown(std::net::Shutdown::Write)
}

fn send(mut tls: Tls, item: &Item, shared: &Shared) -> std::io::Result<()> {
    let mut file = std::fs::File::open(&item.path)?;
    let size = file.metadata()?.len();
    tls.write_all(head("200 OK", "application/octet-stream", size).as_bytes())?;
    let mut block = vec![0u8; BLOCK];
    let (mut sent, mut told) = (0u64, 0u64);
    while sent < size {
        if shared.stop.load(Ordering::Relaxed) {
            return Err(std::io::ErrorKind::Interrupted.into());
        }
        let n = file.read(&mut block[..(size - sent).min(BLOCK as u64) as usize])?;
        if n == 0 {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        tls.write_all(&block[..n])?;
        sent += n as u64;
        // One word per percent at most.
        if sent - told >= (size / 100).max(BLOCK as u64) {
            told = sent;
            shared.seen();
            (shared.on_event)(Event::Progress { file: item.file.clone(), sent, size });
        }
    }
    close(tls)?;
    (shared.on_event)(Event::Sent { file: item.file.clone() });
    Ok(())
}

#[cfg(test)]
#[path = "phone_send_tests.rs"]
mod tests;
