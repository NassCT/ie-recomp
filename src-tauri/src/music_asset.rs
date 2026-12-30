//! Android's asset protocol may read only the validated output of its existing
//! launcher audio cache, never a directory, source cartridge, or arbitrary file.
//! These checks touch file metadata and a WAV container header only.

use std::{fs, io::{self, Read}, path::{Path, PathBuf}};

const NAMES: &[&str] = &["TITLE", "op00", "bg_end"];
const IE3_CODES: &[&str] = &["axgp", "axgz", "axbp", "axbz", "axsp", "axsz"];
const LANGS: &[&str] = &["en", "fr", "de", "es", "it"];

fn invalid() -> io::Error { io::Error::new(io::ErrorKind::InvalidData, "Invalid private music cache") }

fn single_link(meta: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.nlink() == 1
    }
    #[cfg(not(unix))]
    { let _ = meta; true } // this asset authorization is used only on Android
}

fn regular(path: &Path) -> io::Result<fs::Metadata> {
    let m = fs::symlink_metadata(path)?;
    if !m.is_file() || m.file_type().is_symlink() || !single_link(&m) {
        return Err(invalid());
    }
    Ok(m)
}

fn same_file(a: &fs::Metadata, b: &fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        a.dev() == b.dev() && a.ino() == b.ino()
    }
    #[cfg(not(unix))]
    { a.len() == b.len() }
}

/// Accept only the known cache names, not an arbitrary .wav or .new file.
/// For a particular requested track, the authorization separately binds its
/// source edition. A stale partial .new file is never exposed.
fn cache_stem(stem: &str) -> bool {
    if NAMES.contains(&stem) { return true; }
    if let Some(name) = stem.strip_prefix("ie1-") { return NAMES.contains(&name); }
    let Some(rest) = stem.strip_prefix("ie3-") else { return false };
    let Some((name, suffix)) = rest.split_once('-') else { return false };
    if !NAMES.contains(&name) { return false; }
    match suffix.split_once('-') {
        Some((edition, lang)) => IE3_CODES.contains(&edition) && LANGS.contains(&lang),
        None => LANGS.contains(&suffix), // legacy cache for an unlabelled dump; never granted below
    }
}

fn expected_name(name: &str, id: &str, source: &str) -> bool {
    let Some(stem) = name.strip_suffix(".wav") else { return false };
    if !cache_stem(stem) { return false; }
    if let Some(track) = id.strip_prefix("ie3:") {
        let source = source.to_ascii_lowercase();
        return IE3_CODES.contains(&source.as_str()) && NAMES.contains(&track)
            && LANGS.iter().any(|lang| stem == format!("ie3-{track}-{source}-{lang}"));
    }
    if let Some(track) = id.strip_prefix("ie1:") {
        return NAMES.contains(&track) && stem == format!("ie1-{track}");
    }
    NAMES.contains(&id) && stem == id
}

fn wav_header(path: &Path, meta: &fs::Metadata) -> io::Result<()> {
    // Recheck the opened inode before reading. A symlink or hard link is not
    // acceptable; no sample bytes are needed to validate the container.
    let mut file = fs::File::open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || !single_link(&opened) || !same_file(meta, &opened) {
        return Err(invalid());
    }
    let mut h = [0u8; 44];
    file.read_exact(&mut h)?;
    let u16_at = |i| u16::from_le_bytes([h[i], h[i + 1]]);
    let u32_at = |i| u32::from_le_bytes([h[i], h[i + 1], h[i + 2], h[i + 3]]);
    let channels = u16_at(22);
    let rate = u32_at(24);
    let block = u16_at(32);
    let data = u32_at(40);
    if &h[..4] != b"RIFF" || &h[8..16] != b"WAVEfmt " || &h[36..40] != b"data"
        || u32_at(16) != 16 || u16_at(20) != 1 || !matches!(channels, 1 | 2)
        || !matches!(rate, 16364 | 32728) || u16_at(34) != 16 || block != channels * 2
        || u32_at(28) != rate * u32::from(block) || data == 0 || data % u32::from(block) != 0
        || u64::from(data) + 44 != opened.len() || u64::from(u32_at(4)) + 8 != opened.len()
    {
        return Err(invalid());
    }
    Ok(())
}

/// A metadata incarnation of the already verified linked source. This is
/// not a content hash; changing/replacing a link invalidates its cache
/// without opening or rehashing the cartridge, or deleting previous caches.
pub(crate) fn source_stamp(path: &Path) -> io::Result<String> {
    let m = regular(path)?;
    if path.canonicalize()? != path { return Err(invalid()); }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(format!("{:x}-{:x}-{:x}-{:x}-{:x}-{:x}-{:x}",
            m.dev(), m.ino(), m.len(), m.mtime(), m.mtime_nsec(), m.ctime(), m.ctime_nsec()))
    }
    #[cfg(not(unix))]
    {
        use std::time::UNIX_EPOCH;
        let time = m.modified()?.duration_since(UNIX_EPOCH).map_err(|_| invalid())?.as_nanos();
        Ok(format!("{:x}-{:x}", m.len(), time))
    }
}

fn safe_component(s: &str) -> bool {
    !s.is_empty() && s.len() <= 160 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}

/// Each linked edition and metadata incarnation gets a private cache, separate
/// from game saves, and from legacy caches that weren't bound to a source.
/// Unknown files cause refusal rather than being pruned by the decoder.
pub(crate) fn prepare(files: &Path, source_stem: &str, stamp: &str) -> io::Result<PathBuf> {
    if !safe_component(source_stem) || !safe_component(stamp) { return Err(invalid()); }
    let base = files.canonicalize()?;
    let mut cache = base.clone();
    for (i, part) in ["mobile-ui", "music-cache", source_stem, stamp].iter().enumerate() {
        cache.push(part);
        let m = match fs::symlink_metadata(&cache) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound && i != 0 => {
                match fs::create_dir(&cache) {
                    Ok(()) => {},
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {},
                    Err(e) => return Err(e),
                }
                fs::symlink_metadata(&cache)?
            }
            Err(e) => return Err(e),
        };
        if !m.is_dir() || m.file_type().is_symlink() { return Err(invalid()); }
    }
    if cache.canonicalize()? != cache { return Err(invalid()); }
    for entry in fs::read_dir(&cache)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        let Some(name) = name.to_str() else { return Err(invalid()); };
        let Some((stem, ext)) = name.rsplit_once('.') else { return Err(invalid()); };
        if !cache_stem(stem) || !matches!(ext, "wav" | "new") { return Err(invalid()); }
        let m = regular(&path)?;
        if ext == "wav" { wav_header(&path, &m)?; }
    }
    Ok(cache)
}

/// The only path to grant: a canonical, regular, singly linked, correctly
/// named PCM WAV directly inside the already verified directory.
pub(crate) fn exact_file(cache: &Path, path: &Path, id: &str, source: &str) -> io::Result<PathBuf> {
    let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(invalid)?;
    if path.parent() != Some(cache) || !expected_name(name, id, source) || cache.canonicalize()? != cache {
        return Err(invalid());
    }
    let m = regular(path)?;
    let canonical = path.canonicalize()?;
    if canonical != cache.join(name) { return Err(invalid()); }
    wav_header(path, &m)?;
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture() -> (PathBuf, PathBuf) {
        let serial = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let files = std::env::temp_dir().join(format!("music-cache-fixture-{}-{serial}", std::process::id()));
        let dir = files.join("mobile-ui/music-cache/synthetic/stamp");
        fs::create_dir_all(&dir).unwrap();
        (files, dir)
    }

    /// One zero sample: no game audio, just a valid synthetic container.
    fn silence(path: &Path) {
        let mut h = Vec::new();
        h.extend(b"RIFF"); h.extend(38u32.to_le_bytes()); h.extend(b"WAVEfmt ");
        h.extend(16u32.to_le_bytes()); h.extend(1u16.to_le_bytes()); h.extend(1u16.to_le_bytes());
        h.extend(16364u32.to_le_bytes()); h.extend(32728u32.to_le_bytes()); h.extend(2u16.to_le_bytes());
        h.extend(16u16.to_le_bytes()); h.extend(b"data"); h.extend(2u32.to_le_bytes()); h.extend([0, 0]);
        fs::write(path, h).unwrap();
    }

    #[test]
    fn exact_private_wav_and_source_edition_only() {
        let (files, dir) = fixture();
        let file = dir.join("ie3-TITLE-axgp-en.wav");
        silence(&file);
        let cache = prepare(&files, "synthetic", "stamp").unwrap();
        let file = cache.join(file.file_name().unwrap());
        assert_eq!(exact_file(&cache, &file, "ie3:TITLE", "AXGP").unwrap(), file);
        assert!(exact_file(&cache, &file, "ie3:TITLE", "AXGZ").is_err());
        assert!(exact_file(&cache, &file, "ie3:op00", "AXGP").is_err());
        assert!(exact_file(&cache, &file, "TITLE", "BEEF").is_err());
        assert!(prepare(&files, "../other-edition", "stamp").is_err());
        assert_ne!(prepare(&files, "other-edition", "stamp").unwrap(), cache);
        let elsewhere = files.join("TITLE.wav");
        silence(&elsewhere);
        assert!(exact_file(&cache, &elsewhere, "TITLE", "BEEF").is_err());
    }

    #[test]
    fn invalid_cache_entries_are_not_pruned_or_authorized() {
        let (files, dir) = fixture();
        let unexpected = dir.join("unrelated.txt");
        fs::write(&unexpected, b"fixture, leave it alone").unwrap();
        assert!(prepare(&files, "synthetic", "stamp").is_err());
        assert_eq!(fs::read(&unexpected).unwrap(), b"fixture, leave it alone");
        let (files, dir) = fixture();
        let fake = dir.join("TITLE.wav");
        fs::write(&fake, b"not a wav").unwrap();
        assert!(prepare(&files, "synthetic", "stamp").is_err());
        assert_eq!(fs::read(&fake).unwrap(), b"not a wav");
    }

    #[test]
    fn source_replacement_gets_a_new_cache_without_deleting_old() {
        let (files, _) = fixture();
        let source = files.canonicalize().unwrap().join("source.fixture");
        fs::write(&source, b"synthetic source").unwrap();
        let first = source_stamp(&source).unwrap();
        let old_cache = prepare(&files, "synthetic", &first).unwrap();
        let old = old_cache.join("TITLE.wav");
        silence(&old);
        // Only synthetic fixture bytes are changed; no game/cart is opened.
        fs::write(&source, b"changed synthetic source").unwrap();
        let second = source_stamp(&source).unwrap();
        assert_ne!(first, second);
        let newer = prepare(&files, "synthetic", &second).unwrap();
        assert_ne!(old_cache, newer);
        assert!(old.is_file());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_directories_files_and_hardlinks_are_refused() {
        use std::os::unix::fs::symlink;
        let (files, dir) = fixture();
        let outside = files.join("unrelated");
        fs::create_dir(&outside).unwrap();
        let alias = files.join("mobile-ui/music-cache/another");
        symlink(&outside, &alias).unwrap();
        assert!(prepare(&files, "another", "stamp").is_err());
        let source = outside.join("TITLE.wav");
        silence(&source);
        symlink(&source, dir.join("TITLE.wav")).unwrap();
        assert!(prepare(&files, "synthetic", "stamp").is_err());
        let (files, dir) = fixture();
        let source = files.join("test.wav");
        silence(&source);
        fs::hard_link(&source, dir.join("TITLE.wav")).unwrap();
        assert!(prepare(&files, "synthetic", "stamp").is_err());
        assert!(source.is_file()); // neither the link nor its source was removed
    }
}
