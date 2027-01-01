//! The Windows compiler without what no game needs (the libraries of three other processors, a debugger, Python): the
//! ranges of its archive listed in `toolchain_parts.txt` (scripts/toolchain-parts.py), 90 MB of 190. Each is checked by
//! its SHA-256; one already there from a download cut short is not asked again. Only for the very archive the list was
//! made from: any other is downloaded whole.

use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use sha2::{Digest, Sha256};

pub(crate) struct Part {
    pub(crate) from: u64,
    pub(crate) to: u64,
    sha256: &'static str,
}

/// The parts of the archive of this SHA-256, if the list is its.
pub(crate) fn of(archive: &str) -> Option<(u64, Vec<Part>)> {
    parse(include_str!("toolchain_parts.txt"), archive)
}

fn parse(list: &'static str, archive: &str) -> Option<(u64, Vec<Part>)> {
    let mut lines = list.lines();
    let (sum, size) = lines.next()?.split_once(' ')?;
    let size = size.parse().ok()?;
    let parts: Option<Vec<Part>> = lines
        .map(|l| {
            let mut w = l.split(' ');
            let part = Part { from: w.next()?.parse().ok()?, to: w.next()?.parse().ok()?, sha256: w.next()? };
            (part.from < part.to && part.to <= size).then_some(part)
        })
        .collect();
    (sum == archive).then_some((size, parts?))
}

impl Part {
    pub(crate) fn file(&self, dir: &Path) -> PathBuf {
        dir.join(format!("{}.part", self.from))
    }

    /// Whether it is there, whole.
    pub(crate) fn good(&self, dir: &Path) -> bool {
        let Ok(mut f) = std::fs::File::open(self.file(dir)) else { return false };
        let mut h = Sha256::new();
        io::copy(&mut f, &mut h).is_ok_and(|n| n == self.to - self.from) && format!("{:x}", h.finalize()) == self.sha256
    }
}

/// The archive, of which only the parts can be read.
struct Parts {
    files: Vec<(u64, u64, std::fs::File)>,
    size: u64,
    at: u64,
    /// Something that is not there was asked for.
    missed: Arc<AtomicBool>,
}

impl Read for Parts {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.at >= self.size || out.is_empty() {
            return Ok(0);
        }
        let at = self.at;
        let Some((from, to, file)) = self.files.iter_mut().find(|(from, to, _)| (*from..*to).contains(&at)) else {
            self.missed.store(true, Ordering::SeqCst);
            return Err(io::Error::other("not downloaded"));
        };
        file.seek(SeekFrom::Start(at - *from))?;
        let most = out.len().min((*to - at) as usize);
        let n = file.read(&mut out[..most])?;
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Parts {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::End(n) => self.size.checked_add_signed(n),
            SeekFrom::Current(n) => self.at.checked_add_signed(n),
        };
        self.at = at.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        Ok(self.at)
    }
}

/// Unpacks in `to` the files that are whole in the parts of `dir`; returns how many.
pub(crate) fn unpack(dir: &Path, size: u64, parts: &[Part], to: &Path, cancel: &AtomicBool) -> Result<usize, String> {
    let missed = Arc::new(AtomicBool::new(false));
    let files = parts.iter().map(|p| Ok((p.from, p.to, std::fs::File::open(p.file(dir))?))).collect::<io::Result<_>>().map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(Parts { files, size, at: 0, missed: missed.clone() }).map_err(|e| e.to_string())?;
    let mut count = 0;
    for i in 0..zip.len() {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".into());
        }
        missed.store(false, Ordering::SeqCst);
        let mut entry = match zip.by_index(i) {
            Ok(e) => e,
            Err(_) if missed.load(Ordering::SeqCst) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let name = entry.enclosed_name().ok_or("unsafe name in the archive")?;
        let path = to.join(name);
        if entry.is_dir() {
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let mut out = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        match io::copy(&mut entry, &mut out) {
            Ok(_) => count += 1,
            // Half of it only: it is one of those left out.
            Err(_) if missed.load(Ordering::SeqCst) => {
                drop(out);
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn the_list_is_read() {
        let (size, parts) = of("e3ad77d117a4bea19a7a3b333341824d79a5a371004a10e25b8504e7b3047666").unwrap();
        assert_eq!((size, parts.last().unwrap().to), (190_725_905, 190_725_905));
        assert!(parts.windows(2).all(|w| w[0].to <= w[1].from));
        assert!(parts.iter().map(|p| p.to - p.from).sum::<u64>() < 100_000_000);
        // Another archive.
        assert!(of(&"a".repeat(64)).is_none());
        assert!(parse("a 10\n0 11 b\n", "a").is_none());
        assert!(parse("a 10\n0 x b\n", "a").is_none());
    }

    /// Files of an archive of which the middle is missing.
    #[test]
    fn only_the_whole_files_are_unpacked() {
        let dir = std::env::temp_dir().join(format!("ie-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut made = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        for name in ["cc/first", "cc/second", "cc/third", "cc/bin/last"] {
            made.start_file(name, stored).unwrap();
            made.write_all(&[name.as_bytes()[3]; 10_000]).unwrap();
        }
        let bytes = made.finish().unwrap().into_inner();
        let size = bytes.len() as u64;
        // Without half of the second file and all of the third.
        let part = |from: u64, to: u64| Part { from, to, sha256: Box::leak(format!("{:x}", Sha256::digest(&bytes[from as usize..to as usize])).into_boxed_str()) };
        let parts = [part(0, 8_000), part(8_000, 16_000), part(30_100, size)];
        for p in &parts {
            assert!(!p.good(&dir));
            std::fs::write(p.file(&dir), &bytes[p.from as usize..p.to as usize]).unwrap();
            assert!(p.good(&dir));
        }
        let out = dir.join("out");
        let go = AtomicBool::new(false);
        assert_eq!(unpack(&dir, size, &parts, &out, &go), Ok(2));
        assert_eq!(std::fs::read(out.join("cc/first")).unwrap(), vec![b'f'; 10_000]);
        assert_eq!(std::fs::read(out.join("cc/bin/last")).unwrap(), vec![b'b'; 10_000]);
        assert!(!out.join("cc/second").exists() && !out.join("cc/third").exists());
        // Damaged: not good, and the archive's own sum says so too.
        let mut bad = std::fs::read(parts[0].file(&dir)).unwrap();
        bad[500] ^= 1;
        std::fs::write(parts[0].file(&dir), bad).unwrap();
        assert!(!parts[0].good(&dir));
        assert!(unpack(&dir, size, &parts, &out, &go).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
