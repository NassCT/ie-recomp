//! Two launchers open on the same folders (the icon clicked twice, a catalog's `--prepare` beside the window): one window,
//! one preparation or update at a time.
//!
//! - [`first_window`]: the second window does not open, the first one comes to the front.
//! - [`work`]: held while the game is prepared or a kit put in place; another launcher is told to wait. Two at once emptied
//!   each other's work folder.
//!
//! The locks are the system's, on files of the local folder: a launcher that crashes, or is killed, lets go of them. A
//! folder that cannot hold a lock (read-only, some network drives) stops nobody.

use crate::error::fail;
use crate::paths::Paths;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Let go of when dropped, and when the program ends.
#[derive(Debug)]
pub struct Held(#[allow(dead_code)] Option<File>);

/// The lock of `path`; `None`: another program has it.
fn take(path: &Path) -> Option<Held> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(file) = File::options().create(true).truncate(false).write(true).open(path) else { return Some(Held(None)) };
    match file.try_lock() {
        Ok(()) => Some(Held(Some(file))),
        Err(TryLockError::WouldBlock) => None,
        Err(TryLockError::Error(_)) => Some(Held(None)),
    }
}

/// To hold during a preparation or an update.
pub fn work(paths: &Paths) -> Result<Held, String> {
    take(&paths.local.join("work.lock")).ok_or_else(|| fail("prepare.otherLauncher").into())
}

/// To hold while an old launcher watches the new one (appimage.rs); `None`: one does.
#[cfg(target_os = "linux")]
pub fn watcher(paths: &Paths) -> Option<Held> {
    take(&paths.local.join("watch.lock"))
}

fn window_lock(paths: &Paths) -> PathBuf {
    paths.local.join("window.lock")
}

/// Left by a second launcher for the first one, which then comes to the front.
fn call(paths: &Paths) -> PathBuf {
    paths.local.join("window.show")
}

/// Whether this launcher may open its window; `None`: another one is open, and was asked to come to the front. It is given
/// `patience` to answer: a launcher that is closing (an update restarts it) lets go of its lock meanwhile, and one that is
/// stuck does not answer, so that this one opens all the same.
pub fn first_window(paths: &Paths, patience: Duration) -> Option<Held> {
    let lock = window_lock(paths);
    if let Some(held) = take(&lock) {
        let _ = std::fs::remove_file(call(paths));
        return Some(held);
    }
    let asked = std::fs::write(call(paths), b"").is_ok();
    let until = Instant::now() + patience;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(held) = take(&lock) {
            let _ = std::fs::remove_file(call(paths));
            return Some(held);
        }
        if asked && !call(paths).exists() {
            return None;
        }
    }
    let _ = std::fs::remove_file(call(paths));
    Some(Held(None))
}

/// Whether another launcher asked this one to come to the front since the last time.
pub fn called(paths: &Paths) -> bool {
    std::fs::remove_file(call(paths)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> Paths {
        let d = std::env::temp_dir().join(format!("ie-one-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false }
    }

    #[test]
    fn one_preparation_at_a_time() {
        let paths = folder("work");
        let first = work(&paths).unwrap();
        assert_eq!(crate::error::code_of(&work(&paths).unwrap_err()).as_deref(), Some("prepare.otherLauncher"));
        drop(first);
        // A program another test is starting may hold the file for an instant.
        let free = (0..100).any(|_| work(&paths).is_ok() || { std::thread::sleep(Duration::from_millis(50)); false });
        assert!(free);
        // A folder that cannot be made holds nobody back.
        std::fs::write(paths.local.with_file_name("file"), b"").unwrap();
        let odd = Paths { local: paths.local.with_file_name("file"), ..folder("odd") };
        let _first = work(&odd).unwrap();
        work(&odd).unwrap();
    }

    #[test]
    fn a_second_window_shows_the_first() {
        let paths = folder("window");
        let first = first_window(&paths, Duration::ZERO).unwrap();
        assert!(!called(&paths));
        std::thread::scope(|s| {
            let second = s.spawn(|| first_window(&paths, Duration::from_secs(20)));
            while !called(&paths) {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(second.join().unwrap().is_none(), "the second one leaves");
        });
        // The first does not answer: the second opens, and leaves no call behind.
        assert!(first_window(&paths, Duration::from_millis(300)).is_some());
        assert!(!called(&paths));
        // The first is closing.
        std::thread::scope(|s| {
            let second = s.spawn(|| first_window(&paths, Duration::from_secs(20)));
            std::thread::sleep(Duration::from_millis(300));
            drop(first);
            let held = second.join().unwrap();
            assert!(held.as_ref().is_some_and(|h| h.0.is_some()), "the second one takes its place");
            assert!(!called(&paths));
        });
    }
}
