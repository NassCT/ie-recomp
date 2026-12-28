//! Discord Rich Presence while the launcher is open: "Playing Inazuma Eleven Recomp", "In the
//! launcher", with the launcher's logo. When the game starts, the launcher lets go (it closes
//! its connection, which clears its presence) and the game shows its own, with the chapter and
//! the team's level; when the game exits, the launcher's comes back.
//!
//! Nothing goes over the network: it talks to the Discord app on this PC through its local IPC
//! (a named pipe \\.\pipe\discord-ipc-N on Windows, a socket discord-ipc-N in the runtime
//! directory elsewhere), the protocol of the engine's runtime/src/discord.cpp. A message is a
//! little-endian header (opcode, length) and that many bytes of JSON: 0 HANDSHAKE, 1 FRAME.
//! Without Discord open, it tries again now and then. Always on, like the game's: an older
//! file's `ui.discord_presence` is no longer read.
//!
//! The presence has two buttons, labelled in the player's language: the community server and the
//! latest release page. Discord refuses custom buttons next to a join secret ("secrets cannot
//! currently be sent with buttons"), so the launcher has the buttons and the game has
//! "Ask to Join" / "Invite to play" (its own discord.cpp), where multiplayer will be. The launcher
//! still registers itself under discord-<APP_ID>: a friend's "Join" on the game's presence opens it
//! (event `discord-join`).

use std::io::{Read, Write};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

/// The "Inazuma Eleven Recomp" application in the Discord Developer Portal: its name follows
/// "Playing" on the profile. The same one as the game's (config/ie2fr/dumps.json of the engine).
const APP_ID: &str = "1579259552942260304";
/// The community server: the presence's first button, also opened from the launcher (`open_link`).
pub const INVITE: &str = "https://discord.gg/wWQhqh8KJU";
/// The latest release page, the presence's second button (not the .exe itself: Discord flags a
/// direct download as dangerous).
pub const DOWNLOAD: &str = "https://github.com/NassCT/ie-recomp/releases/latest";
/// The big picture: the launcher's logo, from this public repository.
pub const LOGO: &str = "https://raw.githubusercontent.com/NassCT/ie-recomp/main/assets/discord/logo.png";

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

const RETRY: Duration = Duration::from_secs(20);
const RETRY_MAX: Duration = Duration::from_secs(120);
const TICK: Duration = Duration::from_secs(1);
/// Discord allows 5 SET_ACTIVITY updates per 20s: wait at least 4s between consecutive updates.
const RATE_LIMIT: Duration = Duration::from_secs(4);
/// Read/write timeout on local IPC so a hung Discord process cannot block the presence thread.
const IO_TIMEOUT: Duration = Duration::from_secs(5);
/// Maximum accepted IPC frame payload size.
const MAX_FRAME_LEN: usize = 64 * 1024;
/// Maximum incoming IPC frames drained per loop tick so floods cannot starve `rx`.
const MAX_FRAMES_PER_TICK: usize = 16;

/// What the interface gives, in the player's language.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Text {
    /// "In the launcher".
    pub details: String,
    /// The version shown ("Inazuma Eleven 2 - Tempête de Glace"), empty if unknown.
    pub game: String,
    /// The labels of the buttons to INVITE and DOWNLOAD.
    pub buttons: [String; 2],
}

enum Msg {
    Text(Text),
    GameRunning(bool),
}

enum FrameOutcome {
    Continue,
    Join,
    Close,
}

struct RateLimiter {
    min_gap: Duration,
    last_sent: Option<Instant>,
}

impl RateLimiter {
    fn new(min_gap: Duration) -> Self {
        Self { min_gap, last_sent: None }
    }

    fn ready(&self, now: Instant) -> bool {
        self.last_sent.is_none_or(|t| now.saturating_duration_since(t) >= self.min_gap)
    }

    fn remaining(&self, now: Instant) -> Duration {
        self.last_sent
            .map(|t| self.min_gap.saturating_sub(now.saturating_duration_since(t)))
            .unwrap_or(Duration::ZERO)
    }

    fn mark_sent(&mut self, now: Instant) {
        self.last_sent = Some(now);
    }
}

fn next_backoff(current: Duration) -> Duration {
    current.saturating_mul(2).min(RETRY_MAX)
}

static TX: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();

fn send(msg: Msg) {
    if let Some(tx) = TX.get() {
        let _ = tx.lock().map(|tx| tx.send(msg));
    }
}

pub fn set_text(text: Text) {
    send(Msg::Text(text));
}
pub fn set_game_running(on: bool) {
    send(Msg::GameRunning(on));
}

/// Starts the presence thread; `on_join` runs when a friend clicked "Join" on this player's
/// presence.
pub fn start(on_join: impl Fn() + Send + 'static) {
    let (tx, rx) = channel();
    if TX.set(Mutex::new(tx)).is_err() {
        return;
    }
    std::thread::spawn(move || {
        register();
        let started = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let (mut text, mut game) = (Text::default(), false);
        let mut conn: Option<Conn> = None;
        let mut sent = Text::default();
        let mut last_try: Option<Instant> = None;
        let mut retry_delay = RETRY;
        let mut limiter = RateLimiter::new(RATE_LIMIT);
        loop {
            let mut wait = TICK;
            let wanted = !game && !text.details.is_empty();
            if !wanted {
                conn = None; // closing clears the presence
                sent = Default::default();
                retry_delay = RETRY;
            } else {
                if conn.is_none() && last_try.is_none_or(|t| t.elapsed() >= retry_delay) {
                    last_try = Some(Instant::now());
                    conn = Conn::open();
                    sent = Default::default();
                    if conn.is_some() {
                        retry_delay = RETRY;
                    }
                }
                if let Some(c) = &mut conn {
                    let mut ok = true;
                    let mut peer_closed = false;
                    if sent != text {
                        let now = Instant::now();
                        if limiter.ready(now) {
                            ok = c.set_activity(&activity(&text, started)).is_ok();
                            if ok {
                                sent = text.clone();
                                limiter.mark_sent(Instant::now());
                            }
                        } else {
                            // Flush the latest state as soon as the 4s window expires.
                            let rem = limiter.remaining(now);
                            if !rem.is_zero() {
                                wait = wait.min(rem);
                            }
                        }
                    }
                    // Discord's answers and events: errors, pings, close, or a friend's "Join".
                    // Cap per tick so a ping flood cannot starve incoming launcher updates.
                    let mut drained = 0usize;
                    while ok && drained < MAX_FRAMES_PER_TICK {
                        match c.pending() {
                            Some(true) => match c.read_raw() {
                                Some((op, raw)) => {
                                    drained += 1;
                                    match c.handle_frame(op, &raw) {
                                        FrameOutcome::Continue => {}
                                        FrameOutcome::Join => on_join(),
                                        FrameOutcome::Close => {
                                            peer_closed = true;
                                            ok = false;
                                        }
                                    }
                                }
                                None => ok = false,
                            },
                            Some(false) => break,
                            None => ok = false,
                        }
                    }
                    if !ok {
                        conn = None;
                        sent = Default::default();
                        last_try = Some(Instant::now());
                        if peer_closed {
                            retry_delay = next_backoff(retry_delay);
                        }
                    }
                }
            }
            match rx.recv_timeout(wait) {
                Ok(Msg::Text(t)) => text = t,
                Ok(Msg::GameRunning(b)) => game = b,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

#[cfg(any(windows, test))]
fn protocol_command(exe: &std::path::Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

/// Tells Discord how to open the launcher when a friend clicks "Join" (Windows: the URL
/// protocol discord-<APP_ID> of the current user, as the official SDK's Register does).
fn register() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let Ok(exe) = std::env::current_exe() else { return };
        let key = format!(r"HKCU\Software\Classes\discord-{APP_ID}");
        let command = protocol_command(&exe);
        let entries: [(String, &str, String); 4] = [
            (key.clone(), "", format!("URL:Run game {APP_ID} protocol")),
            (key.clone(), "URL Protocol", String::new()),
            (format!(r"{key}\DefaultIcon"), "", exe.display().to_string()),
            (format!(r"{key}\shell\open\command"), "", command),
        ];
        for (k, name, value) in entries {
            let mut cmd = std::process::Command::new("reg");
            cmd.args(["add", &k, "/f", "/d", &value]);
            if name.is_empty() {
                cmd.arg("/ve");
            } else {
                cmd.args(["/v", name]);
            }
            let _ = cmd.creation_flags(0x0800_0000).output(); // CREATE_NO_WINDOW
        }
    }
}

/// `text.game`: the version shown in the launcher (cartridge.rs), as the presence's second line.
/// No join secret: Discord refuses it next to the buttons (the game's presence has it).
pub fn activity(text: &Text, started: u64) -> Value {
    let mut a = json!({
        "details": text.details,
        "timestamps": { "start": started },
        "assets": { "large_image": LOGO, "large_text": "IE Recomp" },
    });
    if !text.game.is_empty() {
        a["state"] = json!(text.game);
    }
    // Discord allows 1 to 32 characters per label; an empty label drops its button.
    let buttons: Vec<Value> = text
        .buttons
        .iter()
        .zip([INVITE, DOWNLOAD])
        .filter(|(label, _)| !label.trim().is_empty())
        .map(|(label, url)| json!({ "label": label.chars().take(32).collect::<String>(), "url": url }))
        .collect();
    if !buttons.is_empty() {
        a["buttons"] = json!(buttons);
    }
    a
}

/// One message of the IPC: header (opcode, byte length), then the raw payload bytes.
fn raw_frame(op: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// One message of the IPC: header (opcode, byte length), then the JSON.
pub fn frame(op: u32, body: &Value) -> Vec<u8> {
    raw_frame(op, body.to_string().as_bytes())
}

/// The folders where Discord's socket may be, in order, without repeats (`/tmp` last).
#[cfg(unix)]
fn socket_dirs(var: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    for v in ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"] {
        let Some(d) = var(v).filter(|s| !s.is_empty()) else { continue };
        let d = if d.len() > 1 { d.trim_end_matches('/').to_string() } else { d };
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    if !dirs.iter().any(|d| d == "/tmp") {
        dirs.push("/tmp".into());
    }
    dirs
}

#[cfg(windows)]
type Stream = std::fs::File;
#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;

struct Conn {
    stream: Stream,
    nonce: u64,
    /// A byte already read by `pending` (Unix), the start of the next message.
    peeked: Option<u8>,
}

impl Conn {
    #[cfg(windows)]
    fn connect() -> Option<Stream> {
        (0..10).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok())
    }

    #[cfg(unix)]
    fn connect_in(dirs: &[String]) -> Option<Stream> {
        for base in dirs {
            for sub in ["", "app/com.discordapp.Discord/", "snap.discord/", ".flatpak/com.discordapp.Discord/xdg-run/"] {
                for i in 0..10 {
                    if let Ok(s) = Stream::connect(format!("{base}/{sub}discord-ipc-{i}")) {
                        return Some(s);
                    }
                }
            }
        }
        None
    }

    /// Discord's socket: in the runtime folder (`XDG_RUNTIME_DIR` on Linux, the per-user
    /// `TMPDIR` on macOS) or a Flatpak/Snap subfolder of it. Every candidate folder is tried, so
    /// a Mac with `XDG_RUNTIME_DIR` set by some tool still finds it in `TMPDIR`.
    #[cfg(unix)]
    fn connect() -> Option<Stream> {
        let dirs = socket_dirs(|v| std::env::var(v).ok());
        Self::connect_in(&dirs)
    }

    #[cfg(unix)]
    fn configure_timeouts(stream: &Stream) {
        let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
        let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
    }

    #[cfg(windows)]
    fn configure_timeouts(_stream: &Stream) {
        // Windows named pipes opened via std::fs::File do not support set_read_timeout /
        // set_write_timeout; reads wait via PeekNamedPipe for the exact byte count below,
        // while synchronous write_all calls remain blocking without overlapped I/O.
    }

    #[cfg(windows)]
    fn peek_avail(&mut self) -> Option<usize> {
        use std::os::windows::io::AsRawHandle;
        let mut avail = 0u32;
        let ok = unsafe {
            windows_sys::Win32::System::Pipes::PeekNamedPipe(
                self.stream.as_raw_handle() as _,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                &mut avail,
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(avail as usize)
    }

    #[cfg(windows)]
    fn wait_available(&mut self, needed: usize, timeout: Duration) -> bool {
        if needed == 0 {
            return true;
        }
        let deadline = Instant::now() + timeout;
        loop {
            match self.peek_avail() {
                Some(avail) if avail >= needed => return true,
                Some(_) => {
                    if Instant::now() >= deadline {
                        return false;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                None => return false,
            }
        }
    }

    fn open_with(stream: Stream) -> Option<Conn> {
        Self::configure_timeouts(&stream);
        let mut c = Conn { stream, nonce: 0, peeked: None };
        c.stream.write_all(&frame(OP_HANDSHAKE, &json!({ "v": 1, "client_id": APP_ID }))).ok()?;
        let (op, body) = c.read()?;
        if op != OP_FRAME || body["evt"] != "READY" {
            return None;
        }
        c.command(json!({ "cmd": "SUBSCRIBE", "evt": "ACTIVITY_JOIN" })).ok()?;
        Some(c)
    }

    fn open() -> Option<Conn> {
        Self::open_with(Self::connect()?)
    }

    /// A message waiting: Some(true); none: Some(false); the connection broke: None.
    #[cfg(unix)]
    fn pending(&mut self) -> Option<bool> {
        if self.peeked.is_some() {
            return Some(true);
        }
        self.stream.set_nonblocking(true).ok()?;
        let mut b = [0u8; 1];
        let r = self.stream.read(&mut b);
        self.stream.set_nonblocking(false).ok()?;
        match r {
            Ok(0) => None,
            Ok(_) => {
                self.peeked = Some(b[0]);
                Some(true)
            }
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted) => Some(false),
            Err(_) => None,
        }
    }

    #[cfg(windows)]
    fn pending(&mut self) -> Option<bool> {
        self.peek_avail().map(|avail| avail > 0)
    }

    fn command(&mut self, mut cmd: Value) -> Result<(), ()> {
        self.nonce += 1;
        cmd["nonce"] = Value::String(self.nonce.to_string());
        self.stream.write_all(&frame(OP_FRAME, &cmd)).map_err(|_| ())
    }

    fn read_raw(&mut self) -> Option<(u32, Vec<u8>)> {
        #[cfg(windows)]
        if !self.wait_available(8, IO_TIMEOUT) {
            return None;
        }
        let mut head = [0u8; 8];
        match self.peeked.take() {
            Some(b) => {
                head[0] = b;
                self.stream.read_exact(&mut head[1..]).ok()?;
            }
            None => self.stream.read_exact(&mut head).ok()?,
        }
        let op = u32::from_le_bytes(head[0..4].try_into().ok()?);
        let len = u32::from_le_bytes(head[4..8].try_into().ok()?) as usize;
        if len > MAX_FRAME_LEN {
            return None;
        }
        #[cfg(windows)]
        if !self.wait_available(len, IO_TIMEOUT) {
            return None;
        }
        let mut body = vec![0u8; len];
        self.stream.read_exact(&mut body).ok()?;
        Some((op, body))
    }

    fn read(&mut self) -> Option<(u32, Value)> {
        let (op, body) = self.read_raw()?;
        Some((op, serde_json::from_slice(&body).unwrap_or(Value::Null)))
    }

    fn handle_frame(&mut self, op: u32, raw: &[u8]) -> FrameOutcome {
        match op {
            OP_CLOSE => {
                let body: Value = serde_json::from_slice(raw).unwrap_or(Value::Null);
                let code = body["code"].as_i64().unwrap_or(0);
                eprintln!("[discord] IPC closed by peer (code {code})"); // log-hygiene: ok
                FrameOutcome::Close
            }
            OP_PING => {
                if self.stream.write_all(&raw_frame(OP_PONG, raw)).is_err() {
                    return FrameOutcome::Close;
                }
                FrameOutcome::Continue
            }
            OP_FRAME => {
                let body: Value = serde_json::from_slice(raw).unwrap_or(Value::Null);
                if body["evt"] == "ERROR" {
                    // Only log the numeric error code, never message text or user data.
                    let code = body["data"]["code"].as_i64().unwrap_or(0);
                    eprintln!("[discord] IPC error reply (code {code})"); // log-hygiene: ok
                } else if body["evt"] == "ACTIVITY_JOIN" {
                    return FrameOutcome::Join;
                }
                FrameOutcome::Continue
            }
            _ => FrameOutcome::Continue,
        }
    }

    /// Discord's answer comes later, read with the events (`pending`).
    fn set_activity(&mut self, act: &Value) -> Result<(), ()> {
        self.command(json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": act } }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_has_header_then_json() {
        let f = frame(OP_FRAME, &json!({ "a": 1 }));
        assert_eq!(&f[0..4], &OP_FRAME.to_le_bytes());
        assert_eq!(u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize, f.len() - 8);
        assert_eq!(&f[8..], br#"{"a":1}"#);
    }

    #[test]
    fn frame_escapes_quotes_backslashes_and_utf8() {
        let t = Text {
            details: "Say \"hi\" \\ test".into(),
            game: "イナズマイレブン2 脅威の侵略者".into(),
            buttons: ["Discord \"FR\"".into(), "Télécharger".into()],
        };
        let a = activity(&t, 42);
        let f = frame(OP_FRAME, &a);
        let len = u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize;
        assert_eq!(len, f.len() - 8, "header must contain UTF-8 byte length");
        let parsed: Value = serde_json::from_slice(&f[8..]).expect("valid escaped JSON");
        assert_eq!(parsed["details"], "Say \"hi\" \\ test");
        assert_eq!(parsed["state"], "イナズマイレブン2 脅威の侵略者");
        assert_eq!(parsed["buttons"][0]["label"], "Discord \"FR\"");
    }

    #[test]
    fn rate_limiter_spaces_updates_by_min_gap() {
        let t0 = Instant::now();
        let mut rl = RateLimiter::new(RATE_LIMIT);
        assert!(rl.ready(t0));
        assert_eq!(rl.remaining(t0), Duration::ZERO);

        rl.mark_sent(t0);
        assert!(!rl.ready(t0));
        assert!(!rl.ready(t0 + Duration::from_secs(3)));
        assert_eq!(rl.remaining(t0 + Duration::from_secs(3)), Duration::from_secs(1));
        assert!(rl.ready(t0 + Duration::from_secs(4)));
        assert_eq!(rl.remaining(t0 + Duration::from_secs(5)), Duration::ZERO);
    }

    #[test]
    fn backoff_doubles_up_to_cap() {
        assert_eq!(next_backoff(Duration::from_secs(20)), Duration::from_secs(40));
        assert_eq!(next_backoff(Duration::from_secs(40)), Duration::from_secs(80));
        assert_eq!(next_backoff(Duration::from_secs(80)), RETRY_MAX);
        assert_eq!(next_backoff(RETRY_MAX), RETRY_MAX);
    }

    /// Every folder is a candidate: macOS's per-user TMPDIR is still tried when XDG_RUNTIME_DIR
    /// is set; no repeats, /tmp last.
    #[cfg(unix)]
    #[test]
    fn socket_dirs_in_order() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |v: &str| pairs.iter().find(|p| p.0 == v).map(|p| p.1.to_string());
        assert_eq!(socket_dirs(env(&[("XDG_RUNTIME_DIR", "/run/user/1000")])), ["/run/user/1000", "/tmp"]);
        assert_eq!(socket_dirs(env(&[("XDG_RUNTIME_DIR", "/run/user/501"), ("TMPDIR", "/var/folders/ab/T/")])), ["/run/user/501", "/var/folders/ab/T", "/tmp"]);
        assert_eq!(socket_dirs(env(&[("TMPDIR", "/tmp/"), ("TMP", "")])), ["/tmp"]);
        assert_eq!(socket_dirs(env(&[])), ["/tmp"]);
    }

    #[cfg(unix)]
    fn temp_ipc_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ie-discord-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A fake Discord on a socket: the handshake with our application, the subscription to
    /// "Join", SET_ACTIVITY without a fake party, then a friend's click.
    #[cfg(unix)]
    #[test]
    fn talks_to_discord() {
        use std::os::unix::net::UnixListener;
        let dir = temp_ipc_dir("talks");
        let path = dir.join("discord-ipc-0");
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            let mut c = Conn { stream: s, nonce: 0, peeked: None };
            let (op, hello) = c.read().unwrap();
            assert_eq!((op, hello["client_id"].as_str()), (OP_HANDSHAKE, Some(APP_ID)));
            c.stream.write_all(&frame(OP_FRAME, &json!({ "cmd": "DISPATCH", "evt": "READY" }))).unwrap();
            let (_, sub) = c.read().unwrap();
            let (op, cmd) = c.read().unwrap();
            c.stream.write_all(&frame(OP_FRAME, &json!({ "cmd": "DISPATCH", "evt": "ACTIVITY_JOIN", "data": { "secret": "x" } }))).unwrap();
            (sub, op, cmd)
        });
        let dirs = [dir.to_string_lossy().into_owned()];
        let mut conn = Conn::connect_in(&dirs).and_then(Conn::open_with).expect("handshake");
        conn.set_activity(&activity(&text("Dans le launcher", "Inazuma Eleven 2 - Tempête de Glace"), 7)).expect("activity");
        let (sub, op, cmd) = server.join().unwrap();
        assert_eq!((sub["cmd"].as_str(), sub["evt"].as_str()), (Some("SUBSCRIBE"), Some("ACTIVITY_JOIN")));
        assert_eq!(op, OP_FRAME);
        assert_eq!(cmd["cmd"], "SET_ACTIVITY");
        assert_eq!(cmd["args"]["activity"]["details"], "Dans le launcher");
        assert!(cmd["args"]["activity"].get("party").is_none());
        assert_eq!(cmd["args"]["activity"]["buttons"][0]["url"], INVITE);
        assert_eq!(conn.pending(), Some(true));
        let (ev_op, ev_raw) = conn.read_raw().unwrap();
        assert!(matches!(conn.handle_frame(ev_op, &ev_raw), FrameOutcome::Join));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn handles_ping_error_and_close() {
        use std::os::unix::net::UnixStream;
        let (client, server) = UnixStream::pair().unwrap();
        let mut c = Conn { stream: client, nonce: 0, peeked: None };
        let mut s = Conn { stream: server, nonce: 0, peeked: None };
        Conn::configure_timeouts(&c.stream);
        assert_eq!(c.stream.read_timeout().unwrap(), Some(IO_TIMEOUT));
        assert_eq!(c.stream.write_timeout().unwrap(), Some(IO_TIMEOUT));

        // Ping -> Pong echoing exact payload bytes
        let ping_payload = b"{\"nonce\":\"abc-123\"}";
        s.stream.write_all(&raw_frame(OP_PING, ping_payload)).unwrap();
        let (op, raw) = c.read_raw().unwrap();
        assert!(matches!(c.handle_frame(op, &raw), FrameOutcome::Continue));
        let (reply_op, reply_raw) = s.read_raw().unwrap();
        assert_eq!(reply_op, OP_PONG);
        assert_eq!(reply_raw, ping_payload);

        // ERROR frame -> continues cleanly without dropping connection
        s.stream
            .write_all(&frame(OP_FRAME, &json!({ "cmd": "SET_ACTIVITY", "evt": "ERROR", "data": { "code": 4000, "message": "bad" } })))
            .unwrap();
        let (op, raw) = c.read_raw().unwrap();
        assert!(matches!(c.handle_frame(op, &raw), FrameOutcome::Continue));

        // Close frame -> signals Close
        s.stream.write_all(&frame(OP_CLOSE, &json!({ "code": 4001, "message": "closed" }))).unwrap();
        let (op, raw) = c.read_raw().unwrap();
        assert!(matches!(c.handle_frame(op, &raw), FrameOutcome::Close));
    }

    fn text(details: &str, game: &str) -> Text {
        Text { details: details.into(), game: game.into(), buttons: ["Discord".into(), "Obtenir IE Recomp".into()] }
    }

    #[test]
    fn activity_shows_the_logo_without_party() {
        let a = activity(&text("In the launcher", ""), 5);
        assert!(a.get("state").is_none());
        let ice = activity(&text("In the launcher", "Inazuma Eleven 2 - Tempête de Glace"), 5);
        assert_eq!(ice["state"], "Inazuma Eleven 2 - Tempête de Glace");
        assert!(a.get("party").is_none(), "launcher must not advertise a fake party");
        assert_eq!(a["details"], "In the launcher");
        assert_eq!(a["assets"]["large_image"], LOGO);
        assert_eq!(a["timestamps"]["start"], 5);
        assert!(a.get("secrets").is_none(), "Discord refuses buttons next to a join secret");
        assert_eq!(a["buttons"][0], json!({ "label": "Discord", "url": INVITE }));
        assert_eq!(a["buttons"][1], json!({ "label": "Obtenir IE Recomp", "url": DOWNLOAD }));
        assert!(!DOWNLOAD.ends_with(".exe"), "Discord flags a direct .exe link as dangerous");
    }

    #[test]
    fn buttons_are_cut_and_skipped() {
        let mut t = text("In the launcher", "");
        t.buttons = ["A label far longer than the thirty-two characters".into(), " ".into()];
        let a = activity(&t, 5);
        let buttons = a["buttons"].as_array().unwrap();
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0]["label"].as_str().unwrap().chars().count(), 32);
        t.buttons = Default::default();
        assert!(activity(&t, 5).get("buttons").is_none());
    }

    #[test]
    fn protocol_command_quotes_arg() {
        let cmd = protocol_command(std::path::Path::new(r"C:\Program Files\IE Recomp\IE-Recomp.exe"));
        assert_eq!(cmd, "\"C:\\Program Files\\IE Recomp\\IE-Recomp.exe\" \"%1\"");
    }
}
