//! Online save sent during the session (roadmap 5.2, engine `docs/online/IE1-ONLINE-SAVE.md`).
//!
//! Online, each time the game has written its save in full it writes a signal file (one line of
//! JSON with a growing `seq`, `<NTR_SAVE>.online.json` by default). While the game runs the
//! launcher watches it and sends the `.sav` to the server (`PUT /v1/online/saves/current`), at
//! most once every 3 minutes (the server takes 30 uploads per account per hour), and writes a
//! status file (`<signal>.status`) that the game shows in its online menu. A `409
//! version_mismatch` or a `422` stops the sending for the session: the server's copy is never
//! overwritten. When the game exits, the last save is sent at once if it changed.
//!
//! The logic is kept apart from the clock and the network ([`Autosave::tick`] takes the time and
//! the upload function) so it can be tested without waiting.

use std::path::{Path, PathBuf};

/// At most one upload every 3 minutes during a session (20 per hour, under the server's 30).
pub const UPLOAD_INTERVAL_MS: u64 = 180_000;
/// A network error (or another passing failure) is retried after one minute.
pub const RETRY_MS: u64 = 60_000;
/// How often the signal file is read while the game runs.
pub const POLL_INTERVAL: std::time::Duration = std::time::Duration::from_secs(2);
/// The status file stays under this size (the game reads at most 4 KiB).
const STATUS_MAX: usize = 4096;

/// `<save>.online.json`, the engine's default signal path.
pub fn signal_path(save: &Path) -> PathBuf {
    let mut s = save.as_os_str().to_owned();
    s.push(".online.json");
    PathBuf::from(s)
}

/// `<signal>.status`, written by the launcher and read by the game.
pub fn status_path(signal: &Path) -> PathBuf {
    let mut s = signal.as_os_str().to_owned();
    s.push(".status");
    PathBuf::from(s)
}

/// Before a launch: a signal or a status left by an earlier session must not look current.
pub fn clear_files(signal: &Path) {
    let _ = std::fs::remove_file(signal);
    let _ = std::fs::remove_file(status_path(signal));
}

/// Keep a recovery copy before replacing local bytes with the server's copy. Do not overwrite
/// a different recovery file left by an earlier interrupted session.
pub fn preserve_previous(save: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::{ErrorKind, Write};
    for i in 0..1000 {
        let ext = if i == 0 { "previous.sav".into() } else { format!("previous-{i}.sav") };
        let path = save.with_extension(ext);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                file.write_all(data)?;
                file.sync_all()?;
                return Ok(());
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                if std::fs::read(&path).ok().as_deref() == Some(data) {
                    return Ok(());
                }
            }
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("Too many local online save recovery copies"))
}

/// `<save>.unsent.json`: a session is not finished, and what its local save follows.
fn unsent_path(save: &Path) -> PathBuf {
    let mut s = save.as_os_str().to_owned();
    s.push(".unsent.json");
    PathBuf::from(s)
}

/// Written when a session starts and removed once the server has its last save: the launcher may
/// stop, or the network, before the end. `asked` is a save sent whose answer never came.
fn mark_unsent(save: &Path, base_version: i32, asked: Option<&[u8]>) {
    let line = serde_json::json!({ "base_version": base_version, "asked_sha256": asked.map(crate::account::sha256_hex) }).to_string();
    if let Err(e) = crate::paths::write_whole(&unsent_path(save), line) { eprintln!("[online] unsent save not noted: {e}"); }
}

pub fn clear_unsent(save: &Path) { let _ = std::fs::remove_file(unsent_path(save)); }

/// The local save when it was played after the server's copy and never received: that copy is the
/// one the session started from (or last sent), or a save whose answer was lost.
pub fn unsent_save(save: &Path, version: i32, server_copy: &[u8]) -> Option<Vec<u8>> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(unsent_path(save)).ok()?).ok()?;
    let follows = v.get("base_version").and_then(|b| b.as_i64()) == Some(version.into())
        || v.get("asked_sha256").and_then(|s| s.as_str()).is_some_and(|s| s == crate::account::sha256_hex(server_copy));
    let data = std::fs::read(save).ok().filter(|data| follows && data != server_copy)?;
    let summary = crate::saves::read(&data);
    (summary.valid && !summary.unknown && !summary.empty).then_some(data)
}

/// The character's local saves with an unfinished session, the last written first: an IE2
/// character plays on Fire or Blizzard, each with its own file (`<code>-<character>.sav`).
pub fn unfinished(save: &Path) -> Vec<PathBuf> {
    let Some((dir, name)) = save.parent().zip(save.file_name().and_then(|n| n.to_str())) else { return Vec::new() };
    let Some((_, character)) = name.split_once('-') else { return Vec::new() };
    let mut found: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.file_name().to_str().and_then(|n| n.split_once('-')).is_some_and(|(_, c)| c == character))
        .map(|e| e.path())
        .filter(|p| unsent_path(p).is_file())
        .collect();
    found.sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
    found
}

/// One signal written by the game.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct Signal {
    pub version: u32,
    pub seq: u64,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub at_unix_ms: u64,
}

/// Reads a signal line; `None` when it is not a version-1 signal with a `seq`.
pub fn parse_signal(text: &str) -> Option<Signal> {
    let s: Signal = serde_json::from_str(text.trim()).ok()?;
    (s.version >= 1 && s.seq >= 1).then_some(s)
}

/// What an upload error means for the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadError {
    /// `429`: wait this many seconds.
    RateLimited(u64),
    /// `409 version_mismatch`: the server's copy changed elsewhere; stop.
    Conflict,
    /// `422` (or `400` with a code): the server refused the save; stop, with its code.
    Refused(String),
    /// The server could not be reached: retry after a minute.
    Network,
    /// A temporary gateway/server error (HTTP 5xx).
    Server,
    /// A local save could not be read or was corrupt. Never upload it.
    LocalInvalid,
    /// Anything else (short code): retry after a minute while playing.
    Other(String),
}

/// Sorts an error returned by `account::online_save_upload` (`{"code", "params", "message"}`).
pub fn classify(err: &str) -> UploadError {
    let v: serde_json::Value = serde_json::from_str(err).unwrap_or_default();
    let code = v.get("code").and_then(|c| c.as_str()).unwrap_or("");
    let param = |k: &str| v.get("params").and_then(|p| p.get(k)).and_then(|x| x.as_str()).map(str::to_string);
    match code {
        "online.errors.saveConflict" => UploadError::Conflict,
        "online.errors.saveRefused" => UploadError::Refused(param("reason").unwrap_or_else(|| "refused".into())),
        // This cartridge or this kind of save is not the character's: asking again changes nothing.
        "online.errors.cartridgeMismatch" | "online.errors.ie1OnlineOnly" | "online.errors.ie2OnlineOnly" => UploadError::Refused(code.rsplit('.').next().unwrap_or_default().into()),
        "account.errors.rateLimited" => {
            UploadError::RateLimited(param("seconds").and_then(|s| s.trim().parse().ok()).unwrap_or(60).clamp(1, 3600))
        }
        "account.errors.network" => UploadError::Network,
        "account.errors.httpStatus" if param("status").and_then(|s| s.parse::<u16>().ok()).is_some_and(|s| matches!(s, 500 | 502 | 503 | 504)) => UploadError::Server,
        "online.errors.saveLocalInvalid" => UploadError::LocalInvalid,
        other => UploadError::Other(other.rsplit('.').next().filter(|s| !s.is_empty()).unwrap_or("error").to_string()),
    }
}

impl UploadError {
    /// The code written in the status file.
    fn status_code(&self) -> String {
        match self {
            UploadError::RateLimited(_) => "rate_limited".into(),
            UploadError::Conflict => "version_mismatch".into(),
            UploadError::Refused(c) | UploadError::Other(c) => c.clone(),
            UploadError::Network => "network".into(),
            UploadError::Server => "server".into(),
            UploadError::LocalInvalid => "local_save_invalid".into(),
        }
    }
}

/// Only letters, digits, `_` and `-` are kept in the status file's `error`.
fn clean_code(code: &str) -> String {
    code.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').take(64).collect()
}

/// The status file's line (engine `parse_online_save_status`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Uploaded { version: i32, at: u64 },
    Pending { at: u64 },
    Uploading { at: u64 },
    Error { error: String, at: u64 },
}

impl Status {
    pub fn to_json(&self) -> String {
        let v = match self {
            Status::Uploaded { version, at } => serde_json::json!({ "state": "uploaded", "version": version, "at_unix_ms": at }),
            Status::Pending { at } => serde_json::json!({ "state": "pending", "at_unix_ms": at }),
            Status::Uploading { at } => serde_json::json!({ "state": "uploading", "at_unix_ms": at }),
            Status::Error { error, at } => serde_json::json!({ "state": "error", "error": clean_code(error), "at_unix_ms": at }),
        };
        let mut s = v.to_string();
        s.truncate(STATUS_MAX - 1);
        s
    }

    fn state(&self) -> &'static str {
        match self {
            Status::Uploaded { .. } => "uploaded",
            Status::Pending { .. } => "pending",
            Status::Uploading { .. } => "uploading",
            Status::Error { .. } => "error",
        }
    }
}

/// Writes the status atomically (temporary file, then rename).
fn write_status(path: &Path, status: &Status) {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let line = status.to_json() + "\n";
    if std::fs::write(&tmp, line).is_ok() && std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// What the launcher's Multiplayer page shows about the online save of the session
/// (`online-save-progress` event and `online_save_progress` command).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// The game is running online.
    pub running: bool,
    /// `idle` (nothing to send yet), `pending`, `uploading`, `uploaded` or `error`.
    pub state: String,
    /// The server's version of the online save.
    pub version: Option<i32>,
    /// When the save was last sent during this session (Unix ms).
    pub last_upload_ms: Option<u64>,
    /// Saves sent during this session.
    pub uploads: u32,
    /// The last error, as the launcher's other errors (`{"code", "params", "message"}`).
    pub error: Option<String>,
    /// The sending stopped for this session (conflict or refused save).
    pub stopped: bool,
    /// When the next try is planned (Unix ms), while a save waits.
    pub next_try_ms: Option<u64>,
}

/// The upload function: `(base_version, bytes) -> new version` or the launcher's error string.
pub type Upload<'a> = dyn FnMut(i32, &[u8]) -> Result<i32, String> + 'a;

/// What the final upload did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Final {
    /// Sent (or nothing to send): `uploaded` tells whether anything reached the server this session.
    Done { uploaded: bool, version: i32 },
    /// Not sent: the error (the session's sending stopped, or a failure).
    Failed(String),
    /// Temporary upload failure: try again after this many seconds (the error is kept for the page).
    RetryAfter(u64, String),
}

/// The online save of one session.
pub struct Autosave {
    save_path: PathBuf,
    signal_path: PathBuf,
    status_path: PathBuf,
    base_version: i32,
    /// The bytes the server holds (downloaded before the launch, then each one sent).
    last_sent: Option<Vec<u8>>,
    /// A save sent whose answer never came: the server may hold it.
    asked: Option<Vec<u8>>,
    /// The last signal line read (a restart from the pause menu starts `seq` again at 1).
    last_signal: Option<String>,
    has_signal: bool,
    pending_since: Option<u64>,
    next_allowed_ms: u64,
    /// Set by a conflict or a refused save: nothing more is sent this session.
    stop_error: Option<String>,
    status: Option<Status>,
    progress: Progress,
}

impl Autosave {
    /// `base_version`: the server's version when the session started; `server_copy`: the save as
    /// it was on disk before the launch (the server's copy, or nothing for a new character).
    pub fn new(save_path: PathBuf, signal_path: PathBuf, base_version: i32, server_copy: Option<Vec<u8>>) -> Self {
        let status_path = status_path(&signal_path);
        mark_unsent(&save_path, base_version, None);
        Self {
            save_path,
            signal_path,
            status_path,
            base_version,
            last_sent: server_copy,
            asked: None,
            last_signal: None,
            has_signal: false,
            pending_since: None,
            next_allowed_ms: 0,
            stop_error: None,
            status: None,
            progress: Progress { running: true, state: "idle".into(), version: Some(base_version).filter(|v| *v > 0), ..Default::default() },
        }
    }

    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    pub fn base_version(&self) -> i32 {
        self.base_version
    }

    fn set_status(&mut self, status: Status) {
        if self.status.as_ref() != Some(&status) {
            write_status(&self.status_path, &status);
            self.progress.state = status.state().into();
            self.status = Some(status);
        }
    }

    /// Reads the signal file; true when the game wrote a new one.
    pub fn poll_signal(&mut self) -> bool {
        let Ok(text) = std::fs::read_to_string(&self.signal_path) else { return false };
        if self.last_signal.as_deref() == Some(text.as_str()) {
            return false;
        }
        let fresh = parse_signal(&text).is_some();
        self.has_signal |= fresh;
        self.last_signal = Some(text);
        fresh
    }

    /// Distinguish an unchanged or never-saved game from a damaged local copy.
    fn changed_save(&self) -> Result<Option<Vec<u8>>, ()> {
        let has_saved = self.last_sent.is_some() || self.has_signal;
        let data = match std::fs::read(&self.save_path) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !has_saved => return Ok(None),
            Err(_) => return Err(()),
        };
        if self.last_sent.as_deref() == Some(data.as_slice()) {
            return Ok(None);
        }
        let summary = crate::saves::read(&data);
        if !summary.valid || summary.unknown {
            // A new game may have an unformatted save until its first actual save.
            if !has_saved && data.iter().all(|&b| b == 0 || b == 0xff) {
                return Ok(None);
            }
            return Err(());
        }
        if summary.empty {
            return if has_saved { Err(()) } else { Ok(None) };
        }
        Ok(Some(data))
    }

    /// One step while the game runs: notes a new signal and sends the save when the window allows.
    /// Returns true when the page's state changed.
    pub fn tick(&mut self, now_ms: u64, upload: &mut Upload<'_>) -> bool {
        let before = self.progress.clone();
        if self.poll_signal() {
            self.pending_since.get_or_insert(now_ms);
        }
        if self.stop_error.is_none() {
            if let Some(since) = self.pending_since {
                if now_ms < self.next_allowed_ms {
                    if !matches!(self.status, Some(Status::Error { .. })) {
                        self.set_status(Status::Pending { at: since });
                    }
                    self.progress.next_try_ms = Some(self.next_allowed_ms);
                } else {
                    self.send(now_ms, upload);
                }
            }
        }
        self.progress != before
    }

    fn send(&mut self, now_ms: u64, upload: &mut Upload<'_>) -> Option<UploadError> {
        let data = match self.changed_save() {
            Ok(Some(data)) => data,
            Ok(None) => {
                let recovering = self.progress.error.take().is_some();
                self.pending_since = None;
                self.progress.next_try_ms = None;
                if self.base_version > 0 && (recovering || self.progress.last_upload_ms.is_some()) {
                    let at = self.progress.last_upload_ms.unwrap_or(now_ms);
                    self.set_status(Status::Uploaded { version: self.base_version, at });
                }
                return None;
            }
            Err(()) => {
                // The game may still be writing: retry the local read while it runs, but
                // never tell the player a damaged final save was successfully synced.
                let err = serde_json::json!({"code": "online.errors.saveLocalInvalid", "params": {}, "message": "The local online save could not be read or is damaged"}).to_string();
                self.next_allowed_ms = now_ms + POLL_INTERVAL.as_millis() as u64;
                self.progress.next_try_ms = Some(self.next_allowed_ms);
                self.progress.error = Some(err);
                self.set_status(Status::Error { error: UploadError::LocalInvalid.status_code(), at: now_ms });
                return Some(UploadError::LocalInvalid);
            }
        };
        self.set_status(Status::Uploading { at: now_ms });
        match self.send_in_order(&data, upload) {
            Ok(version) => {
                self.pending_since = None;
                self.next_allowed_ms = now_ms + UPLOAD_INTERVAL_MS;
                self.progress.version = Some(version);
                self.progress.last_upload_ms = Some(now_ms);
                self.progress.uploads += 1;
                self.progress.error = None;
                self.progress.next_try_ms = None;
                self.set_status(Status::Uploaded { version, at: now_ms });
                None
            }
            Err(e) => {
                let kind = classify(&e);
                eprintln!("[online] the online save was not sent: {e}");
                match &kind {
                    UploadError::Conflict | UploadError::Refused(_) => {
                        self.stop_error = Some(e.clone());
                        self.progress.stopped = true;
                        self.pending_since = None;
                        self.progress.next_try_ms = None;
                    }
                    UploadError::RateLimited(secs) => {
                        self.next_allowed_ms = now_ms + secs * 1000;
                        self.progress.next_try_ms = Some(self.next_allowed_ms);
                    }
                    UploadError::Network | UploadError::Server | UploadError::LocalInvalid | UploadError::Other(_) => {
                        self.next_allowed_ms = now_ms + RETRY_MS;
                        self.progress.next_try_ms = Some(self.next_allowed_ms);
                    }
                }
                self.progress.error = Some(e);
                self.set_status(Status::Error { error: kind.status_code(), at: now_ms });
                Some(kind)
            }
        }
    }

    /// Sends `data`, after the save whose answer never came if there is one: the server says
    /// whether it holds it, and `data` then follows the right version instead of being a conflict.
    fn send_in_order(&mut self, data: &[u8], upload: &mut Upload<'_>) -> Result<i32, String> {
        if let Some(asked) = self.asked.clone().filter(|asked| asked != data) {
            match upload(self.base_version, &asked) {
                Ok(version) => self.received(version, asked),
                // Not taken for itself: only the newest save counts.
                Err(e) if matches!(classify(&e), UploadError::Refused(_)) => self.asked = None,
                Err(e) => return Err(e),
            }
        }
        // Noted before asking: the launcher may stop before the answer.
        mark_unsent(&self.save_path, self.base_version, Some(data));
        let version = upload(self.base_version, data).inspect_err(|e| {
            if matches!(classify(e), UploadError::Network | UploadError::Server | UploadError::Other(_)) { self.asked = Some(data.to_vec()); }
        })?;
        self.received(version, data.to_vec());
        Ok(version)
    }

    fn received(&mut self, version: i32, data: Vec<u8>) {
        self.base_version = version;
        self.last_sent = Some(data);
        self.asked = None;
        mark_unsent(&self.save_path, version, None);
    }

    /// When the game has exited: sends the last save at once if it changed (no 3-minute wait).
    pub fn finish(&mut self, now_ms: u64, upload: &mut Upload<'_>) -> Final {
        self.poll_signal();
        if let Some(e) = &self.stop_error {
            self.progress.running = false;
            return Final::Failed(e.clone());
        }
        self.pending_since = Some(now_ms);
        let result = match self.send(now_ms, upload) {
            None => {
                clear_unsent(&self.save_path);
                Final::Done { uploaded: self.progress.uploads > 0, version: self.base_version }
            }
            Some(UploadError::RateLimited(secs)) => {
                return Final::RetryAfter(secs, self.progress.error.clone().unwrap_or_default());
            }
            Some(UploadError::Network | UploadError::Server) => {
                return Final::RetryAfter(RETRY_MS / 1000, self.progress.error.clone().unwrap_or_default());
            }
            Some(_) => Final::Failed(self.progress.error.clone().unwrap_or_default()),
        };
        self.progress.running = false;
        self.progress.next_try_ms = None;
        result
    }

    /// The final upload gave up (the launcher is closing, or too many tries).
    pub fn give_up(&mut self) {
        self.progress.running = false;
        self.progress.next_try_ms = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::tests::{seed_session, spawn_mock, tmp_dir, MockResp};
    use std::sync::{Arc, Mutex};

    fn save(variant: u8) -> Vec<u8> {
        let mut d = crate::saves::tests_save();
        let n = d.len();
        d[n - 1] = variant;
        d
    }

    struct Env {
        dir: PathBuf,
        save: PathBuf,
        signal: PathBuf,
    }

    impl Env {
        fn new(name: &str) -> Self {
            let dir = tmp_dir(&format!("autosave-{name}"));
            let save = dir.join("online").join("YEEF.sav");
            std::fs::create_dir_all(save.parent().unwrap()).unwrap();
            let signal = signal_path(&save);
            Self { dir, save, signal }
        }
        fn game_saves(&self, data: &[u8], seq: u64) {
            std::fs::write(&self.save, data).unwrap();
            let line = format!(r#"{{"version":1,"seq":{seq},"reason":"game_saved","at_unix_ms":{seq}000,"map_id":1202,"save_writes":{seq}}}"#);
            std::fs::write(&self.signal, line + "\n").unwrap();
        }
        fn status(&self) -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(status_path(&self.signal)).unwrap()).unwrap()
        }
    }

    impl Drop for Env {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    /// A mock server for `PUT /v1/online/saves/current`: answers from a list, records the base versions.
    /// The requests the mock server saw: (base version header, body length).
    type Seen = Arc<Mutex<Vec<(String, usize)>>>;

    fn server(answers: Vec<MockResp>) -> (String, Seen, std::thread::JoinHandle<()>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let answers = Mutex::new(answers.into_iter());
        let n = answers.lock().unwrap().len();
        let (url, join) = spawn_mock(n, move |req| {
            assert_eq!(req.target, "/v1/online/saves/current");
            assert!(req.method == "PUT" || req.method == "GET");
            log.lock().unwrap().push((req.headers.get("x-online-base-version").cloned().unwrap_or_default(), req.body.len()));
            answers.lock().unwrap().next().unwrap()
        });
        (url, seen, join)
    }

    fn receipt(version: i32, data: &[u8]) -> MockResp {
        MockResp::json("201 Created", serde_json::json!({"version": version, "sha256": crate::account::sha256_hex(data)}))
    }

    fn uploader(dir: &Path, url: &str) -> impl FnMut(i32, &[u8]) -> Result<i32, String> {
        let (dir, url) = (dir.to_path_buf(), url.to_string());
        move |base, data| crate::account::online_save_upload(&dir, &url, base, data)
    }

    #[test]
    fn paths_and_clearing_follow_the_engine() {
        let env = Env::new("paths");
        assert!(env.signal.to_string_lossy().ends_with("YEEF.sav.online.json"));
        assert!(status_path(&env.signal).to_string_lossy().ends_with("YEEF.sav.online.json.status"));
        std::fs::write(&env.signal, "x").unwrap();
        std::fs::write(status_path(&env.signal), "x").unwrap();
        clear_files(&env.signal);
        assert!(!env.signal.exists() && !status_path(&env.signal).exists());
        assert_eq!(parse_signal(r#"{"version":1,"seq":3,"reason":"exit","at_unix_ms":5}"#).map(|s| s.seq), Some(3));
        assert!(parse_signal("{\"version\":1").is_none());
        let s = Status::Error { error: "bad code!\n{x}".into(), at: 1 }.to_json();
        assert_eq!(s, r#"{"at_unix_ms":1,"error":"badcodex","state":"error"}"#);
    }

    #[test]
    fn a_new_seq_uploads_and_keeps_the_returned_version() {
        let env = Env::new("seq");
        let (url, seen, join) = server(vec![
            receipt(8, &save(1)),
            receipt(9, &save(2)),
        ]);
        seed_session(&env.dir, &url, crate::account::now_secs() + 600);
        std::fs::write(&env.save, save(0)).unwrap();
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 7, Some(save(0)));
        let mut up = uploader(&env.dir, &url);
        assert!(!a.tick(1_000, &mut up), "no signal yet: nothing happens");
        env.game_saves(&save(1), 1);
        assert!(a.tick(2_000, &mut up));
        assert_eq!(a.base_version(), 8);
        assert_eq!(env.status(), serde_json::json!({ "state": "uploaded", "version": 8, "at_unix_ms": 2000 }));
        // The same signal read again sends nothing.
        assert!(!a.tick(3_000, &mut up));
        // After the window, a new seq is sent with the new base version.
        env.game_saves(&save(2), 2);
        a.tick(2_000 + UPLOAD_INTERVAL_MS, &mut up);
        assert_eq!(a.progress().uploads, 2);
        join.join().unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["7", "8"]);
    }

    #[test]
    fn a_save_never_received_stays_noted_until_the_server_has_it() {
        let env = Env::new("unsent");
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 4, Some(save(0)));
        let mut down = |_: i32, _: &[u8]| Err(r#"{"code":"account.errors.network","params":{},"message":""}"#.to_string());
        env.game_saves(&save(1), 1);
        a.tick(1_000, &mut down);
        env.game_saves(&save(2), 2); // while waiting for the next try
        a.tick(2_000, &mut down);
        drop(a); // the launcher stops here
        env.game_saves(&save(3), 3); // the game may go on without the launcher
        assert_eq!(unsent_save(&env.save, 4, &save(0)), Some(save(3)));
        assert_eq!(unsent_save(&env.save, 5, &save(1)), Some(save(3)), "the server had received the first one");
        assert_eq!(unsent_save(&env.save, 5, &save(9)), None, "played elsewhere since");
        mark_unsent(&env.save, 0, None);
        assert_eq!(unsent_save(&env.save, 0, &[]), Some(save(3)), "a first save the server never had");
        mark_unsent(&env.save, 4, None);
        std::fs::write(&env.save, b"damaged").unwrap();
        assert_eq!(unsent_save(&env.save, 4, &save(0)), None);
        std::fs::write(&env.save, save(2)).unwrap();
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 4, Some(save(0)));
        assert!(matches!(a.finish(3_000, &mut |_, _| Ok(5)), Final::Done { version: 5, .. }));
        assert_eq!(unsent_save(&env.save, 4, &save(0)), None);
    }

    #[test]
    fn a_newer_save_after_a_lost_answer_is_not_a_conflict() {
        let env = Env::new("lost-then-newer");
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 4, Some(save(0)));
        // The server takes the save, its answer is lost.
        env.game_saves(&save(1), 1);
        a.tick(1_000, &mut |_, _| Err(r#"{"code":"account.errors.network","params":{},"message":""}"#.to_string()));
        env.game_saves(&save(2), 2);
        let mut held = (5, save(1));
        a.tick(1_000 + RETRY_MS, &mut |base, data| {
            if data != held.1.as_slice() {
                if base != held.0 { return Err(r#"{"code":"online.errors.saveConflict","params":{},"message":""}"#.to_string()); }
                held = (base + 1, data.to_vec());
            }
            Ok(held.0)
        });
        assert_eq!((a.base_version(), a.progress().stopped), (6, false));
        assert_eq!(held, (6, save(2)));
    }

    #[test]
    fn an_unfinished_session_is_found_on_the_other_edition() {
        let env = Env::new("editions");
        let (fire, ice, other) = (env.dir.join("YEES-a-1.sav"), env.dir.join("YEET-a-1.sav"), env.dir.join("YEES-b-1.sav"));
        for path in [&fire, &other] { std::fs::write(path, save(1)).unwrap(); mark_unsent(path, 4, None); }
        std::fs::write(&ice, save(0)).unwrap();
        assert_eq!(unfinished(&ice), [fire]);
    }

    #[test]
    fn a_lost_answer_is_not_a_conflict() {
        let env = Env::new("lost-answer");
        let held = save(1);
        let sha = crate::account::sha256_hex(&held);
        let (url, join) = crate::account::tests::spawn_mock_with_headers(2, move |req| match req.method.as_str() {
            "PUT" => (MockResp::json("409 Conflict", serde_json::json!({ "error": "version_mismatch" })), String::new()),
            _ => (MockResp::bytes("200 OK", held.clone()), format!("X-Online-Version: 8\r\nETag: \"{sha}\"\r\n")),
        });
        seed_session(&env.dir, &url, crate::account::now_secs() + 600);
        assert_eq!(uploader(&env.dir, &url)(7, &save(1)), Ok(8));
        join.join().unwrap();
    }

    #[test]
    fn uploads_wait_three_minutes_and_send_the_newest_file() {
        let env = Env::new("throttle");
        let (url, seen, join) = server(vec![
            receipt(2, &save(1)),
            receipt(3, &save(3)),
        ]);
        seed_session(&env.dir, &url, crate::account::now_secs() + 600);
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 1, None);
        let mut up = uploader(&env.dir, &url);
        env.game_saves(&save(1), 1);
        a.tick(10_000, &mut up);
        env.game_saves(&save(2), 2);
        a.tick(70_000, &mut up);
        assert_eq!(env.status(), serde_json::json!({ "state": "pending", "at_unix_ms": 70000 }));
        env.game_saves(&save(3), 3);
        a.tick(150_000, &mut up);
        assert_eq!(a.progress().uploads, 1, "still inside the 3 minutes");
        assert_eq!(a.progress().next_try_ms, Some(10_000 + UPLOAD_INTERVAL_MS));
        a.tick(10_000 + UPLOAD_INTERVAL_MS, &mut up);
        assert_eq!(a.progress().uploads, 2);
        assert_eq!(env.status()["state"], "uploaded");
        join.join().unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(std::fs::read(&env.save).unwrap(), save(3), "the newest file was the one sent");
    }

    #[test]
    fn a_429_waits_for_retry_after() {
        let env = Env::new("429");
        let (url, seen, join) = server(vec![
            MockResp::json("429 Too Many Requests", serde_json::json!({ "error": "rate_limited" })).with_retry_after("600"),
            receipt(5, &save(1)),
        ]);
        seed_session(&env.dir, &url, crate::account::now_secs() + 600);
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 4, None);
        let mut up = uploader(&env.dir, &url);
        env.game_saves(&save(1), 1);
        a.tick(1_000, &mut up);
        assert_eq!(env.status(), serde_json::json!({ "state": "error", "error": "rate_limited", "at_unix_ms": 1000 }));
        assert_eq!(a.progress().next_try_ms, Some(601_000));
        a.tick(1_000 + UPLOAD_INTERVAL_MS, &mut up);
        assert_eq!(seen.lock().unwrap().len(), 1, "Retry-After is longer than the 3 minutes");
        a.tick(601_000, &mut up);
        assert_eq!(a.base_version(), 5);
        assert_eq!(env.status()["state"], "uploaded");
        join.join().unwrap();
    }

    #[test]
    fn a_conflict_or_a_refusal_stops_the_session() {
        for (answers, code) in [
            // After a conflict the launcher asks what the server holds: here, nothing it knows.
            (vec![MockResp::json("409 Conflict", serde_json::json!({ "error": "version_mismatch" })), MockResp::json("404 Not Found", serde_json::json!({}))], "version_mismatch"),
            (vec![MockResp::json("422 Unprocessable Entity", serde_json::json!({ "error": "initial_chapter_too_high" }))], "initial_chapter_too_high"),
        ] {
            let env = Env::new(code);
            let asked = answers.len();
            let (url, seen, join) = server(answers);
            seed_session(&env.dir, &url, crate::account::now_secs() + 600);
            let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 3, None);
            let mut up = uploader(&env.dir, &url);
            env.game_saves(&save(1), 1);
            a.tick(1_000, &mut up);
            assert!(a.progress().stopped);
            assert_eq!(env.status(), serde_json::json!({ "state": "error", "error": code, "at_unix_ms": 1000 }));
            env.game_saves(&save(2), 2);
            a.tick(1_000 + 10 * UPLOAD_INTERVAL_MS, &mut up);
            assert!(matches!(a.finish(2_000 + 10 * UPLOAD_INTERVAL_MS, &mut up), Final::Failed(_)));
            join.join().unwrap();
            assert_eq!(seen.lock().unwrap().len(), asked, "{code}: nothing more is sent");
            assert_eq!(a.base_version(), 3);
        }
    }

    #[test]
    fn a_wrong_online_save_receipt_never_confirms_or_replaces_local_progress() {
        let env = Env::new("bad-receipt");
        let (url, seen, join) = server(vec![
            MockResp::json("201 Created", serde_json::json!({"version": 6, "sha256": "wrong"})),
        ]);
        seed_session(&env.dir, &url, crate::account::now_secs() + 600);
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 5, Some(save(0)));
        let mut up = uploader(&env.dir, &url);
        let local = save(1);
        env.game_saves(&local, 1);
        assert!(matches!(a.finish(2_000, &mut up), Final::Failed(e) if e.contains("account.errors.badResponse")));
        assert_eq!(a.base_version(), 5);
        assert_eq!(a.progress().uploads, 0);
        assert_eq!(a.progress().last_upload_ms, None);
        assert_eq!(env.status()["state"], "error");
        assert_eq!(std::fs::read(&env.save).unwrap(), local);
        join.join().unwrap();
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn unchanged_and_invalid_saves_are_not_uploaded_but_only_unchanged_is_successful() {
        let env = Env::new("unchanged");
        let mut calls = 0;
        let mut up = |_: i32, _: &[u8]| -> Result<i32, String> {
            calls += 1;
            Ok(1)
        };
        // The server's copy, saved again without change, then an invalid file.
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 6, Some(save(0)));
        env.game_saves(&save(0), 1);
        a.tick(1_000, &mut up);
        assert_eq!(a.finish(2_000, &mut up), Final::Done { uploaded: false, version: 6 });
        env.game_saves(b"not a save", 2);
        a.tick(UPLOAD_INTERVAL_MS * 2, &mut up);
        assert!(matches!(a.finish(UPLOAD_INTERVAL_MS * 3, &mut up), Final::Failed(e) if e.contains("saveLocalInvalid")));
        assert_eq!(calls, 0);
        assert_eq!(env.status()["error"], "local_save_invalid");
    }

    #[test]
    fn the_exit_upload_skips_the_window_and_a_network_error_retries_in_a_minute() {
        let env = Env::new("exit");
        let mut answers = vec![Err(r#"{"code":"account.errors.network","params":{},"message":"x"}"#.to_string()), Ok(11), Ok(12)].into_iter();
        let mut up = |_: i32, _: &[u8]| answers.next().unwrap();
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 10, None);
        env.game_saves(&save(1), 1);
        a.tick(1_000, &mut up);
        assert_eq!(env.status()["error"], "network");
        assert_eq!(a.progress().next_try_ms, Some(1_000 + RETRY_MS));
        a.tick(1_000 + RETRY_MS, &mut up);
        assert_eq!(a.base_version(), 11);
        // The game quits 10 s later with a newer save: sent at once.
        std::fs::write(&env.save, save(2)).unwrap();
        assert_eq!(a.finish(11_000 + RETRY_MS, &mut up), Final::Done { uploaded: true, version: 12 });
        assert!(!a.progress().running);
    }

    #[test]
    fn the_exit_upload_retries_a_network_drop_and_temporary_server_failure() {
        let env = Env::new("exit-network");
        let network = r#"{"code":"account.errors.network"}"#.to_string();
        let server = r#"{"code":"account.errors.httpStatus","params":{"status":"503"}}"#.to_string();
        let mut answers = vec![Err(network), Err(server), Ok(9)].into_iter();
        let mut up = |base: i32, data: &[u8]| {
            assert_eq!(base, 8);
            assert_eq!(data, save(1));
            answers.next().unwrap()
        };
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 8, Some(save(0)));
        env.game_saves(&save(1), 1);
        for now in [1_000, 1_000 + RETRY_MS] {
            assert!(matches!(a.finish(now, &mut up), Final::RetryAfter(60, _)));
            assert!(a.progress().running);
            assert_eq!(a.base_version(), 8);
        }
        assert_eq!(a.finish(1_000 + 2 * RETRY_MS, &mut up), Final::Done { uploaded: true, version: 9 });
        assert!(!a.progress().running);
    }

    #[test]
    fn recovery_copies_are_not_overwritten_or_duplicated() {
        let env = Env::new("recovery-copies");
        preserve_previous(&env.save, b"first").unwrap();
        preserve_previous(&env.save, b"second").unwrap();
        preserve_previous(&env.save, b"second").unwrap();
        assert_eq!(std::fs::read(env.save.with_extension("previous.sav")).unwrap(), b"first");
        assert_eq!(std::fs::read(env.save.with_extension("previous-1.sav")).unwrap(), b"second");
        assert!(!env.save.with_extension("previous-2.sav").exists());
    }

    #[test]
    fn a_new_game_without_a_save_is_not_an_error() {
        let env = Env::new("no-first-save");
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 0, None);
        let mut up = |_: i32, _: &[u8]| panic!("a new game without a save must not upload");
        assert_eq!(a.finish(1_000, &mut up), Final::Done { uploaded: false, version: 0 });
    }

    #[test]
    fn the_exit_upload_reports_a_429() {
        let env = Env::new("exit429");
        let mut up = |_: i32, _: &[u8]| -> Result<i32, String> {
            Err(crate::account::map_http_error(reqwest::StatusCode::TOO_MANY_REQUESTS, Some("90"), "{}"))
        };
        let mut a = Autosave::new(env.save.clone(), env.signal.clone(), 1, None);
        std::fs::write(&env.save, save(1)).unwrap();
        assert!(matches!(a.finish(5, &mut up), Final::RetryAfter(90, _)));
        assert!(a.progress().running, "a retry is planned");
    }
}
