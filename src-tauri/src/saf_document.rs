//! Android document operations accept only a structured content URI from the
//! system picker. This parses shape, not authority to access: Android must
//! independently grant the exact URI and check that grant at I/O time.

use std::{fs, io, path::{Path, PathBuf}};

pub(crate) const MAX_DOCUMENT: u64 = 2 * 1024 * 1024 * 1024;

pub(crate) fn content_uri(raw: &str) -> Option<&str> {
    if raw.len() > 32 * 1024 || raw.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\' || c == '#') {
        return None;
    }
    let rest = raw.strip_prefix("content://")?;
    let (authority, object) = rest.split_once('/')?;
    // Android may include a numeric profile id, not arbitrary URL userinfo.
    // The resolver still checks the exact (unaltered) URI's grant.
    let authority = if let Some((profile, provider)) = authority.split_once('@') {
        if profile.is_empty() || profile.len() > 10 || !profile.bytes().all(|c| c.is_ascii_digit()) { return None; }
        provider
    } else { authority };
    if authority.is_empty() || authority.len() > 255 || authority.starts_with('.') || authority.ends_with('.')
        || !authority.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
    {
        return None;
    }
    let path = object.split_once('?').map_or(object, |(path, _)| path);
    if path.is_empty() || path.split('/').any(|p| p.is_empty() || p == "." || p == "..") { return None; }
    // Preserve opaque document ids (including encoded slashes, colons, etc.),
    // but do not pass malformed escapes or embedded control characters.
    let bytes = object.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let pair = bytes.get(at + 1..at + 3)?;
            if !pair.iter().all(u8::is_ascii_hexdigit) { return None; }
            let hex = std::str::from_utf8(pair).ok()?;
            let decoded = u8::from_str_radix(hex, 16).ok()?;
            if decoded.is_ascii_control() { return None; }
            at += 3;
        } else {
            at += 1;
        }
    }
    Some(raw)
}

fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidData, "Invalid private document staging path") }

/// Only the real app-private cache, never a symlink to another edition or
/// a directory elsewhere. Resolve Android's dataDir alias at the anchor.
pub(crate) fn cache_root(data_dir: &Path) -> io::Result<PathBuf> {
    let mut root = data_dir.canonicalize()?;
    for name in ["cache", "ie-recomp-documents"] {
        root.push(name);
        let m = match fs::symlink_metadata(&root) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                match fs::create_dir(&root) {
                    Ok(()) => {},
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {},
                    Err(e) => return Err(e),
                }
                fs::symlink_metadata(&root)?
            }
            Err(e) => return Err(e),
        };
        if !m.is_dir() || m.file_type().is_symlink() { return Err(invalid()); }
    }
    if root.canonicalize()? != root { return Err(invalid()); }
    Ok(root)
}

/// Exactly one regular file inside one private staging subfolder, never a
/// symlink/hardlink or a path supplied by a provider. Bounds are rechecked
/// before transfer even though the native stream is also bounded.
pub(crate) fn staged_file(root: &Path, file: &Path, max_bytes: u64) -> io::Result<PathBuf> {
    if !(1..=MAX_DOCUMENT).contains(&max_bytes) { return Err(invalid()); }
    let parent = file.parent().ok_or_else(invalid)?;
    let dir = fs::symlink_metadata(parent)?;
    let m = fs::symlink_metadata(file)?;
    if !dir.is_dir() || dir.file_type().is_symlink() || !m.is_file() || m.file_type().is_symlink() || m.len() > max_bytes {
        return Err(invalid());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() != 1 { return Err(invalid()); }
    }
    let canonical = file.canonicalize()?;
    if root.canonicalize()? != root || canonical.parent().and_then(Path::parent) != Some(root) {
        return Err(invalid());
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture() -> PathBuf {
        let serial = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let data = std::env::temp_dir().join(format!("saf-fixture-{}-{serial}", std::process::id()));
        fs::create_dir(&data).unwrap();
        data
    }

    #[test]
    fn only_structured_content_uris_are_accepted_unchanged() {
        for uri in [
            "content://com.android.externalstorage.documents/document/primary%3ADownload%2Ffixture.sav",
            "content://com.android.providers.downloads.documents/document/msf%3A123",
            "content://10@com.android.documents/document/abc?mode=read",
            "content://provider_name/document/file%20name.zip",
        ] {
            assert_eq!(content_uri(uri), Some(uri));
        }
        for uri in [
            "", "/data/files/data/editionB/saves/test.sav", "save.sav",
            "file:///data/files/data/editionB/saves/test.sav", "https://provider/document/abc",
            "content://", "content:///x", "content://provider", "content://provider/",
            "content://provider/?id=abc", "content://user@provider/doc", "content://provider:12/doc",
            "content://provider/a/../b", "content://provider/a/./b", "content://provider/file#fragment",
            "content://provider/x%0", "content://provider/x%gg", "content://provider/x%00",
            "content://provider/x%0A", "content://provider/file\\name", "content://provider/file name",
            "content://provider/raw\nname",
        ] {
            assert_eq!(content_uri(uri), None, "{uri:?}");
        }
        assert!(content_uri(&format!("content://provider/{}", "z".repeat(33 * 1024))).is_none());
    }

    #[test]
    fn raw_cross_edition_destination_never_reaches_a_document_dispatch() {
        let data = fixture();
        let target = data.join("other-edition.sav");
        fs::write(&target, b"synthetic original").unwrap();
        for path in [target.display().to_string(), format!("file://{}", target.display())] {
            let mut dispatched = false;
            if let Some(_uri) = content_uri(&path) {
                dispatched = true; // the guarded call sites never reach staging/provider here
            }
            assert!(!dispatched);
            assert_eq!(fs::read(&target).unwrap(), b"synthetic original");
        }
    }

    #[test]
    fn bounded_staging_rejects_files_outside_its_direct_subfolder() {
        let data = fixture();
        let root = cache_root(&data).unwrap();
        let dir = root.join("fixture");
        fs::create_dir(&dir).unwrap();
        let file = dir.join("sample.sav");
        fs::write(&file, b"synthetic").unwrap();
        assert_eq!(staged_file(&root, &file, 9).unwrap(), file.canonicalize().unwrap());
        assert!(staged_file(&root, &file, 8).is_err());
        assert!(staged_file(&root, &file, 0).is_err());
        let outside = data.join("sample.sav");
        fs::write(&outside, b"outside").unwrap();
        assert!(staged_file(&root, &outside, 100).is_err());
        assert_eq!(fs::read(&outside).unwrap(), b"outside");
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_cache_and_staged_file_or_hardlink_fail_closed() {
        use std::os::unix::fs::symlink;
        let data = fixture();
        let outside = data.join("unrelated");
        fs::create_dir(&outside).unwrap();
        symlink(&outside, data.join("cache")).unwrap();
        assert!(cache_root(&data).is_err());
        let data = fixture();
        let root = cache_root(&data).unwrap();
        let dir = root.join("fixture");
        fs::create_dir(&dir).unwrap();
        let original = data.join("other.sav");
        fs::write(&original, b"synthetic untouched").unwrap();
        let link = dir.join("link.sav");
        symlink(&original, &link).unwrap();
        assert!(staged_file(&root, &link, 100).is_err());
        let hard = dir.join("hard.sav");
        fs::hard_link(&original, &hard).unwrap();
        assert!(staged_file(&root, &hard, 100).is_err());
        assert_eq!(fs::read(&original).unwrap(), b"synthetic untouched");
    }
}
