//! A bounded, metadata-only view of the Android app's own known folders.
//! Logical lengths, not disk allocation: no contents, arbitrary paths or deletion.
use std::{
    ffi::{CStr, CString},
    io,
    os::{fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd, RawFd}, unix::ffi::OsStrExt},
    path::Path,
    time::{Duration, Instant},
};

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageCategory {
    id: &'static str,
    bytes: u64,
    partial: bool,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageSnapshot {
    free_bytes: Option<u64>,
    categories: Vec<StorageCategory>,
}

// None of these paths overlap. In particular, data already contains saves,
// artwork and backups: counting each again would overstate the total.
const FOLDERS: &[(&str, &[&str], &[&str])] = &[
    ("modules", &["files"], &["modules"]),
    ("rollback", &["files"], &["rollback"]),
    ("kit", &["files"], &["kit", "kit.part"]),
    ("prepare", &["files"], &["prepare"]),
    ("data", &["files"], &["data"]),
    ("launcher", &["files"], &["mobile-ui"]),
    ("cartridges", &["no_backup"], &["ie-recomp-cartridges"]),
    ("cache", &[], &["cache"]),
];
const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 32;
// The deadline is checked between metadata calls (a single OS call may take longer).
const MAX_TIME: Duration = Duration::from_millis(150);

fn directory_at(parent: RawFd, name: &CStr) -> io::Result<OwnedFd> {
    // All untrusted path components are single names, opened relative to an
    // already-open directory. Never follow a symlink, including after a rename.
    let fd = unsafe { libc::openat(parent, name.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
    if fd < 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { OwnedFd::from_raw_fd(fd) }) }
}

fn lookup(parent: RawFd, name: &CStr) -> io::Result<libc::stat> {
    let mut m = std::mem::MaybeUninit::uninit();
    let rc = unsafe { libc::fstatat(parent, name.as_ptr(), m.as_mut_ptr(), libc::AT_SYMLINK_NOFOLLOW) };
    if rc != 0 { Err(io::Error::last_os_error()) } else { Ok(unsafe { m.assume_init() }) }
}

struct Directory(*mut libc::DIR);
impl Drop for Directory {
    fn drop(&mut self) { unsafe { libc::closedir(self.0); } }
}

#[cfg(target_os = "android")]
fn errno_ptr() -> *mut libc::c_int { unsafe { libc::__errno() } }
#[cfg(all(test, target_os = "linux"))]
fn errno_ptr() -> *mut libc::c_int { unsafe { libc::__errno_location() } }

struct Scan {
    result: StorageCategory,
    remaining: usize,
    deadline: Instant,
}
impl Scan {
    fn new(id: &'static str, entries: usize, duration: Duration) -> Self {
        Self { result: StorageCategory { id, bytes: 0, partial: false }, remaining: entries, deadline: Instant::now() + duration }
    }
    fn budget(&mut self) -> bool {
        if self.remaining == 0 || Instant::now() >= self.deadline {
            self.result.partial = true;
            false
        } else { true }
    }
    fn node(&mut self, parent: RawFd, name: &CStr, depth: usize, can_be_absent: bool) {
        if !self.budget() { return; }
        self.remaining -= 1;
        if depth > MAX_DEPTH { self.result.partial = true; return; }
        let m = match lookup(parent, name) {
            Ok(m) => m,
            // A known directory need not exist before the first preparation.
            Err(e) if can_be_absent && e.kind() == io::ErrorKind::NotFound => return,
            Err(_) => { self.result.partial = true; return; }
        };
        match m.st_mode & libc::S_IFMT {
            libc::S_IFREG if m.st_size >= 0 => {
                match self.result.bytes.checked_add(m.st_size as u64) {
                    Some(total) => self.result.bytes = total,
                    None => { self.result.bytes = u64::MAX; self.result.partial = true; }
                }
            }
            libc::S_IFDIR => match directory_at(parent, name) {
                Ok(fd) => self.walk(fd, depth + 1),
                Err(_) => self.result.partial = true,
            },
            // Links and special files are not ordinary stored content.
            _ => self.result.partial = true,
        }
    }
    fn walk(&mut self, fd: OwnedFd, depth: usize) {
        // fdopendir takes ownership on success; close explicitly on failure.
        let raw = fd.into_raw_fd();
        let dir = unsafe { libc::fdopendir(raw) };
        if dir.is_null() {
            unsafe { libc::close(raw); }
            self.result.partial = true;
            return;
        }
        let dir = Directory(dir);
        let parent = unsafe { libc::dirfd(dir.0) };
        if parent < 0 { self.result.partial = true; return; }
        while self.budget() {
            // Distinguish end-of-directory from an interrupted/failed scan.
            unsafe { *errno_ptr() = 0; }
            let entry = unsafe { libc::readdir(dir.0) };
            if entry.is_null() {
                if unsafe { *errno_ptr() } != 0 { self.result.partial = true; }
                break;
            }
            // This entry belongs to dir, which isn't advanced during recursion.
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
            if name.to_bytes() == b"." || name.to_bytes() == b".." { continue; }
            self.node(parent, name, depth, false);
        }
    }
    fn folder(&mut self, root: RawFd, parents: &[&str], names: &[&str]) {
        let mut current = None;
        for component in parents {
            if !self.budget() { return; }
            let name = CString::new(*component).expect("known folder name");
            let parent = current.as_ref().map(OwnedFd::as_raw_fd).unwrap_or(root);
            match directory_at(parent, &name) {
                Ok(fd) => current = Some(fd),
                Err(e) if e.kind() == io::ErrorKind::NotFound => return,
                Err(_) => { self.result.partial = true; return; }
            }
        }
        let parent = current.as_ref().map(OwnedFd::as_raw_fd).unwrap_or(root);
        for name in names {
            self.node(parent, &CString::new(*name).expect("known folder name"), 0, true);
        }
    }
}

fn available(root: RawFd) -> Option<u64> {
    let mut info = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    if unsafe { libc::fstatvfs(root, info.as_mut_ptr()) } != 0 { return None; }
    let info = unsafe { info.assume_init() };
    (info.f_bavail as u64).checked_mul(info.f_frsize as u64)
}

pub fn snapshot(root: &Path) -> io::Result<StorageSnapshot> {
    let root = CString::new(root.as_os_str().as_bytes())?;
    let root = directory_at(libc::AT_FDCWD, &root)?;
    let free_bytes = available(root.as_raw_fd());
    let categories = FOLDERS.iter().map(|(id, parents, names)| {
        let mut scan = Scan::new(id, MAX_ENTRIES, MAX_TIME);
        scan.folder(root.as_raw_fd(), parents, names);
        scan.result
    }).collect();
    Ok(StorageSnapshot { free_bytes, categories })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink, path::PathBuf};
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("ier-storage-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn file(&self, name: &str, bytes: u64) {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::File::create(path).unwrap().set_len(bytes).unwrap();
        }
    }
    impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    fn row<'a>(s: &'a StorageSnapshot, id: &str) -> &'a StorageCategory {
        s.categories.iter().find(|r| r.id == id).unwrap()
    }
    #[test]
    fn known_folders_and_logical_lengths_only() {
        let f = Fixture::new();
        for (name, bytes) in [("files/modules/a/lib.so", 21), ("files/rollback/archive/old-module/lib.so", 31), ("files/kit/bin/tool", 30), ("files/kit.part", 40), ("files/prepare/log", 3), ("files/data/game/saves/a", 12), ("files/data/game/art/a", 8), ("files/mobile-ui/settings", 7), ("no_backup/ie-recomp-cartridges/a", 100), ("cache/a", 4), ("no_backup/account/private", 999), ("files/unknown/private", 999)] { f.file(name, bytes); }
        let s = snapshot(&f.0).unwrap();
        assert!(s.free_bytes.is_some());
        assert_eq!(s.categories.iter().map(|r| (r.bytes, r.partial)).collect::<Vec<_>>(), vec![(21,false),(31,false),(70,false),(3,false),(20,false),(7,false),(100,false),(4,false)]);
    }
    #[test]
    fn absent_folders_are_empty() {
        let f = Fixture::new();
        assert!(snapshot(&f.0).unwrap().categories.iter().all(|r| r.bytes == 0 && !r.partial));
        fs::create_dir(f.0.join("files")).unwrap();
        assert!(snapshot(&f.0).unwrap().categories.iter().all(|r| r.bytes == 0 && !r.partial));
    }
    #[test]
    fn rejects_symlinks_at_all_levels_and_does_not_read_external_files() {
        let f = Fixture::new();
        let external = Fixture::new();
        external.file("outside", 99_999);
        f.file("files/data/inside", 10);
        symlink(&external.0, f.0.join("files/data/dirlink")).unwrap();
        symlink(external.0.join("outside"), f.0.join("files/data/filelink")).unwrap();
        symlink(&external.0, f.0.join("files/modules")).unwrap();
        symlink(&external.0, f.0.join("no_backup")).unwrap();
        let s = snapshot(&f.0).unwrap();
        assert_eq!((row(&s, "data").bytes, row(&s, "data").partial), (10,true));
        assert_eq!((row(&s, "modules").bytes, row(&s, "modules").partial), (0,true));
        assert_eq!((row(&s, "cartridges").bytes, row(&s, "cartridges").partial), (0,true));
        let other = Fixture::new();
        symlink(&external.0, other.0.join("rootlink")).unwrap();
        assert!(snapshot(&other.0.join("rootlink")).is_err());
        symlink(&external.0, other.0.join("files")).unwrap();
        assert!(row(&snapshot(&other.0).unwrap(), "data").partial);
    }
    #[test]
    fn entry_time_and_depth_limits_report_partial() {
        let f = Fixture::new();
        for i in 0..10 { f.file(&format!("files/data/{i}"), 1); }
        let fd = directory_at(libc::AT_FDCWD, &CString::new(f.0.as_os_str().as_bytes()).unwrap()).unwrap();
        let mut limited = Scan::new("data", 4, Duration::from_secs(2));
        limited.folder(fd.as_raw_fd(), &["files"], &["data"]);
        assert_eq!((limited.result.bytes, limited.result.partial), (3,true));
        let mut timed = Scan::new("data", 100, Duration::ZERO);
        timed.folder(fd.as_raw_fd(), &["files"], &["data"]);
        assert_eq!((timed.result.bytes, timed.result.partial), (0,true));
        f.file(&format!("cache/{}nested", "d/".repeat(MAX_DEPTH + 3)), 99);
        assert!(row(&snapshot(&f.0).unwrap(), "cache").partial);
    }
}
