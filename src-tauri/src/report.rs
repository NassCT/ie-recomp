//! Bug reports and the game's logs (decision record 0008, roadmap 2.3.h).
//!
//! Every game started from the window writes its output (stdout and stderr) to
//! `logs/game/<stem>-<YYYY-MM-DD_HH-MM-SS>.log` in the data folder, UTC, the last 10 kept per
//! game. With the diagnostic mode (Settings › Advanced), the game is also asked for its detailed
//! logs ([`DIAGNOSTIC_ENV`]), which change nothing in the game itself.
//!
//! A bug report is sent to the project's Discord bot (`NassCT/ie-recomp-bot`): a multipart POST to
//! `{REPORT_URL}/report` with the fields title, description, game, game_version,
//! launcher_version, platform, discord_user (optional) and the files (`files[]`: screenshots, then
//! the log). The address is given at build time (`IE_REPORT_URL`); without it, or when sending
//! fails, the report can be saved as a .zip (report.json and its files) to send by hand.

use crate::error::fail;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Where reports go, set by the CI (`IE_REPORT_URL`): a Discord webhook of the Bugs forum channel
/// (`https://discord.com/api/webhooks/...`), or the bot's address (`{url}/report`); none: reports
/// are saved only.
pub const REPORT_URL: Option<&str> = option_env!("IE_REPORT_URL");
/// The forum tags given to a report posted through a webhook (`IE_REPORT_TAGS`: ids, comma
/// separated); none or empty: no tag.
pub const REPORT_TAGS: Option<&str> = option_env!("IE_REPORT_TAGS");
/// Reports sent from one install: at most 3 in 10 minutes and 10 in a day (a webhook has no limit
/// of its own).
const RATE_LIMITS: &[(u64, usize)] = &[(600, 3), (86_400, 10)];
/// What a webhook takes at most in files (Discord's limit is 10 MB for the whole message).
const WEBHOOK_FILES_BYTES: usize = 9 * 1024 * 1024 + 512 * 1024;
/// A log sent through a webhook: its end, at most.
const WEBHOOK_LOG_BYTES: usize = 2 * 1024 * 1024;
/// Screenshots in a report: how many, and the size of each.
pub const MAX_SHOTS: usize = 3;
pub const MAX_SHOT_BYTES: usize = 8 * 1024 * 1024;
/// The logs kept per game.
const KEPT_LOGS: usize = 10;
/// A log sent with a report: its end, at most.
const MAX_LOG_BYTES: usize = 4 * 1024 * 1024;
/// The log shown in the logs window: its end, at most.
pub const SHOWN_LOG_BYTES: usize = 512 * 1024;

/// The engine's detailed logs asked in diagnostic mode (runtime: `getenv("NTR_...")`). Only logs:
/// frame pacing and the audio queue every second, the 3D counters once a second, the wireless
/// state changes. Nothing that changes how the game plays.
pub const DIAGNOSTIC_ENV: &[(&str, &str)] = &[("NTR_PACING_LOG", "1"), ("NTR_LOG_3D", "1"), ("NTR_LOG_WM", "1")];

/// The game logs' folder.
pub fn logs_dir(data: &Path) -> PathBuf {
    data.join("logs").join("game")
}

// ---------- dates ----------

/// `YYYY-MM-DD_HH-MM-SS` (UTC) of a time.
pub fn stamp(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // Days since 1970 to a civil date (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rest / 3600, rest % 3600 / 60, rest % 60)
}

// ---------- the game's logs ----------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFile {
    /// The file name, used as the identifier.
    pub name: String,
    /// The game's files stem (`ie2firestorm`, `ie2blizzard`, `ie1`…).
    pub game: String,
    /// When it was started, `YYYY-MM-DD_HH-MM-SS` UTC (from its name).
    pub started: String,
    /// Date of the last change, in milliseconds since 1970.
    pub modified: u64,
    pub size: u64,
}

/// The game and the start of a log's name (`ie2firestorm-2026-12-10_14-03-22.log`).
fn parse_name(name: &str) -> Option<(&str, &str)> {
    let base = name.strip_suffix(".log")?;
    let cut = base.len().checked_sub(20)?;
    let (game, date) = (base.get(..cut)?, base.get(cut + 1..)?);
    let ok = base.as_bytes()[cut] == b'-' && !game.is_empty() && date.len() == 19 && date.bytes().enumerate().all(|(i, c)| match i {
        4 | 7 | 13 | 16 => c == b'-',
        10 => c == b'_',
        _ => c.is_ascii_digit(),
    });
    ok.then_some((game, date))
}

/// The logs, most recent first.
pub fn list(dir: &Path) -> Vec<LogFile> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<LogFile> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (game, started) = parse_name(&name)?;
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis() as u64;
            Some(LogFile { game: game.to_string(), started: started.to_string(), name, modified, size: meta.len() })
        })
        .collect();
    out.sort_by(|a, b| b.started.cmp(&a.started).then_with(|| b.name.cmp(&a.name)));
    out
}

/// A log of the folder, by its name (nothing else: no path).
fn log_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let path = dir.join(name);
    if name.contains(['/', '\\']) || parse_name(name).is_none() || !path.is_file() {
        return Err(fail("logs.notALog").with("name", name).into());
    }
    Ok(path)
}

/// A new log for a game started now, with what a bug report needs first; the oldest beyond the
/// last 10 of that game are removed.
pub fn create(dir: &Path, stem: &str, header: &str) -> Result<(std::fs::File, PathBuf), String> {
    std::fs::create_dir_all(dir).map_err(|e| fail("fs.createFailed").with("path", dir.display()).detail(e))?;
    let path = dir.join(format!("{stem}-{}.log", stamp(SystemTime::now())));
    let mut file = std::fs::File::create(&path).map_err(|e| fail("fs.writeFailed").with("path", path.display()).detail(e))?;
    let _ = file.write_all(header.as_bytes());
    let _ = file.flush();
    prune(dir, stem);
    Ok((file, path))
}

/// Keeps the last [`KEPT_LOGS`] logs of a game.
fn prune(dir: &Path, stem: &str) {
    for old in list(dir).into_iter().filter(|l| l.game == stem).skip(KEPT_LOGS) {
        let _ = std::fs::remove_file(dir.join(old.name));
    }
}

/// The first lines of a game's log: versions, platform, mode.
pub fn header(launcher: &str, kit: Option<&str>, v: &crate::cartridge::Version, diagnostic: bool) -> String {
    let env = if diagnostic { DIAGNOSTIC_ENV.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ") } else { "-".into() };
    format!(
        "IE Recomp launcher {launcher}, kit {}\nGame: {} ({}, {})\nPlatform: {}\nStarted: {} UTC\nDiagnostic mode: {}\nEnvironment: {env}\n----\n",
        kit.unwrap_or("-"),
        v.title,
        v.code,
        v.stem,
        platform(),
        stamp(SystemTime::now()).replacen('_', " ", 1),
        if diagnostic { "on" } else { "off" },
    )
}

/// The end of a text file, at most `max` bytes, from the start of a line.
fn tail(bytes: &[u8], max: usize) -> (&[u8], bool) {
    if bytes.len() <= max {
        return (bytes, false);
    }
    let mut cut = &bytes[bytes.len() - max..];
    if let Some(nl) = cut.iter().position(|&b| b == b'\n') {
        cut = &cut[nl + 1..];
    }
    (cut, true)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogText {
    pub text: String,
    /// Only the end is shown (the file is longer).
    pub truncated: bool,
    pub size: u64,
}

/// A log's text (its end if it is long).
pub fn read(dir: &Path, name: &str, max: usize) -> Result<LogText, String> {
    let path = log_path(dir, name)?;
    let bytes = std::fs::read(&path).map_err(|e| fail("fs.readFailed").with("path", path.display()).detail(e))?;
    let (end, truncated) = tail(&bytes, max);
    Ok(LogText { text: String::from_utf8_lossy(end).into_owned(), truncated, size: bytes.len() as u64 })
}

/// Copies a log where the player chose.
pub fn export(dir: &Path, name: &str, to: &Path) -> Result<(), String> {
    let path = log_path(dir, name)?;
    std::fs::copy(&path, to).map(|_| ()).map_err(|e| fail("logs.exportFailed").with("path", to.display()).detail(e).into())
}

/// Puts a log's text on the clipboard.
pub fn copy(dir: &Path, name: &str) -> Result<(), String> {
    let text = read(dir, name, MAX_LOG_BYTES)?.text;
    arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).map_err(|e| fail("logs.copyFailed").detail(e).into())
}

// ---------- the platform and the install ----------

/// The system, its version when it is easy to read, and the processor: `Linux (Fedora Linux
/// 41) x86_64`, `Windows x86_64`, `macOS 15.1 aarch64`.
pub fn platform() -> String {
    let arch = std::env::consts::ARCH;
    match std::env::consts::OS {
        "linux" => {
            let pretty = std::fs::read_to_string("/etc/os-release").ok().and_then(|t| {
                t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string())
            });
            match pretty {
                Some(p) => format!("Linux ({p}) {arch}"),
                None => format!("Linux {arch}"),
            }
        }
        "macos" => {
            let v = std::process::Command::new("sw_vers").arg("-productVersion").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
            format!("macOS {} {arch}", v.unwrap_or_default()).replace("  ", " ")
        }
        "windows" => format!("Windows {arch}"),
        os => format!("{os} {arch}"),
    }
}

/// A random id for this install (the bot limits the reports per machine), made once and kept
/// in the launcher's settings. Nothing about the player or the computer is in it.
pub fn install_id(data: &Path) -> String {
    let mut s = crate::settings::load(data);
    if let Some(id) = s.install_id.as_ref().filter(|id| id.len() == 32) {
        return id.clone();
    }
    let id = random_id();
    s.install_id = Some(id.clone());
    let _ = crate::settings::save(data, &s);
    id
}

fn random_id() -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    h.update(now.as_nanos().to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    // The addresses the system gave this run (randomised), and the hasher's random keys.
    let local = 0u8;
    h.update((&local as *const u8 as usize).to_le_bytes());
    use std::hash::{BuildHasher, Hasher};
    let mut k = std::collections::hash_map::RandomState::new().build_hasher();
    k.write_u128(now.as_nanos());
    h.update(k.finish().to_le_bytes());
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

// ---------- the report ----------

/// A screenshot from the form: its name and its bytes in base64.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shot {
    pub name: String,
    pub data: String,
}

/// The report written in the form.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub title: String,
    pub description: String,
    pub game: String,
    pub game_version: String,
    pub launcher_version: String,
    pub platform: String,
    #[serde(default)]
    pub discord_user: Option<String>,
    #[serde(default)]
    pub shots: Vec<Shot>,
    /// The log joined (its name in `logs/game/`).
    #[serde(default)]
    pub log: Option<String>,
}

/// A file joined to the report.
#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub name: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

/// The base64 of the browser (`FileReader`), standard alphabet, padding optional.
fn base64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    };
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let v: Vec<u8> = chunk.iter().map(|&c| value(c)).collect::<Option<_>>()?;
        let n = v.iter().enumerate().fold(0u32, |n, (i, &x)| n | (u32::from(x) << (18 - 6 * i)));
        if v.len() == 1 {
            return None;
        }
        out.extend_from_slice(&n.to_be_bytes()[1..v.len()]);
    }
    Some(out)
}

/// Base64, standard alphabet with padding (what `data:` addresses read).
fn to_base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (u32::from(b) << (16 - 8 * i)));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// A picture chosen or dropped on the form (a path: the window gives paths, not files), checked
/// and read for the form.
pub fn load_picture(path: &Path) -> Result<Shot, String> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let size = std::fs::metadata(path).map_err(|e| fail("fs.readFailed").with("path", path.display()).detail(e))?.len();
    if size > MAX_SHOT_BYTES as u64 {
        return Err(fail("report.shotTooBig").with("name", &name).with("max", MAX_SHOT_BYTES / 1024 / 1024).into());
    }
    let bytes = std::fs::read(path).map_err(|e| fail("fs.readFailed").with("path", path.display()).detail(e))?;
    picture_type(&bytes).ok_or_else(|| fail("report.badShot").with("name", &name))?;
    Ok(Shot { name, data: to_base64(&bytes) })
}

/// The picture's type, from its first bytes: PNG, JPEG or WebP only.
fn picture_type(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(("image/png", "png"))
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(("image/jpeg", "jpg"))
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else {
        None
    }
}

/// A name safe for a file in a .zip or a form: letters, digits, `-_.`, 60 characters at most.
fn safe_name(name: &str) -> String {
    let stem = Path::new(name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let s: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).take(60).collect();
    if s.trim_matches('_').is_empty() { "screenshot".into() } else { s }
}

/// The report checked, and its files: the screenshots, then the log (its end).
pub fn files(r: &Report, logs: &Path) -> Result<Vec<File>, String> {
    if r.title.trim().is_empty() {
        return Err(fail("report.noTitle").into());
    }
    if r.shots.len() > MAX_SHOTS {
        return Err(fail("report.tooManyShots").with("max", MAX_SHOTS).into());
    }
    let mut out = Vec::new();
    for (i, s) in r.shots.iter().enumerate() {
        let bytes = base64(&s.data).ok_or_else(|| fail("report.badShot").with("name", &s.name))?;
        if bytes.len() > MAX_SHOT_BYTES {
            return Err(fail("report.shotTooBig").with("name", &s.name).with("max", MAX_SHOT_BYTES / 1024 / 1024).into());
        }
        let (mime, ext) = picture_type(&bytes).ok_or_else(|| fail("report.badShot").with("name", &s.name))?;
        out.push(File { name: format!("{}-{}.{ext}", i + 1, safe_name(&s.name)), mime, bytes });
    }
    if let Some(name) = &r.log {
        let path = log_path(logs, name)?;
        let bytes = std::fs::read(&path).map_err(|e| fail("fs.readFailed").with("path", path.display()).detail(e))?;
        out.push(File { name: name.clone(), mime: "text/plain", bytes: tail(&bytes, MAX_LOG_BYTES).0.to_vec() });
    }
    Ok(out)
}

/// The text fields, in the bot's names; long texts are cut (Discord's limits).
fn fields(r: &Report) -> Vec<(&'static str, String)> {
    let cut = |s: &str, n: usize| s.trim().chars().take(n).collect::<String>();
    let mut out = vec![
        ("title", cut(&r.title, 100)),
        ("description", cut(&r.description, 3500)),
        ("game", cut(&r.game, 100)),
        ("game_version", cut(&r.game_version, 100)),
        ("launcher_version", cut(&r.launcher_version, 40)),
        ("platform", cut(&r.platform, 100)),
    ];
    if let Some(u) = r.discord_user.as_deref().map(|u| cut(u, 40)).filter(|u| !u.is_empty()) {
        out.push(("discord_user", u));
    }
    out
}

/// A multipart/form-data body; returns it with its boundary.
fn multipart(fields: &[(&str, String)], files: &[File]) -> (Vec<u8>, String) {
    let boundary = format!("----ie-recomp-{}", random_id());
    let mut body = Vec::new();
    for (k, v) in fields {
        let _ = write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n");
    }
    for f in files {
        let _ = write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"files[]\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n", f.name, f.mime);
        body.extend_from_slice(&f.bytes);
        body.extend_from_slice(b"\r\n");
    }
    let _ = write!(body, "--{boundary}--\r\n");
    (body, boundary)
}

// ---------- a Discord webhook (the Bugs forum channel) ----------

/// The address is a Discord webhook (otherwise the bot's address).
pub fn is_webhook(url: &str) -> bool {
    ["https://discord.com/api/webhooks/", "https://discordapp.com/api/webhooks/", "https://canary.discord.com/api/webhooks/", "https://ptb.discord.com/api/webhooks/"]
        .iter()
        .any(|p| url.starts_with(p))
}

/// The text with no mention that pings: @everyone, @here and `<@…>` get a zero-width space.
pub fn no_mentions(text: &str) -> String {
    text.replace("@everyone", "@\u{200B}everyone").replace("@here", "@\u{200B}here").replace("<@", "<\u{200B}@")
}

/// The forum tags' ids of `IE_REPORT_TAGS` (digits only, others ignored).
fn tags(list: Option<&str>) -> Vec<String> {
    list.unwrap_or("").split(',').map(str::trim).filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())).map(String::from).take(5).collect()
}

/// The first 8 hex digits of the install id's SHA-256: the reports of one install can be told
/// apart without the id itself.
fn install_tag(id: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(id.as_bytes()).iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// The files that fit in one webhook message: the log cut to its last 2 MB, then the largest
/// screenshots left out until the whole fits. Returns how many screenshots were left out.
fn fit_webhook(mut files: Vec<File>) -> (Vec<File>, usize) {
    for f in files.iter_mut().filter(|f| f.mime == "text/plain") {
        let (end, cut) = tail(&f.bytes, WEBHOOK_LOG_BYTES);
        if cut {
            f.bytes = end.to_vec();
        }
    }
    let mut dropped = 0;
    while files.iter().map(|f| f.bytes.len()).sum::<usize>() > WEBHOOK_FILES_BYTES {
        let Some(i) = files.iter().enumerate().filter(|(_, f)| f.mime != "text/plain").max_by_key(|(_, f)| f.bytes.len()).map(|(i, _)| i) else { break };
        files.remove(i);
        dropped += 1;
    }
    (files, dropped)
}

/// The webhook's `payload_json`: a new post of the forum named `[game] title`, one embed with the
/// report, no mention allowed, the forum tags of `IE_REPORT_TAGS`.
pub fn webhook_payload(r: &Report, install: &str, dropped: usize, tag_list: Option<&str>) -> serde_json::Value {
    let cut = |s: &str, n: usize| no_mentions(&s.trim().chars().take(n).collect::<String>());
    let or_dash = |s: String| if s.is_empty() { "-".to_string() } else { s };
    let mut thread = format!("[{}] {}", r.game.trim(), r.title.trim());
    if thread.chars().count() > 100 {
        thread = thread.chars().take(99).collect::<String>() + "…";
    }
    let mut description = cut(&r.description, 3800);
    if dropped > 0 {
        description.push_str(&format!("\n\n*{dropped} screenshot(s) left out: the message was over 10 MB.*"));
    }
    let field = |name: &str, value: String, inline: bool| serde_json::json!({ "name": name, "value": or_dash(value), "inline": inline });
    let discord = r.discord_user.as_deref().map(|u| cut(u, 40)).filter(|u| !u.is_empty()).map(|u| format!("{u} (not verified)")).unwrap_or_default();
    let mut payload = serde_json::json!({
        "thread_name": no_mentions(&thread),
        "embeds": [{
            "title": cut(&r.title, 250),
            "description": or_dash(description),
            "color": 0x3ad0ff,
            "fields": [
                field("Game", cut(&r.game, 200), true),
                field("Game version", cut(&r.game_version, 200), true),
                field("Launcher", cut(&r.launcher_version, 40), true),
                field("Platform", cut(&r.platform, 200), true),
                field("Discord", discord, true),
                field("Install", install_tag(install), true),
            ],
            "footer": { "text": "Sent from the IE Recomp launcher" },
        }],
        "allowed_mentions": { "parse": [] },
    });
    let tags = tags(tag_list);
    if !tags.is_empty() {
        payload["applied_tags"] = tags.into();
    }
    payload
}

/// A multipart body for a webhook: `payload_json`, then the files as `files[0]`, `files[1]`…
fn webhook_body(payload: &serde_json::Value, files: &[File]) -> (Vec<u8>, String) {
    let boundary = format!("----ie-recomp-{}", random_id());
    let mut body = Vec::new();
    let _ = write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"payload_json\"\r\nContent-Type: application/json\r\n\r\n{payload}\r\n");
    for (i, f) in files.iter().enumerate() {
        let _ = write!(body, "--{boundary}\r\nContent-Disposition: form-data; name=\"files[{i}]\"; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n", f.name, f.mime);
        body.extend_from_slice(&f.bytes);
        body.extend_from_slice(b"\r\n");
    }
    let _ = write!(body, "--{boundary}--\r\n");
    (body, boundary)
}

// ---------- sending ----------

/// The reports sent from this install in the last day allow one more (`RATE_LIMITS`).
fn check_rate(sent: &[u64], now: u64) -> Result<(), String> {
    for &(window, max) in RATE_LIMITS {
        if sent.iter().filter(|&&t| t + window > now).count() >= max {
            return Err(fail(if window > 600 { "report.tooManyToday" } else { "report.tooMany" }).into());
        }
    }
    Ok(())
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Sends the report: to the Discord webhook of the Bugs forum, or to the bot (`{url}/report`).
/// At most 3 reports in 10 minutes and 10 a day from one install.
pub fn send(r: &Report, data: &Path, url: Option<&str>) -> Result<(), String> {
    let url = url.map(|u| u.trim().trim_end_matches('/')).filter(|u| !u.is_empty()).ok_or_else(|| fail("report.notConfigured"))?;
    let now = now_secs();
    let mut conf = crate::settings::load(data);
    conf.reports_sent.retain(|&t| t + 86_400 > now && t <= now);
    check_rate(&conf.reports_sent, now)?;
    let result = if is_webhook(url) { send_webhook(r, data, url) } else { send_bot(r, data, url) };
    if result.is_ok() {
        let mut conf = crate::settings::load(data);
        conf.reports_sent.retain(|&t| t + 86_400 > now && t <= now);
        conf.reports_sent.push(now);
        let _ = crate::settings::save(data, &conf);
    }
    result
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(concat!("IE-Recomp-launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| fail("report.network").detail(e).into())
}

/// The answer's status as the player's error.
fn status_error(status: reqwest::StatusCode) -> Result<(), String> {
    if status.is_success() {
        Ok(())
    } else if status.as_u16() == 429 {
        Err(fail("report.tooMany").into())
    } else {
        Err(fail("report.refused").with("status", status.as_u16()).into())
    }
}

/// A new post in the Bugs forum, through its webhook (`?wait=true`: Discord answers with the
/// message, whose `channel_id` is the new post's).
fn send_webhook(r: &Report, data: &Path, url: &str) -> Result<(), String> {
    let (files, dropped) = fit_webhook(files(r, &logs_dir(data))?);
    let payload = webhook_payload(r, &install_id(data), dropped, REPORT_TAGS);
    let (body, boundary) = webhook_body(&payload, &files);
    let sep = if url.contains('?') { '&' } else { '?' };
    let answer = client()?
        .post(format!("{url}{sep}wait=true"))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .body(body)
        .send()
        .map_err(|e| fail("report.network").detail(e))?;
    status_error(answer.status())
}

/// The project's bot (`{url}/report`).
fn send_bot(r: &Report, data: &Path, url: &str) -> Result<(), String> {
    let files = files(r, &logs_dir(data))?;
    let (body, boundary) = multipart(&fields(r), &files);
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("IE-Recomp-launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| fail("report.network").detail(e))?;
    let answer = client
        .post(format!("{url}/report"))
        .header("Content-Type", format!("multipart/form-data; boundary={boundary}"))
        .header("X-Install-Id", install_id(data))
        .body(body)
        .send()
        .map_err(|e| fail("report.network").detail(e))?;
    status_error(answer.status())
}

/// Saves the report as a .zip: `report.json` (the fields and the files' names) and its files.
pub fn save_zip(r: &Report, data: &Path, to: &Path) -> Result<(), String> {
    let files = files(r, &logs_dir(data))?;
    let mut json = serde_json::Map::new();
    for (k, v) in fields(r) {
        json.insert(k.into(), v.into());
    }
    json.insert("files".into(), files.iter().map(|f| f.name.clone()).collect::<Vec<_>>().into());
    json.insert("created".into(), format!("{} UTC", stamp(SystemTime::now()).replacen('_', " ", 1)).into());
    let failed = |e: &dyn std::fmt::Display| -> String { fail("report.zipFailed").with("path", to.display()).detail(e).into() };
    let out = std::fs::File::create(to).map_err(|e| failed(&e))?;
    let mut zip = zip::ZipWriter::new(out);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("report.json", opts).map_err(|e| failed(&e))?;
    zip.write_all(serde_json::to_string_pretty(&json).unwrap().as_bytes()).map_err(|e| failed(&e))?;
    for f in &files {
        zip.start_file(f.name.as_str(), opts).map_err(|e| failed(&e))?;
        zip.write_all(&f.bytes).map_err(|e| failed(&e))?;
    }
    zip.finish().map(|_| ()).map_err(|e| failed(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ie-report-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn report() -> Report {
        Report {
            title: "Crash at the match".into(),
            description: "It closes.".into(),
            game: "IE2 Fire".into(),
            game_version: "kit 0.1.60".into(),
            launcher_version: "0.1.31".into(),
            platform: "Linux x86_64".into(),
            discord_user: Some(" mark ".into()),
            shots: vec![],
            log: None,
        }
    }

    #[test]
    fn dates() {
        assert_eq!(stamp(UNIX_EPOCH), "1970-01-01_00-00-00");
        assert_eq!(stamp(UNIX_EPOCH + Duration::from_secs(1_765_375_402)), "2025-12-10_14-03-22");
        assert_eq!(stamp(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29_00-00-00");
    }

    #[test]
    fn names() {
        assert_eq!(parse_name("ie2firestorm-2026-12-10_14-03-22.log"), Some(("ie2firestorm", "2026-12-10_14-03-22")));
        assert_eq!(parse_name("ie2firestorm-en-2026-12-10_14-03-22.log"), Some(("ie2firestorm-en", "2026-12-10_14-03-22")));
        assert_eq!(parse_name("preparation.log"), None);
        assert_eq!(parse_name("-2026-12-10_14-03-22.log"), None);
        assert_eq!(parse_name("x-2026-12-10 14-03-22.log"), None);
    }

    #[test]
    fn logs_kept_and_read() {
        let d = temp("logs");
        std::fs::create_dir_all(&d).unwrap();
        for i in 0..12 {
            std::fs::write(d.join(format!("ie2firestorm-2025-12-{:02}_10-00-00.log", i + 1)), "x").unwrap();
        }
        std::fs::write(d.join("ie1-2026-01-01_10-00-00.log"), "ie1").unwrap();
        std::fs::write(d.join("notes.txt"), "no").unwrap();
        let (_, path) = create(&d, "ie2firestorm", "header\n").unwrap();
        let all = list(&d);
        assert_eq!(all.iter().filter(|l| l.game == "ie2firestorm").count(), KEPT_LOGS);
        assert!(all.iter().any(|l| l.game == "ie1"), "another game's logs stay");
        assert_eq!(all[0].name, path.file_name().unwrap().to_string_lossy(), "the newest first");
        assert!(!d.join("ie2firestorm-2025-12-03_10-00-00.log").exists());
        assert!(d.join("ie2firestorm-2025-12-04_10-00-00.log").exists());
        assert_eq!(read(&d, &all[0].name, 100).unwrap().text, "header\n");
        assert!(read(&d, "../launcher.json", 100).is_err());
        assert!(read(&d, "notes.txt", 100).is_err());
        std::fs::write(d.join("ie1-2026-01-01_10-00-00.log"), "first line\nsecond line\nthird\n").unwrap();
        let t = read(&d, "ie1-2026-01-01_10-00-00.log", 14).unwrap();
        assert!(t.truncated);
        assert_eq!(t.text, "third\n");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn base64_decoding() {
        assert_eq!(base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(base64("aGVsbG8").unwrap(), b"hello");
        assert_eq!(base64("aGk=").unwrap(), b"hi");
        assert_eq!(base64("").unwrap(), b"");
        assert!(base64("a").is_none());
        assert!(base64("a*bc").is_none());
        for b in [&b""[..], b"h", b"hi", b"hello", b"\x89PNG\r\n\x1a\nx"] {
            assert_eq!(base64(&to_base64(b)).unwrap(), b);
        }
        assert_eq!(to_base64(b"hello"), "aGVsbG8=");
    }

    #[test]
    fn checked_files() {
        let d = temp("files");
        let logs = logs_dir(&d);
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(logs.join("ie2firestorm-2026-12-10_14-03-22.log"), "log\n").unwrap();
        let mut r = report();
        // "\x89PNG\r\n\x1a\n" + "x"
        r.shots = vec![Shot { name: "my shot (1).png".into(), data: "iVBORw0KGgp4".into() }];
        r.log = Some("ie2firestorm-2026-12-10_14-03-22.log".into());
        let f = files(&r, &logs).unwrap();
        assert_eq!(f.len(), 2);
        assert_eq!((f[0].name.as_str(), f[0].mime), ("1-my_shot__1_.png", "image/png"));
        assert_eq!((f[1].name.as_str(), f[1].bytes.as_slice()), ("ie2firestorm-2026-12-10_14-03-22.log", b"log\n".as_slice()));
        r.shots[0].data = "aGVsbG8=".into();
        assert!(files(&r, &logs).unwrap_err().contains("report.badShot"));
        r.shots = vec![Shot { name: "a.png".into(), data: "iVBORw0KGgp4".into() }; 4];
        assert!(files(&r, &logs).unwrap_err().contains("report.tooManyShots"));
        r.shots.clear();
        r.title = "  ".into();
        assert!(files(&r, &logs).unwrap_err().contains("report.noTitle"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn form_body() {
        let (body, boundary) = multipart(&fields(&report()), &[File { name: "a.png".into(), mime: "image/png", bytes: vec![1, 2] }]);
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"discord_user\"\r\n\r\nmark\r\n"));
        assert!(text.contains("name=\"files[]\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\n\u{1}\u{2}\r\n"));
        assert!(text.ends_with(&format!("--{boundary}--\r\n")));
        assert!(send(&report(), &temp("unset"), None).unwrap_err().contains("report.notConfigured"));
    }

    #[test]
    fn webhook() {
        assert!(is_webhook("https://discord.com/api/webhooks/1/abc") && is_webhook("https://discordapp.com/api/webhooks/1/abc"));
        assert!(!is_webhook("https://bot.example.org") && !is_webhook("http://discord.com/api/webhooks/1/abc"));
        let mut r = report();
        r.title = "Freeze @everyone <@123> @here".into();
        r.description = "x".repeat(5000);
        let p = webhook_payload(&r, "0123456789abcdef0123456789abcdef", 1, Some(" 111, abc, 222 ,"));
        let thread = p["thread_name"].as_str().unwrap();
        assert!(thread.starts_with("[IE2 Fire] Freeze @\u{200B}everyone <\u{200B}@123> @\u{200B}here"), "{thread}");
        assert!(thread.chars().count() <= 100);
        assert_eq!(p["allowed_mentions"]["parse"], serde_json::json!([]));
        assert_eq!(p["applied_tags"], serde_json::json!(["111", "222"]));
        let e = &p["embeds"][0];
        let desc = e["description"].as_str().unwrap();
        assert!(desc.chars().count() <= 4096 && desc.contains("1 screenshot(s) left out"));
        let field = |n: &str| e["fields"].as_array().unwrap().iter().find(|f| f["name"] == n).unwrap()["value"].as_str().unwrap().to_string();
        assert_eq!(field("Discord"), "mark (not verified)");
        assert_eq!(field("Install"), install_tag("0123456789abcdef0123456789abcdef"));
        assert_eq!(field("Install").len(), 8);
        assert!(webhook_payload(&report(), "id", 0, Some("")).get("applied_tags").is_none());
        let long = Report { title: "t".repeat(300), ..report() };
        assert_eq!(webhook_payload(&long, "id", 0, None)["thread_name"].as_str().unwrap().chars().count(), 100);
        // The files: `files[0]`, `files[1]`…, after payload_json.
        let (body, _) = webhook_body(&p, &[File { name: "a.png".into(), mime: "image/png", bytes: vec![1] }, File { name: "b.log".into(), mime: "text/plain", bytes: vec![2] }]);
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"payload_json\"") && text.contains("name=\"files[0]\"; filename=\"a.png\"") && text.contains("name=\"files[1]\"; filename=\"b.log\""));
    }

    #[test]
    fn webhook_size() {
        let shot = |n: usize| File { name: format!("{n}.png"), mime: "image/png", bytes: vec![0; n * 1024 * 1024] };
        let log = File { name: "x.log".into(), mime: "text/plain", bytes: b"line\n".repeat(1024 * 1024) };
        let (files, dropped) = fit_webhook(vec![shot(4), shot(3), shot(2), log]);
        assert_eq!(dropped, 1);
        assert_eq!(files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["3.png", "2.png", "x.log"]);
        assert!(files[2].bytes.len() <= WEBHOOK_LOG_BYTES);
        assert!(files.iter().map(|f| f.bytes.len()).sum::<usize>() <= WEBHOOK_FILES_BYTES);
    }

    #[test]
    fn rate_limit() {
        let now = 1_000_000;
        assert!(check_rate(&[now - 10, now - 20], now).is_ok());
        assert!(check_rate(&[now - 10, now - 20, now - 30], now).unwrap_err().contains("report.tooMany"));
        assert!(check_rate(&[now - 700, now - 800, now - 900], now).is_ok());
        let day: Vec<u64> = (1..=10).map(|i| now - i * 1000).collect();
        assert!(check_rate(&day, now).unwrap_err().contains("report.tooManyToday"));
        assert!(check_rate(&day.iter().map(|t| t - 86_400).collect::<Vec<_>>(), now).is_ok());
    }

    #[test]
    fn zip_report() {
        let d = temp("zip");
        std::fs::create_dir_all(&d).unwrap();
        let to = d.join("report.zip");
        save_zip(&report(), &d, &to).unwrap();
        let mut z = zip::ZipArchive::new(std::fs::File::open(&to).unwrap()).unwrap();
        let mut json = String::new();
        std::io::Read::read_to_string(&mut z.by_name("report.json").unwrap(), &mut json).unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["title"], "Crash at the match");
        assert_eq!(v["discord_user"], "mark");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn install_id_is_kept() {
        let d = temp("id");
        let id = install_id(&d);
        assert_eq!(id.len(), 32);
        assert_eq!(install_id(&d), id);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
