//! The Linux AppImage updates itself in place (roadmap 2.7.b), under the same name and in the same folder: the shortcut in
//! Steam, or on the desktop, stays good. Only the player's own file: not inside a game catalog (catalog.rs), not when a file
//! named `portable` sits beside it, nor in a folder that cannot be written to. The tar.xz is still replaced by hand.
//!
//! 1. The new file is downloaded and checked (`updates::fetch_checked`), put beside the old one, and asked for its
//!    `--version`: a file that cannot run on this system changes nothing.
//! 2. It takes the old one's name. The old one stays beside it, as `<name>.before-update`.
//! 3. The old one, without a window ([`watch`]), waits for the launcher to close, starts the new one and watches it. The new
//!    one erases the old one once its page has lived ten seconds ([`settled`]). When it stops before that, or is still not
//!    there after two minutes, the old one takes its name back and opens, says so, and that version is not offered again.
//!
//! The note `launcher.trial` stays until then: a new launcher started without the old one watching (the power went off, the
//! session closed) hands over to it first ([`watched`]), and one clicked meanwhile leaves the place to the one watched.
//!
//! Nothing of the player's is touched: only these files, and a few notes in the local folder.

use crate::error::fail;
use crate::paths::{startup_log, Paths};
use crate::updates::{parse_version, sha256_file, with_suffix, Kind, Release};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// This launcher is putting another one in its place.
static UPDATING: AtomicBool = AtomicBool::new(false);
/// Given to the new launcher by the old one that watches it.
const ON_TRIAL: &str = "IE_RECOMP_ON_TRIAL";
/// The command line of the old launcher that watches the new one (`--watch-update <file> <process that closes> <version>`).
pub const WATCH: &str = "--watch-update";
/// A slow PC, or a Steam Deck reading its card, has its page long before.
const PATIENCE: Duration = Duration::from_secs(120);

/// The AppImage this launcher runs from, when it may replace it.
pub fn here() -> Option<PathBuf> {
    if crate::catalog::managed() {
        return None;
    }
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    replaceable(&var("APPIMAGE")?, &var("APPDIR")?, &std::env::current_exe().ok()?)
}

/// `appdir` must hold the program: started from another AppImage (a terminal's, say), the variables are that one's.
fn replaceable(file: &Path, appdir: &Path, exe: &Path) -> Option<PathBuf> {
    let whole = |p: &Path| std::fs::canonicalize(p).ok();
    if !whole(exe)?.starts_with(whole(appdir)?) {
        return None;
    }
    let file = whole(file).filter(|f| f.is_file())?;
    let dir = file.parent()?;
    let free = std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(dir.as_os_str())).ok()?;
    let writable = unsafe { libc::access(free.as_ptr(), libc::W_OK) } == 0;
    // `recompdata`: put there by a game catalog, which replaces it itself, even when it is opened without the catalog.
    (writable && !crate::updates::marked_portable(dir) && !dir.join("recompdata").exists()).then_some(file)
}

fn before(file: &Path) -> PathBuf {
    with_suffix(file, ".before-update")
}

/// The version on trial, and how many times it closed before its page was there.
fn trial_note(paths: &Paths) -> PathBuf {
    paths.local.join("launcher.trial")
}

fn trial(paths: &Paths) -> Option<(String, u32)> {
    let text = std::fs::read_to_string(trial_note(paths)).ok()?;
    let (version, closed) = text.trim().split_once(' ')?;
    Some((version.to_string(), closed.parse().ok()?))
}

fn set_trial(paths: &Paths, version: &str, closed: u32) {
    let _ = std::fs::write(trial_note(paths), format!("{version} {closed}"));
}

fn skipped_note(paths: &Paths) -> PathBuf {
    paths.local.join("launcher.skipped")
}

/// The version that did not start, until the player is told.
fn back_note(paths: &Paths) -> PathBuf {
    paths.local.join("launcher.went-back")
}

/// Written as soon as the new launcher's page is there: closed by the player after that, it did start.
fn page_note(paths: &Paths) -> PathBuf {
    paths.local.join("launcher.page")
}

/// The newest launcher that has an AppImage (it joins its release a little after the Windows files), past the one that did
/// not start here.
pub fn latest(paths: &Paths, list: &[Release]) -> Option<Release> {
    let skipped = std::fs::read_to_string(skipped_note(paths)).ok().and_then(|v| parse_version(v.trim()));
    let with: Vec<Release> = list.iter().filter(|r| r.appimage_asset().is_some()).cloned().collect();
    crate::updates::latest_kit(&with, Kind::Launcher, skipped.as_ref())
}

/// `cmd`, with the player's environment and apart from this launcher: ended with all it started ([`end`]).
fn apart(program: &Path) -> Command {
    let mut cmd = Command::new(program);
    crate::host_env::apply(&mut cmd);
    cmd.stdin(Stdio::null()).process_group(0);
    // An AppImage stays mounted as long as a program holds the pipe it gave: not handed down, or the old file would be kept
    // open as long as the new launcher runs.
    unsafe {
        cmd.pre_exec(|| {
            libc::syscall(libc::SYS_close_range, 3, libc::c_uint::MAX, libc::CLOSE_RANGE_CLOEXEC);
            Ok(())
        });
    }
    cmd
}

/// Asked first: an AppImage takes its folder in /tmp away as it ends.
fn end(child: &mut Child) {
    let group = child.id() as libc::pid_t;
    unsafe { libc::killpg(group, libc::SIGTERM) };
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until && matches!(child.try_wait(), Ok(None)) {
        std::thread::sleep(Duration::from_millis(50));
    }
    unsafe { libc::killpg(group, libc::SIGKILL) };
    let _ = child.wait();
}

/// The new file runs on this system and is the version announced.
fn runs(file: &Path, version: &str) -> Result<(), String> {
    let refused = |why: String| -> String { fail("updates.cannotRun").with("version", version).detail(why).into() };
    // To a file, not a pipe: nothing to read while it runs.
    let said = with_suffix(file, ".said");
    let out = std::fs::File::create(&said).map_err(|e| refused(e.to_string()))?;
    let child = apart(file).arg("--version").stdout(out).stderr(Stdio::null()).spawn();
    let until = Instant::now() + Duration::from_secs(60);
    let result = child.map_err(|e| refused(e.to_string())).and_then(|mut child| loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let text = std::fs::read_to_string(&said).unwrap_or_default();
                let good = status.success() && text.split_whitespace().any(|w| w == version);
                return if good { Ok(()) } else { Err(refused(format!("{status}: {}", text.trim()))) };
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                end(&mut child);
                return Err(refused("no answer".into()));
            }
        }
    });
    let _ = std::fs::remove_file(&said);
    result
}

/// `new` takes the place of `file`; the old one stays beside it.
fn put_in_place(file: &Path, new: &Path, version: &str) -> Result<(), String> {
    let staged = with_suffix(file, ".new");
    let result = (|| {
        let _ = std::fs::remove_file(&staged);
        let place = |e: std::io::Error| -> String { fail("updates.placeFailed").detail(e).into() };
        if std::fs::rename(new, &staged).is_err() {
            std::fs::copy(new, &staged).map_err(place)?;
            // Copied on another disk: read back, as it was checked before.
            if sha256_file(&staged)? != sha256_file(new)? {
                return Err(fail("updates.placeFailed").into());
            }
        }
        let mode = std::fs::metadata(file).map_err(place)?.permissions().mode();
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(mode | 0o700)).map_err(place)?;
        std::fs::File::open(&staged).and_then(|f| f.sync_all()).map_err(place)?;
        runs(&staged, version)?;
        let old = before(file);
        let _ = std::fs::remove_file(&old);
        // A second name for the old one, or a copy on a disk without them (a Steam Deck's card, sometimes): there is a
        // launcher under the usual name at every moment, and it is replaced at once.
        let kept = std::fs::hard_link(file, &old).or_else(|_| {
            std::fs::copy(file, &old)?;
            std::fs::File::open(&old)?.sync_all()
        });
        let replaced = kept.and_then(|()| std::fs::rename(&staged, file));
        replaced.map_err(|e| {
            if file.is_file() {
                let _ = std::fs::remove_file(&old);
            }
            fail("updates.replaceFailed").detail(e).into()
        })
    })();
    let _ = std::fs::remove_file(&staged);
    let _ = std::fs::remove_file(new);
    result
}

/// The downloaded `new` is put in place and the old launcher told to watch it: this one must then close.
pub fn update(paths: &Paths, file: &Path, new: &Path, version: &str) -> Result<(), String> {
    UPDATING.store(true, Ordering::SeqCst);
    put_in_place(file, new, version)?;
    set_trial(paths, version, 0);
    hand_over(file, version).map_err(|e| {
        let _ = std::fs::rename(before(file), file);
        let _ = std::fs::remove_file(trial_note(paths));
        fail("updates.replaceFailed").detail(e).into()
    })
}

fn hand_over(file: &Path, version: &str) -> std::io::Result<()> {
    apart(&before(file)).arg(WATCH).arg(file).arg(std::process::id().to_string()).arg(version).spawn().map(|_| ())
}

/// At the very start of the window's launcher. False: it must close, the one before is watching and opens what is to be.
pub fn watched(paths: &Paths) -> bool {
    let told = std::env::var(ON_TRIAL).is_ok();
    // Not for the games started from here.
    std::env::remove_var(ON_TRIAL);
    let Some(file) = here().filter(|f| !told && before(f).is_file()) else { return true };
    let Some((version, _)) = trial(paths).filter(|(v, _)| v == env!("CARGO_PKG_VERSION")) else { return true };
    if crate::one_at_a_time::watcher(paths).is_none() {
        return false;
    }
    // The old one writes it again when it watches: one that no longer opens does not keep this one from opening twice.
    let _ = std::fs::remove_file(trial_note(paths));
    hand_over(&file, &version).is_err()
}

/// How the new launcher's start went.
#[derive(Debug, PartialEq)]
enum Start {
    Good,
    Bad(String),
    /// Closed, by the player or the system, before it could be told: watched again the next time.
    Unknown,
}

/// Until the new launcher has erased the old one, or has failed.
fn followed(old: &Path, page: &Path, child: &mut Child, patience: Duration) -> Start {
    let until = Instant::now() + patience;
    loop {
        if !old.exists() {
            return Start::Good;
        }
        match child.try_wait() {
            // The session closes, or Steam stops the program.
            Ok(Some(status)) if matches!(status.signal(), Some(libc::SIGTERM | libc::SIGHUP | libc::SIGINT | libc::SIGKILL)) => return Start::Unknown,
            Ok(Some(status)) if !status.success() => return Start::Bad(format!("it stopped ({status})")),
            Ok(Some(_)) => return if page.exists() { Start::Good } else { Start::Unknown },
            // Very slow, but there: it erases the old one itself.
            _ if Instant::now() >= until && page.exists() => return Start::Good,
            _ if Instant::now() >= until => {
                end(child);
                return Start::Bad(format!("no page after {} s", patience.as_secs()));
            }
            _ => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

/// The old launcher, without a window: starts the new one, and comes back if it does not work.
pub fn watch(paths: &Paths, args: &[std::ffi::OsString]) -> i32 {
    let [file, closing, version] = args else { return 2 };
    let (file, version) = (Path::new(file), version.to_string_lossy());
    let old = before(file);
    let Some(_alone) = crate::one_at_a_time::watcher(paths).filter(|_| old.is_file()) else { return 2 };
    let closed = trial(paths).map_or(0, |t| t.1);
    set_trial(paths, &version, closed);
    let closing = PathBuf::from("/proc").join(closing);
    let until = Instant::now() + Duration::from_secs(30);
    while closing.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_file(page_note(paths));
    let start = match apart(file).env(ON_TRIAL, "1").spawn() {
        Ok(mut child) => followed(&old, &page_note(paths), &mut child, PATIENCE),
        Err(e) => Start::Bad(e.to_string()),
    };
    let _ = std::fs::remove_file(page_note(paths));
    let why = match start {
        Start::Good => {
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::remove_file(trial_note(paths));
            startup_log(paths, &format!("[updates] launcher {version} started"));
            return 0;
        }
        // Once may be the player, or the PC shutting down; three times, it is the launcher.
        Start::Unknown if closed < 2 => {
            set_trial(paths, &version, closed + 1);
            startup_log(paths, &format!("[updates] launcher {version} closed before its page: watched again the next time"));
            return 0;
        }
        Start::Unknown => "it closes before its page".to_string(),
        Start::Bad(why) => why,
    };
    let _ = std::fs::remove_file(trial_note(paths));
    startup_log(paths, &format!("[updates] launcher {version} did not start, {why}: the one before is back"));
    for note in [skipped_note(paths), back_note(paths)] {
        let _ = std::fs::write(note, version.as_bytes());
    }
    let back = if std::fs::rename(&old, file).is_ok() { file } else { &old };
    i32::from(apart(back).spawn().is_err())
}

/// The page is there. Gives the version that did not start, once.
pub fn page_up(paths: &Paths) -> Option<String> {
    if here().is_some_and(|f| before(&f).exists()) {
        let _ = std::fs::write(page_note(paths), b"");
    }
    let version = std::fs::read_to_string(back_note(paths)).ok()?;
    let _ = std::fs::remove_file(back_note(paths));
    parse_version(version.trim()).map(|v| v.to_string())
}

/// The page has lived long enough: the launcher before this one is no longer needed.
pub fn settled() {
    // Not the one that is being replaced: what it finds beside it is itself.
    if UPDATING.load(Ordering::SeqCst) {
        return;
    }
    if let Some(file) = here() {
        let _ = std::fs::remove_file(before(&file));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ie-appimage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn script(path: &Path, text: &str) {
        std::fs::write(path, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn only_the_players_own_appimage() {
        let d = folder("here");
        let (file, dir) = (d.join("IE.AppImage"), d.join("mount"));
        std::fs::create_dir_all(dir.join("usr/bin")).unwrap();
        let exe = dir.join("usr/bin/ie");
        for f in [&file, &exe, &d.join("elsewhere")] {
            std::fs::write(f, "").unwrap();
        }
        assert_eq!(replaceable(&file, &dir, &exe), Some(std::fs::canonicalize(&file).unwrap()));
        assert_eq!(replaceable(&file, &dir, &d.join("elsewhere")), None, "another program's AppImage");
        assert_eq!(replaceable(&d.join("gone"), &dir, &exe), None);
        std::fs::write(d.join("portable"), "").unwrap();
        assert_eq!(replaceable(&file, &dir, &exe), None);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_new_file_that_does_not_run_changes_nothing() {
        let d = folder("place");
        let (file, new) = (d.join("IE.AppImage"), d.join("download"));
        script(&file, "echo old");
        for bad in ["exit 1", "echo IE Recomp 0.9.1", "echo 0.9.0; exit 3"] {
            script(&new, bad);
            let e = put_in_place(&file, &new, "0.9.0").unwrap_err();
            assert_eq!(crate::error::code_of(&e).as_deref(), Some("updates.cannotRun"));
            assert!(std::fs::read_to_string(&file).unwrap().contains("echo old"));
            assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "nothing left behind");
        }
        script(&new, "echo IE Recomp 0.9.0");
        put_in_place(&file, &new, "0.9.0").unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("0.9.0"));
        assert!(std::fs::read_to_string(before(&file)).unwrap().contains("echo old"));
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_start_is_good_bad_or_too_long() {
        let d = folder("follow");
        let (old, page) = (d.join("old"), d.join("page"));
        let run = |text: &str, patience: u64| {
            std::fs::write(&old, "").unwrap();
            let _ = std::fs::remove_file(&page);
            let mut child = Command::new("/bin/sh").arg("-c").arg(text).current_dir(&d).process_group(0).spawn().unwrap();
            let start = followed(&old, &page, &mut child, Duration::from_secs(patience));
            end(&mut child);
            start
        };
        assert_eq!(run("rm old; sleep 30", 20), Start::Good);
        assert_eq!(run("touch page; exit 0", 20), Start::Good, "closed by the player at once");
        assert!(matches!(run("touch page; exit 1", 20), Start::Bad(_)), "a crash");
        assert!(matches!(run("touch page; kill -ABRT $$", 20), Start::Bad(_)), "a crash");
        assert_eq!(run("exit 0", 20), Start::Unknown, "closed without a page");
        assert_eq!(run("touch page; kill -TERM $$", 20), Start::Unknown, "the session closes");
        assert!(matches!(run("sleep 30", 1), Start::Bad(_)), "stuck");
        assert_eq!(run("touch page; sleep 30", 1), Start::Good, "slow");
        std::fs::remove_dir_all(d).unwrap();
    }
}
