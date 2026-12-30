//! Android stores screenshots in each edition's private directory, unlike the
//! desktop's shared gallery. Paths and set-aside moves must not cross editions.

use std::{fs, io, path::{Path, PathBuf}};

fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidData, "Invalid private screenshot path") }

fn safe_dir(path: &Path, missing: bool) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() && path.canonicalize()? == path => Ok(()),
        Ok(_) => Err(invalid()),
        Err(e) if missing && e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// The only gallery directory for this known edition. No fallback to a
/// different module or to the launcher's global settings. A missing final
/// screenshot folder is normal before the first capture; never create it on read.
pub(crate) fn private_shots(files: &Path, stem: &str) -> io::Result<PathBuf> {
    if stem.is_empty() || !stem.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') {
        return Err(invalid());
    }
    let base = files.canonicalize()?;
    let data = base.join("data");
    let edition = data.join(stem);
    let shots = edition.join("screenshots");
    safe_dir(&data, false)?;
    safe_dir(&edition, false)?;
    safe_dir(&shots, true)?;
    Ok(shots)
}

/// The bin is a directory inside the same verified screenshot folder.
pub(crate) fn deleted(shots: &Path, create: bool) -> io::Result<PathBuf> {
    safe_dir(shots, !create)?;
    let bin = shots.join(".deleted");
    if create {
        match fs::symlink_metadata(&bin) {
            Ok(_) => {},
            Err(e) if e.kind() == io::ErrorKind::NotFound => match fs::create_dir(&bin) {
                Ok(()) => {},
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {},
                Err(e) => return Err(e),
            },
            Err(e) => return Err(e),
        }
    }
    safe_dir(&bin, !create)?;
    Ok(bin)
}

pub(crate) fn modified(m: &fs::Metadata) -> Option<u64> {
    u64::try_from(m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).ok()
}

fn single_link(m: &fs::Metadata) -> bool {
    #[cfg(unix)]
    { use std::os::unix::fs::MetadataExt; m.nlink() == 1 }
    #[cfg(not(unix))]
    { let _ = m; true } // this path is only used on Android
}

fn valid_name(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && !id.contains(['/', '\\']) && !id.contains("..")
        && Path::new(id).extension().is_some_and(|x| x.eq_ignore_ascii_case("png") || x.eq_ignore_ascii_case("bmp"))
}

/// Exact file the player saw, not another same-name screenshot. It must still
/// be regular, singly linked, and directly within the captured canonical folder.
pub(crate) fn picture(dir: &Path, id: &str, expected_modified: u64) -> io::Result<PathBuf> {
    if !valid_name(id) { return Err(invalid()); }
    safe_dir(dir, false)?;
    let path = dir.join(id);
    let m = fs::symlink_metadata(&path)?;
    if !m.is_file() || m.file_type().is_symlink() || !single_link(&m) || modified(&m) != Some(expected_modified)
        || path.canonicalize()? != path
    {
        return Err(invalid());
    }
    Ok(path)
}

fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    #[cfg(unix)]
    { use std::os::unix::fs::MetadataExt; a.dev() == b.dev() && a.ino() == b.ino() }
    #[cfg(not(unix))]
    { a.len() == b.len() && modified(a) == modified(b) }
}

/// Open and verify both directories before moving anything; the kernel
/// operation uses their descriptors, not paths that can be redirected by a
/// later pathname lookup.
fn open_dir(path: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    safe_dir(path, false)?;
    let dir = fs::OpenOptions::new().read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC).open(path)?;
    verify_dir(path, &dir)?;
    Ok(dir)
}

fn verify_dir(path: &Path, dir: &fs::File) -> io::Result<()> {
    safe_dir(path, false)?;
    if !same_file(&fs::symlink_metadata(path)?, &dir.metadata()?) { return Err(invalid()); }
    Ok(())
}

fn c_name(name: &str) -> io::Result<std::ffi::CString> {
    std::ffi::CString::new(name).map_err(|_| invalid())
}

/// Inspect the exact entry relative to the retained source directory. No
/// screenshot bytes are read, and a substituted symlink or special file
/// cannot be used to satisfy the original snapshot.
fn verify_source(dir: &fs::File, name: &std::ffi::CStr, expected: &fs::Metadata, stamp: u64) -> io::Result<()> {
    use std::os::fd::{AsRawFd, FromRawFd};
    let fd = unsafe {
        libc::openat(dir.as_raw_fd(), name.as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
    };
    if fd < 0 { return Err(io::Error::last_os_error()); }
    // SAFETY: openat returned a new owned descriptor, closed by File.
    let opened = unsafe { fs::File::from_raw_fd(fd) };
    let m = opened.metadata()?;
    if !m.is_file() || !single_link(&m) || modified(&m) != Some(stamp) || !same_file(&m, expected) {
        return Err(invalid());
    }
    Ok(())
}

/// One atomic kernel rename with no replacement. Use the syscall rather
/// than requiring an Android NDK/libc symbol from a newer API level. If a
/// device's kernel, filesystem or sandbox cannot perform it, refuse safely:
/// no link-then-unlink fallback (a crash there would leave hidden hardlinks).
fn rename_noreplace(from_dir: &fs::File, from: &std::ffi::CStr, to_dir: &fs::File, to: &std::ffi::CStr) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    // SAFETY: the retained descriptors and NUL-terminated names are valid
    // for the duration of this syscall; RENAME_NOREPLACE is a kernel flag.
    let result = unsafe {
        libc::syscall(libc::SYS_renameat2, from_dir.as_raw_fd(), from.as_ptr(),
            to_dir.as_raw_fd(), to.as_ptr(), libc::RENAME_NOREPLACE as libc::c_uint)
    };
    if result == 0 { return Ok(()); }
    let error = io::Error::last_os_error();
    if matches!(error.raw_os_error(), Some(libc::ENOSYS | libc::EINVAL | libc::EOPNOTSUPP | libc::EXDEV | libc::EPERM)) {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "Atomic no-replace move unavailable; original kept"));
    }
    Err(error)
}

fn move_unique_with(
    from: &Path, to_dir: &Path, first: &str, expected_modified: u64,
    mut rename: impl FnMut(&fs::File, &std::ffi::CStr, &fs::File, &std::ffi::CStr) -> io::Result<()>,
) -> io::Result<String> {
    let source_dir = from.parent().ok_or_else(invalid)?;
    let source_name = from.file_name().and_then(|n| n.to_str()).ok_or_else(invalid)?;
    if !valid_name(first) || source_dir == to_dir { return Err(invalid()); }
    // The operation reservation in the caller excludes launcher edits and
    // the Android game lease. Also validate the actual directory descriptors.
    picture(source_dir, source_name, expected_modified)?;
    let source_fd = open_dir(source_dir)?;
    let target_fd = open_dir(to_dir)?;
    let original_name = c_name(source_name)?;
    for n in 0..100_000 {
        let name = if n == 0 { first.to_string() } else { format!("{n}-{first}") };
        let target_name = c_name(&name)?;
        // Recheck the exact ID, timestamp, single link and directory before
        // every attempt, including if another file reserves a target name.
        let original = picture(source_dir, source_name, expected_modified)?;
        verify_dir(source_dir, &source_fd)?;
        verify_dir(to_dir, &target_fd)?;
        verify_source(&source_fd, &original_name, &fs::symlink_metadata(&original)?, expected_modified)?;
        match rename(&source_fd, &original_name, &target_fd, &target_name) {
            Ok(()) => return Ok(name),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "No free screenshot name"))
}

fn move_unique(from: &Path, to_dir: &Path, first: &str, expected_modified: u64) -> io::Result<String> {
    move_unique_with(from, to_dir, first, expected_modified, rename_noreplace)
}

pub(crate) fn set_aside(shots: &Path, id: &str, expected_modified: u64) -> io::Result<()> {
    let from = picture(shots, id, expected_modified)?;
    let bin = deleted(shots, true)?;
    move_unique(&from, &bin, id, expected_modified).map(|_| ())
}

fn first_name(name: &str) -> &str {
    // Preserve the established bin's numbered collision names.
    match name.split_once('-') {
        Some((n, rest)) if !n.is_empty() && !rest.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) => rest,
        _ => name,
    }
}

pub(crate) fn put_back(shots: &Path, id: &str, expected_modified: u64) -> io::Result<String> {
    let bin = deleted(shots, false)?;
    let from = picture(&bin, id, expected_modified)?;
    move_unique(&from, shots, first_name(id), expected_modified)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture() -> (PathBuf, PathBuf, PathBuf) {
        let serial = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("gallery-fixture-{}-{serial}", std::process::id()));
        let a = root.join("data/edition-a/screenshots");
        let b = root.join("data/edition-b/screenshots");
        fs::create_dir_all(&a).unwrap(); fs::create_dir_all(&b).unwrap();
        (root, a, b)
    }

    fn timestamp(path: &Path) -> u64 { modified(&fs::metadata(path).unwrap()).unwrap() }

    #[test]
    fn same_id_in_two_editions_stays_in_its_captured_folder() {
        let (root, _, b) = fixture();
        let a = private_shots(&root, "edition-a").unwrap();
        let id = "shared.png";
        fs::write(a.join(id), b"synthetic A").unwrap();
        fs::write(b.join(id), b"synthetic B").unwrap();
        let m = timestamp(&a.join(id));
        assert!(picture(&a, id, m.saturating_add(100)).is_err());
        assert_eq!(picture(&a, id, m).unwrap(), a.join(id));
        set_aside(&a, id, m).unwrap();
        assert_eq!(fs::read(b.join(id)).unwrap(), b"synthetic B");
        assert_eq!(fs::read(a.join(".deleted").join(id)).unwrap(), b"synthetic A");
        assert_eq!(put_back(&a, id, m).unwrap(), id);
        assert_eq!(fs::read(a.join(id)).unwrap(), b"synthetic A");
        assert_eq!(fs::read(b.join(id)).unwrap(), b"synthetic B");
    }

    #[test]
    fn atomic_move_has_one_name_and_one_link_after_success() {
        let (root, _, _) = fixture();
        let a = private_shots(&root, "edition-a").unwrap();
        let original = a.join("atomic.png");
        fs::write(&original, b"synthetic atomic").unwrap();
        let before = fs::symlink_metadata(&original).unwrap();
        let stamp = timestamp(&original);
        set_aside(&a, "atomic.png", stamp).unwrap();
        let moved = a.join(".deleted/atomic.png");
        let after = fs::symlink_metadata(&moved).unwrap();
        assert!(!original.exists());
        assert!(single_link(&after) && same_file(&before, &after));
        assert_eq!(fs::read(&moved).unwrap(), b"synthetic atomic");
        assert_eq!(put_back(&a, "atomic.png", stamp).unwrap(), "atomic.png");
        assert!(!moved.exists());
        assert!(single_link(&fs::symlink_metadata(&original).unwrap()));
    }

    #[test]
    fn unsupported_atomic_move_refuses_without_fallback_or_duplicate() {
        let (root, _, _) = fixture();
        let a = private_shots(&root, "edition-a").unwrap();
        let original = a.join("unsupported.png");
        fs::write(&original, b"synthetic original").unwrap();
        let bin = deleted(&a, true).unwrap();
        let e = move_unique_with(&original, &bin, "unsupported.png", timestamp(&original),
            |_, _, _, _| Err(io::Error::new(io::ErrorKind::Unsupported, "fixture unavailable"))).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::Unsupported);
        assert_eq!(fs::read(&original).unwrap(), b"synthetic original");
        assert!(!bin.join("unsupported.png").exists());
        assert!(single_link(&fs::symlink_metadata(&original).unwrap()));
    }

    #[test]
    fn collision_preserves_both_files_in_gallery_and_bin() {
        let (root, _, _) = fixture();
        let a = private_shots(&root, "edition-a").unwrap();
        let id = "same.png";
        fs::write(a.join(id), b"first").unwrap();
        let m1 = timestamp(&a.join(id));
        set_aside(&a, id, m1).unwrap();
        fs::write(a.join(id), b"second").unwrap();
        let m2 = timestamp(&a.join(id));
        set_aside(&a, id, m2).unwrap();
        assert_eq!(fs::read(a.join(".deleted/same.png")).unwrap(), b"first");
        assert_eq!(fs::read(a.join(".deleted/1-same.png")).unwrap(), b"second");
        fs::write(a.join(id), b"existing").unwrap();
        assert_eq!(put_back(&a, id, m1).unwrap(), "1-same.png");
        assert_eq!(put_back(&a, "1-same.png", m2).unwrap(), "2-same.png");
        assert_eq!(fs::read(a.join(id)).unwrap(), b"existing");
        assert_eq!(fs::read(a.join("1-same.png")).unwrap(), b"first");
        assert_eq!(fs::read(a.join("2-same.png")).unwrap(), b"second");
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_folder_bin_file_and_dangling_collision_are_refused_or_preserved() {
        use std::os::unix::fs::symlink;
        let (root, a, b) = fixture();
        symlink(b.parent().unwrap(), root.join("data/alias")).unwrap();
        assert!(private_shots(&root, "alias").is_err());
        fs::write(a.join("safe.png"), b"synthetic").unwrap();
        let m = timestamp(&a.join("safe.png"));
        fs::create_dir(b.join(".deleted")).unwrap();
        symlink(b.join(".deleted"), a.join(".deleted")).unwrap();
        assert!(set_aside(&a, "safe.png", m).is_err());
        assert_eq!(fs::read(a.join("safe.png")).unwrap(), b"synthetic");
        let (root, _, b) = fixture();
        let a = private_shots(&root, "edition-a").unwrap();
        fs::write(b.join("foreign.png"), b"other edition").unwrap();
        symlink(b.join("foreign.png"), a.join("link.png")).unwrap();
        fs::hard_link(b.join("foreign.png"), a.join("hard.png")).unwrap();
        assert!(picture(&a, "link.png", timestamp(&b.join("foreign.png"))).is_err());
        assert!(picture(&a, "hard.png", timestamp(&b.join("foreign.png"))).is_err());
        let bin = deleted(&a, true).unwrap();
        symlink(a.join("absent.png"), bin.join("safe.png")).unwrap();
        fs::write(a.join("safe.png"), b"safe source").unwrap();
        set_aside(&a, "safe.png", timestamp(&a.join("safe.png"))).unwrap();
        assert!(fs::symlink_metadata(bin.join("safe.png")).unwrap().file_type().is_symlink());
        assert_eq!(fs::read(bin.join("1-safe.png")).unwrap(), b"safe source");
        assert_eq!(fs::read(b.join("foreign.png")).unwrap(), b"other edition");
    }
}
