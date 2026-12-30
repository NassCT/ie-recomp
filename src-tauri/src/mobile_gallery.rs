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

/// A hard link is an atomic, exclusive publication: even a dangling symlink
/// or a screenshot created concurrently reserves its destination name. Only
/// remove the source after the same image is present at the checked destination.
/// Filesystems without hard-link support refuse rather than overwrite or copy
/// incompletely. If interrupted after linking, both names remain recoverable.
fn move_unique(from: &Path, to_dir: &Path, first: &str, expected_modified: u64) -> io::Result<String> {
    let source_dir = from.parent().ok_or_else(invalid)?;
    let source_name = from.file_name().and_then(|n| n.to_str()).ok_or_else(invalid)?;
    if !valid_name(first) || source_dir == to_dir { return Err(invalid()); }
    for n in 0..100_000 {
        let name = if n == 0 { first.to_string() } else { format!("{n}-{first}") };
        let to = to_dir.join(&name);
        picture(source_dir, source_name, expected_modified)?;
        safe_dir(to_dir, false)?;
        match fs::hard_link(from, &to) {
            Ok(()) => {
                // Both paths must still denote the same image. Never delete
                // the source after an unsuccessful or ambiguous publication.
                safe_dir(source_dir, false)?;
                safe_dir(to_dir, false)?;
                let a = fs::symlink_metadata(from)?;
                let b = fs::symlink_metadata(&to)?;
                if !a.is_file() || !b.is_file() || !same_file(&a, &b)
                    || modified(&a) != Some(expected_modified) || modified(&b) != Some(expected_modified)
                    || from.canonicalize()? != from || to.canonicalize()? != to
                { return Err(invalid()); }
                fs::remove_file(from)?;
                return Ok(name);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(io::ErrorKind::AlreadyExists, "No free screenshot name"))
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
