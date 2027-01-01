//! What another program does for a moment to our files (an antivirus reading what was just written, an indexer) makes
//! the system refuse a rename or a removal that it accepts a few seconds later: it is asked again. And what must outlive a
//! power cut is written for good before anything says it is there.

use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Refused because someone holds the file: access denied, sharing and lock violations, folder not empty (what was
/// removed in it is still open), file mapped, removal pending.
fn held(e: &io::Error) -> bool {
    cfg!(windows) && e.raw_os_error().is_some_and(|n| [5, 32, 33, 145, 303, 1224].contains(&n))
}

/// Does it, and again for ten seconds as long as another program holds the file.
pub(crate) fn patiently<T>(mut it: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for wait in [100, 200, 400, 800, 1600, 3200, 3700] {
        match it() {
            Err(e) if held(&e) => std::thread::sleep(Duration::from_millis(wait)),
            done => return done,
        }
    }
    it()
}

/// The folder and all it holds go; one that is not there is fine.
pub(crate) fn clear(dir: &Path) -> io::Result<()> {
    patiently(|| match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        done => done,
    })
}

pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    patiently(|| std::fs::rename(from, to))
}

/// What is in the file is on the disk, not only on its way there.
pub(crate) fn settle(path: &Path) -> io::Result<()> {
    // A read-only copy of a read-only file of the kit cannot be asked: it is left to the system.
    if path.metadata()?.permissions().readonly() {
        return Ok(());
    }
    patiently(|| std::fs::OpenOptions::new().write(true).open(path)?.sync_all())
}

pub(crate) fn write(path: &Path, text: &[u8]) -> io::Result<()> {
    let mut f = patiently(|| std::fs::File::create(path))?;
    f.write_all(text)?;
    f.sync_all()
}

/// Waits, unless the player cancels: false then.
pub(crate) fn wait(time: Duration, cancel: &AtomicBool) -> bool {
    let end = std::time::Instant::now() + time;
    while std::time::Instant::now() < end {
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    !cancel.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays the antivirus beside a real preparation (Windows, Wine): one file in IE_HOLD_ONE_IN that appears in IE_HOLD_DIR
    /// is held for one second and a half, nobody else allowed in, for IE_HOLD_SECONDS.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn antivirus() {
        use std::os::windows::fs::OpenOptionsExt;
        let var = |n| std::env::var(n).expect(n);
        let end = std::time::Instant::now() + Duration::from_secs(var("IE_HOLD_SECONDS").parse().unwrap());
        let (mut seen, mut holding) = (std::collections::HashSet::new(), Vec::new());
        let one_in: u32 = var("IE_HOLD_ONE_IN").parse().unwrap();
        let mut count = 0u32;
        while std::time::Instant::now() < end {
            let mut dirs = vec![std::path::PathBuf::from(var("IE_HOLD_DIR"))];
            while let Some(d) = dirs.pop() {
                for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        dirs.push(p);
                    } else if !seen.contains(&p) {
                        if let Ok(f) = std::fs::OpenOptions::new().read(true).share_mode(0).open(&p) {
                            seen.insert(p);
                            count += 1;
                            if count % one_in == 0 {
                                holding.push((std::time::Instant::now(), f));
                            }
                        }
                    }
                }
            }
            holding.retain(|(t, _)| t.elapsed() < Duration::from_millis(1500));
            std::thread::sleep(Duration::from_millis(20));
        }
        eprintln!("held {} files of {count}", count / one_in);
    }

    #[test]
    fn a_file_held_for_a_moment_is_waited_for() {
        let dir = std::env::temp_dir().join(format!("ie-patience-{}", std::process::id()));
        clear(&dir).unwrap();
        clear(&dir).unwrap();
        std::fs::create_dir_all(dir.join("a")).unwrap();
        write(&dir.join("a/file"), b"x").unwrap();
        settle(&dir.join("a/file")).unwrap();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let hold = || std::fs::OpenOptions::new().read(true).share_mode(0).open(dir.join("a/file")).unwrap();
            let f = hold();
            assert!(std::fs::remove_dir_all(dir.join("a")).is_err());
            std::thread::scope(|scope| {
                scope.spawn(move || {
                    std::thread::sleep(Duration::from_secs(2));
                    drop(f);
                });
                rename(&dir.join("a/file"), &dir.join("a/file2")).unwrap();
            });
            std::fs::rename(dir.join("a/file2"), dir.join("a/file")).unwrap();
            let f = hold();
            std::thread::scope(|scope| {
                scope.spawn(move || {
                    std::thread::sleep(Duration::from_secs(2));
                    drop(f);
                });
                clear(&dir.join("a")).unwrap();
            });
        }
        clear(&dir).unwrap();
        assert!(!dir.exists());
        // Another failure is not waited for.
        let t = std::time::Instant::now();
        assert!(rename(&dir.join("no"), &dir.join("where")).is_err());
        assert!(!wait(Duration::from_secs(60), &AtomicBool::new(true)));
        assert!(t.elapsed() < Duration::from_secs(5));
    }
}
