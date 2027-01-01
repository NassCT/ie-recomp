//! Copy-only import primitives. No source entry is removed; publishing a staged entry never
//! replaces a destination, even when another process creates it after the inventory.

use sha2::{Digest, Sha256};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fingerprint {
    pub sha: [u8; 32],
    pub bytes: u64,
    pub directory: bool,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn link(meta: &Metadata) -> bool {
    if meta.file_type().is_symlink() { return true; }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Includes directory junctions and other reparse points, not just ordinary symlinks.
        if meta.file_attributes() & 0x400 != 0 { return true; }
    }
    false
}

fn checked_meta(path: &Path) -> io::Result<Metadata> {
    let m = path.symlink_metadata()?;
    if link(&m) || !(m.is_file() || m.is_dir()) {
        Err(invalid("link or non-regular entry"))
    } else {
        Ok(m)
    }
}

/// Refuse even a symlink ancestor. For a not-yet-created destination, inspect its existing
/// ancestors instead; a directory observed absent here is still checked after creation.
pub(crate) fn checked_path(path: &Path) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    for ancestor in path.ancestors() {
        match checked_meta(ancestor) {
            Ok(m) if ancestor == path || m.is_dir() => (),
            Ok(_) => return Err(invalid("non-directory parent")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
    }
    let mut existing = path.as_path();
    let mut suffix = Vec::new();
    while existing.symlink_metadata().is_err() {
        suffix.push(existing.file_name().ok_or_else(|| invalid("invalid path"))?);
        existing = existing.parent().ok_or_else(|| invalid("invalid parent"))?;
    }
    let mut canonical = existing.canonicalize()?;
    for name in suffix.into_iter().rev() {
        canonical.push(name);
    }
    Ok(canonical)
}

fn children(path: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out = fs::read_dir(path)?
        .map(|r| r.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()?;
    if out.iter().any(|entry| entry.file_name().and_then(|n| n.to_str()).is_some_and(|n|
        matches!(n.to_ascii_lowercase().as_str(), ".git" | ".gitmodules" | ".hg" | ".svn" | ".codex" | ".agents"))) {
        return Err(invalid("unexpected repository metadata"));
    }
    out.sort();
    Ok(out)
}

fn feed_name(hash: &mut Sha256, name: &str) {
    hash.update((name.len() as u64).to_le_bytes());
    hash.update(name.as_bytes());
}

fn fingerprint_inner(path: &Path, depth: usize, count: &mut usize) -> io::Result<Fingerprint> {
    *count += 1;
    if depth > 64 || *count > 100_000 { return Err(invalid("entry limit")); }
    let m = checked_meta(path)?;
    let mut digest = Sha256::new();
    let mut bytes = 0u64;
    let directory = m.is_dir();
    if directory {
        digest.update(b"directory\0");
        for child in children(path)? {
            let name = child.file_name().and_then(|n| n.to_str()).ok_or_else(|| invalid("invalid filename"))?;
            let sub = fingerprint_inner(&child, depth + 1, count)?;
            feed_name(&mut digest, name);
            digest.update([u8::from(sub.directory)]);
            digest.update(sub.sha);
            bytes = bytes.checked_add(sub.bytes).ok_or_else(|| invalid("size overflow"))?;
        }
    } else {
        // File SHA is over exactly its bytes, independent of the name.
        let mut f = File::open(path)?;
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 { break; }
            digest.update(&buf[..n]);
            bytes += n as u64;
        }
        let after = checked_meta(path)?;
        if bytes != m.len() || bytes != after.len() || m.modified()? != after.modified()? {
            return Err(invalid("source changed while reading"));
        }
    }
    Ok(Fingerprint { sha: digest.finalize().into(), bytes, directory })
}

pub(crate) fn fingerprint(path: &Path) -> io::Result<Fingerprint> {
    checked_path(path)?;
    fingerprint_inner(path, 0, &mut 0)
}

/// Reject a source root inside or enclosing any destination root (including a nonexistent one).
pub(crate) fn no_overlap(source: &Path, destinations: &[&Path]) -> io::Result<()> {
    let source = checked_path(source)?;
    for &dest in destinations {
        let dest = checked_path(dest)?;
        if source.starts_with(&dest) || dest.starts_with(&source) {
            return Err(invalid("source and destination overlap"));
        }
    }
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn c_path(path: &Path) -> io::Result<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| invalid("invalid path"))
}

#[cfg(target_os = "linux")]
fn publish(staged: &Path, target: &Path) -> io::Result<()> {
    let a = c_path(staged)?;
    let b = c_path(target)?;
    // No-replace even if the destination appeared after preview.
    if unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE as _) } == 0 {
        Ok(())
    } else { Err(io::Error::last_os_error()) }
}

#[cfg(target_os = "macos")]
fn publish(staged: &Path, target: &Path) -> io::Result<()> {
    let a = c_path(staged)?;
    let b = c_path(target)?;
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) } == 0 {
        Ok(())
    } else { Err(io::Error::last_os_error()) }
}

#[cfg(windows)]
fn publish(staged: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let a: Vec<u16> = staged.as_os_str().encode_wide().chain([0]).collect();
    let b: Vec<u16> = target.as_os_str().encode_wide().chain([0]).collect();
    // Do not request MOVEFILE_REPLACE_EXISTING.
    if unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) } != 0 {
        Ok(())
    } else { Err(io::Error::last_os_error()) }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn publish(_staged: &Path, _target: &Path) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "exclusive rename unavailable"))
}

static STAGE: AtomicU64 = AtomicU64::new(0);

/// Private, uniquely created staging directory in the same filesystem as its eventual target.
/// Nothing outside this directory is ever removed on cleanup.
struct Stage(PathBuf);

impl Stage {
    fn new(parent: &Path) -> io::Result<Self> {
        checked_path(parent)?;
        fs::create_dir_all(parent)?;
        checked_path(parent)?;
        for _ in 0..100 {
            let path = parent.join(format!(".import-{}-{}", std::process::id(), STAGE.fetch_add(1, Ordering::Relaxed)));
            #[cfg_attr(not(unix), allow(unused_mut))]
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(e),
            }
        }
        Err(invalid("could not create private import staging directory"))
    }
}
impl Drop for Stage {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

fn copy_inner(source: &Path, target: &Path, depth: usize, count: &mut usize) -> io::Result<()> {
    *count += 1;
    if depth > 64 || *count > 100_000 { return Err(invalid("entry limit")); }
    let meta = checked_meta(source)?;
    if meta.is_dir() {
        fs::create_dir(target)?;
        for from in children(source)? {
            let name = from.file_name().ok_or_else(|| invalid("invalid entry"))?;
            copy_inner(&from, &target.join(name), depth + 1, count)?;
        }
    } else {
        let mut reader = File::open(source)?;
        let mut writer = fs::OpenOptions::new().write(true).create_new(true).open(target)?;
        io::copy(&mut reader, &mut writer)?;
        // Keep a useful modification time for the save list. Imported files are the
        // player's private, writable copies, even when the original medium was read-only.
        writer.set_modified(meta.modified()?)?;
        let mut permissions = meta.permissions();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            permissions.set_mode((permissions.mode() & 0o100) | 0o600);
        }
        #[cfg(not(unix))]
        permissions.set_readonly(false);
        writer.set_permissions(permissions)?;
        writer.sync_all()?;
    }
    Ok(())
}

pub(crate) fn copy_verified(source: &Path, target: &Path, expected: &Fingerprint) -> io::Result<()> {
    checked_path(source)?;
    checked_path(target)?;
    if target.symlink_metadata().is_ok() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "destination exists"));
    }
    let parent = target.parent().ok_or_else(|| invalid("invalid target"))?;
    let stage = Stage::new(parent)?;
    let staged = stage.0.join("entry");
    copy_inner(source, &staged, 0, &mut 0)?;
    if fingerprint(&staged)? != *expected || fingerprint(source)? != *expected {
        return Err(invalid("source or copied data changed since inventory"));
    }
    checked_path(parent)?;
    publish(&staged, target)
}

/// Publish transformed metadata (e.g. an INI without active mods) with no overwrite.
pub(crate) fn write_verified(target: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    checked_path(target)?;
    let parent = target.parent().ok_or_else(|| invalid("invalid target"))?;
    let stage = Stage::new(parent)?;
    let staged = stage.0.join("entry");
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&staged)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file); // Windows requires no open handle at the time of the rename.
    if fs::read(&staged)? != bytes { return Err(invalid("copied metadata failed verification")); }
    checked_path(parent)?;
    publish(&staged, target)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test(name: &str) -> Stage {
        Stage::new(&std::env::temp_dir().canonicalize().unwrap().join(format!("legacy-import-test-{name}"))).unwrap()
    }
    #[test]
    fn same_content_same_digest_and_names_matter_in_tree() {
        let root = test("sha");
        let a = root.0.join("old");
        let b = root.0.join("new");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("same"), b"synthetic A").unwrap();
        fs::write(b.join("same"), b"synthetic A").unwrap();
        assert_eq!(fingerprint(&a).unwrap(), fingerprint(&b).unwrap());
        fs::rename(b.join("same"), b.join("other")).unwrap();
        assert_ne!(fingerprint(&a).unwrap(), fingerprint(&b).unwrap());
        assert_eq!(fingerprint(&a.join("same")).unwrap(), fingerprint(&b.join("other")).unwrap());
    }
    #[test]
    fn copy_does_not_change_source_or_overwrite_destination() {
        let root = test("copy");
        let a = root.0.join("old");
        let b = root.0.join("new");
        fs::create_dir(&a).unwrap();
        fs::write(a.join("save.dat"), b"fixture 1").unwrap();
        let expected = fingerprint(&a).unwrap();
        copy_verified(&a, &b, &expected).unwrap();
        assert_eq!(fingerprint(&a).unwrap(), expected);
        assert_eq!(fingerprint(&b).unwrap(), expected);
        fs::write(b.join("save.dat"), b"fixture 2").unwrap();
        assert_eq!(copy_verified(&a, &b, &expected).unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(b.join("save.dat")).unwrap(), b"fixture 2");
        assert_eq!(fs::read(a.join("save.dat")).unwrap(), b"fixture 1");
    }
    #[test]
    fn changed_after_preview_never_published() {
        let root = test("changed");
        let a = root.0.join("old");
        let b = root.0.join("new");
        fs::write(&a, b"before").unwrap();
        let expected = fingerprint(&a).unwrap();
        fs::write(&a, b"after").unwrap();
        assert!(copy_verified(&a, &b, &expected).is_err());
        assert!(!b.exists());
        assert_eq!(fs::read(a).unwrap(), b"after");
    }
    #[test]
    fn publish_no_clobber_even_for_empty_directory() {
        let root = test("publish");
        let a = root.0.join("old");
        let b = root.0.join("new");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        assert!(publish(&a, &b).is_err());
        assert!(a.is_dir() && b.is_dir());
        let c = root.0.join("settings.ini");
        write_verified(&c, b"[mods]\nenabled =\n").unwrap();
        assert!(write_verified(&c, b"other").is_err());
        assert_eq!(fs::read(c).unwrap(), b"[mods]\nenabled =\n");
    }
    #[test]
    fn refuses_overlap() {
        let root = test("overlap");
        assert!(no_overlap(&root.0, &[&root.0.join("a")]).is_err());
        assert!(no_overlap(&root.0.join("a"), &[&root.0]).is_err());
        assert!(no_overlap(&root.0.join("a"), &[&root.0.join("b")]).is_ok());
    }
    #[cfg(unix)]
    #[test]
    fn refuses_symbolic_links_and_parent_escape() {
        let root = test("links");
        let a = root.0.join("old");
        let b = root.0.join("outside");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(b.join("secret"), b"fixture").unwrap();
        std::os::unix::fs::symlink(&b, a.join("link")).unwrap();
        assert!(fingerprint(&a).is_err());
        assert!(fingerprint(&a.join("link/secret")).is_err());
        assert!(write_verified(&a.join("link/never"), b"x").is_err());
        assert!(!b.join("never").exists());
    }
}
