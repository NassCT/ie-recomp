//! Discord Rich Presence while the launcher is open: "Playing Inazuma Eleven Recomp", "In the
//! launcher", with the launcher's logo. When the game starts, the launcher lets go (it closes
//! its connection, which clears its presence) and the game shows its own, with the chapter and
//! the team's level; when the game exits, the launcher's comes back.
//!
//! Nothing goes over the network: it talks to the Discord app on this PC through its local IPC
//! (a named pipe \\.\pipe\discord-ipc-N on Windows, a socket discord-ipc-N in the runtime
//! directory elsewhere), the protocol of the engine's runtime/src/discord.cpp. A message is a
//! little-endian header (opcode, length) and that many bytes of JSON: 0 HANDSHAKE, 1 FRAME.
//! Without Discord open, it tries again now and then. Off with the game's setting
//! `ui.discord_presence`.

use std::io::{Read, Write};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

/// The "Inazuma Eleven Recomp" application in the Discord Developer Portal: its name follows
/// "Playing" on the profile. The same one as the game's (config/ie2fr/dumps.json of the engine).
const APP_ID: &str = "1579259552942260304";
/// The big picture: the launcher's logo, from this public repository.
pub const LOGO: &str = "https://raw.githubusercontent.com/NassCT/ie-recomp-launcher/main/assets/discord/logo.png";
const RETRY: Duration = Duration::from_secs(20);

enum Msg {
    /// The interface's text for the presence (in the player's language).
    Text(String),
    Enabled(bool),
    GameRunning(bool),
}

static TX: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();

fn send(msg: Msg) {
    if let Some(tx) = TX.get() {
        let _ = tx.lock().map(|tx| tx.send(msg));
    }
}

pub fn set_text(text: String) {
    send(Msg::Text(text));
}
pub fn set_enabled(on: bool) {
    send(Msg::Enabled(on));
}
pub fn set_game_running(on: bool) {
    send(Msg::GameRunning(on));
}

/// Starts the presence thread; `enabled` is the game's setting.
pub fn start(enabled: bool) {
    let (tx, rx) = channel();
    if TX.set(Mutex::new(tx)).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let started = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let (mut text, mut on, mut game) = (String::new(), enabled, false);
        let mut conn: Option<Conn> = None;
        let mut sent = String::new();
        loop {
            let wanted = on && !game && !text.is_empty();
            if !wanted {
                conn = None; // closing clears the presence
                sent.clear();
            } else {
                if conn.is_none() {
                    conn = Conn::open();
                    sent.clear();
                }
                if let Some(c) = &mut conn {
                    if sent != text {
                        if c.set_activity(&activity(&text, started)).is_ok() {
                            sent = text.clone();
                        } else {
                            conn = None;
                        }
                    }
                }
            }
            match rx.recv_timeout(RETRY) {
                Ok(Msg::Text(t)) => text = t,
                Ok(Msg::Enabled(b)) => on = b,
                Ok(Msg::GameRunning(b)) => game = b,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

pub fn activity(details: &str, started: u64) -> Value {
    json!({
        "details": details,
        "timestamps": { "start": started },
        "assets": { "large_image": LOGO, "large_text": "IE Recomp" },
    })
}

/// One message of the IPC: header (opcode, length), then the JSON.
pub fn frame(op: u32, body: &Value) -> Vec<u8> {
    let text = body.to_string();
    let mut out = Vec::with_capacity(8 + text.len());
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

#[cfg(windows)]
type Stream = std::fs::File;
#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;

struct Conn {
    stream: Stream,
    nonce: u64,
}

impl Conn {
    #[cfg(windows)]
    fn connect() -> Option<Stream> {
        (0..10).find_map(|i| std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok())
    }

    #[cfg(unix)]
    fn connect() -> Option<Stream> {
        let base = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
            .iter()
            .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| "/tmp".into());
        for sub in ["", "app/com.discordapp.Discord/", "snap.discord/", ".flatpak/com.discordapp.Discord/xdg-run/"] {
            for i in 0..10 {
                if let Ok(s) = Stream::connect(format!("{base}/{sub}discord-ipc-{i}")) {
                    return Some(s);
                }
            }
        }
        None
    }

    fn open() -> Option<Conn> {
        let stream = Self::connect()?;
        let mut c = Conn { stream, nonce: 0 };
        c.stream.write_all(&frame(0, &json!({ "v": 1, "client_id": APP_ID }))).ok()?;
        let (op, body) = c.read()?;
        (op == 1 && body["evt"] == "READY").then_some(c)
    }

    fn read(&mut self) -> Option<(u32, Value)> {
        let mut head = [0u8; 8];
        self.stream.read_exact(&mut head).ok()?;
        let op = u32::from_le_bytes(head[0..4].try_into().ok()?);
        let len = u32::from_le_bytes(head[4..8].try_into().ok()?) as usize;
        if len > 64 * 1024 {
            return None;
        }
        let mut body = vec![0u8; len];
        self.stream.read_exact(&mut body).ok()?;
        Some((op, serde_json::from_slice(&body).unwrap_or(Value::Null)))
    }

    fn set_activity(&mut self, act: &Value) -> Result<(), ()> {
        self.nonce += 1;
        let cmd = json!({
            "cmd": "SET_ACTIVITY",
            "args": { "pid": std::process::id(), "activity": act },
            "nonce": self.nonce.to_string(),
        });
        self.stream.write_all(&frame(1, &cmd)).map_err(|_| ())?;
        // Discord answers each command; read it so its messages never pile up.
        self.read().map(|_| ()).ok_or(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_has_header_then_json() {
        let f = frame(1, &json!({ "a": 1 }));
        assert_eq!(&f[0..4], &1u32.to_le_bytes());
        assert_eq!(u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize, f.len() - 8);
        assert_eq!(&f[8..], br#"{"a":1}"#);
    }

    /// A fake Discord on a socket: the handshake with our application, then SET_ACTIVITY.
    #[cfg(unix)]
    #[test]
    fn talks_to_discord() {
        use std::os::unix::net::UnixListener;
        let dir = std::env::temp_dir().join(format!("ie-discord-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("discord-ipc-0");
        let _ = std::fs::remove_file(&path);
        let listener = UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let (s, _) = listener.accept().unwrap();
            let mut c = Conn { stream: s, nonce: 0 };
            let (op, hello) = c.read().unwrap();
            assert_eq!((op, hello["client_id"].as_str()), (0, Some(APP_ID)));
            c.stream.write_all(&frame(1, &json!({ "cmd": "DISPATCH", "evt": "READY" }))).unwrap();
            let (op, cmd) = c.read().unwrap();
            c.stream.write_all(&frame(1, &json!({ "cmd": "SET_ACTIVITY", "nonce": cmd["nonce"] }))).unwrap();
            (op, cmd)
        });
        std::env::set_var("XDG_RUNTIME_DIR", &dir);
        let mut conn = Conn::open().expect("handshake");
        conn.set_activity(&activity("Dans le launcher", 7)).expect("activity");
        let (op, cmd) = server.join().unwrap();
        assert_eq!(op, 1);
        assert_eq!(cmd["cmd"], "SET_ACTIVITY");
        assert_eq!(cmd["args"]["activity"]["details"], "Dans le launcher");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn activity_shows_the_logo() {
        let a = activity("In the launcher", 5);
        assert_eq!(a["details"], "In the launcher");
        assert_eq!(a["assets"]["large_image"], LOGO);
        assert_eq!(a["timestamps"]["start"], 5);
    }
}
