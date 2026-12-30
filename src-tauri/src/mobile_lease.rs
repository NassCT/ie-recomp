//! Observe Android GameSession's process-independent FileChannel record lock.
//! A POSIX `F_GETLK` query never acquires the lease, creates the file, writes
//! it, wakes another process or touches a player's saves. Java's file locks
//! use fcntl, not flock; querying those independent lock families would be wrong.

use std::fs::{self, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub(crate) fn game_running(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if !m.file_type().is_file() || m.file_type().is_symlink() => {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid game lease file"));
        }
        Ok(_) => {},
        // GameActivity creates the lease before starting any engine code.
        // No lease file on a fresh install means no game has acquired it.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    }
    let file = OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOFOLLOW).open(path)?;
    if !file.metadata()?.is_file() { return Err(io::Error::new(io::ErrorKind::InvalidData, "Invalid game lease file")); }
    // libc supplies the kernel ABI layout on each Android/Unix architecture.
    let mut lock: libc::flock = unsafe { std::mem::zeroed() };
    lock.l_type = libc::F_WRLCK as _;
    lock.l_whence = libc::SEEK_SET as _;
    lock.l_start = 0;
    lock.l_len = 0; // whole file, identical to FileChannel.tryLock()
    let result = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &mut lock) };
    if result == -1 { return Err(io::Error::last_os_error()); }
    Ok(lock.l_type != libc::F_UNLCK as libc::c_short)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::process::{Command, Stdio};

    fn fixture_dir(label: &str) -> std::path::PathBuf {
        let serial = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("ie-recomp-lease-{label}-{}-{serial}", std::process::id()));
        fs::create_dir(&root).unwrap();
        root
    }

    #[test]
    fn lease_query_does_not_create_things_or_accept_directories() {
        let root = fixture_dir("query");
        let path = root.join("game.lock");
        assert!(!game_running(&path).unwrap());
        assert!(!path.exists());
        assert!(game_running(&root).is_err());
        fs::write(&path, b"lease fixture").unwrap();
        assert!(!game_running(&path).unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"lease fixture");
        let alias = root.join("alias.lock");
        std::os::unix::fs::symlink(&path, &alias).unwrap();
        assert!(game_running(&alias).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore]
    fn lease_child() {
        let Ok(path) = std::env::var("IE_TEST_LEASE_CHILD") else { return };
        let file = OpenOptions::new().read(true).write(true).open(path).unwrap();
        let mut lock: libc::flock = unsafe { std::mem::zeroed() };
        lock.l_type = libc::F_WRLCK as _;
        lock.l_whence = libc::SEEK_SET as _;
        assert_eq!(unsafe { libc::fcntl(file.as_raw_fd(), libc::F_SETLK, &lock) }, 0);
        println!("IE_LEASE_READY");
        std::io::stdout().flush().unwrap();
        // Hold the real kernel record lock until the parent closes the pipe.
        let _ = std::io::stdin().read(&mut [0u8]);
        drop(file);
    }

    #[test]
    fn observes_process_record_lock_and_release() {
        let root = fixture_dir("block");
        let path = root.join("game.lock");
        fs::write(&path, b"fixture").unwrap();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--nocapture", "--exact", "mobile_lease::tests::lease_child"])
            .env("IE_TEST_LEASE_CHILD", &path)
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        let mut ready = false;
        while stdout.read_line(&mut line).unwrap() > 0 {
            if line.contains("IE_LEASE_READY") { ready = true; break; }
            line.clear();
        }
        let locked = game_running(&path);
        drop(child.stdin.take());
        let status = child.wait().unwrap();
        assert!(ready && status.success());
        assert!(locked.unwrap());
        assert!(!game_running(&path).unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"fixture");
        let _ = fs::remove_dir_all(&root);
    }
}
