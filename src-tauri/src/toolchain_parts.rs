//! The Windows compiler without what no game needs (the libraries of three other processors, a debugger, Python): the
//! ranges of its archive listed in `toolchain_parts.txt` (scripts/toolchain-parts.py), 90 MB of 190. Each is checked by
//! its SHA-256; one already there from a download cut short is not asked again. Only for the very archive the list was
//! made from: any other is downloaded whole.
//!
//! What was unpacked is written down (`LIST`): a power cut can leave files with nothing in them, an antivirus take one
//! away, and the compiler still looks there.

use std::collections::BTreeMap;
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
        let Ok(mut f) = open(&self.file(dir)) else { return false };
        let mut h = Sha256::new();
        io::copy(&mut f, &mut h).is_ok_and(|n| n == self.to - self.from) && format!("{:x}", h.finalize()) == self.sha256
    }
}

fn open(path: &Path) -> io::Result<std::fs::File> {
    crate::patience::patiently(|| std::fs::File::open(path))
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

/// In the compiler's folder: "<CRC-32> <size> <name>" for each of its files, then how many there are.
const LIST: &str = "ie-recomp.files";
/// Beside it once they have all been read again.
const READ_AGAIN: &str = "ie-recomp.checked";

/// The compilers for other processors, 210 MB.
fn left_out(name: &Path) -> bool {
    name.components().nth(1).is_some_and(|c| ["armv7-w64-mingw32", "i686-w64-mingw32", "aarch64-w64-mingw32"].iter().any(|d| c.as_os_str() == *d))
}

/// Unpacks in `to` the files that are whole in the parts of `dir`; returns how many.
pub(crate) fn unpack(dir: &Path, size: u64, parts: &[Part], to: &Path, cancel: &AtomicBool) -> Result<usize, String> {
    let files = parts.iter().map(|p| Ok((p.from, p.to, open(&p.file(dir))?))).collect::<io::Result<_>>().map_err(|e| e.to_string())?;
    unpack_from(files, size, to, cancel)
}

/// The same with the whole archive.
pub(crate) fn unpack_whole(archive: &Path, to: &Path, cancel: &AtomicBool) -> Result<usize, String> {
    let file = open(archive).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    unpack_from(vec![(0, size, file)], size, to, cancel)
}

fn unpack_from(files: Vec<(u64, u64, std::fs::File)>, size: u64, to: &Path, cancel: &AtomicBool) -> Result<usize, String> {
    let missed = Arc::new(AtomicBool::new(false));
    let mut lists: BTreeMap<PathBuf, (usize, String)> = BTreeMap::new();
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
        if left_out(&name) {
            continue;
        }
        let path = to.join(&name);
        if entry.is_dir() {
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let mut out = crate::patience::patiently(|| std::fs::File::create(&path)).map_err(|e| e.to_string())?;
        match io::copy(&mut entry, &mut out) {
            Ok(n) => {
                count += 1;
                if let Some(root) = name.components().next().filter(|r| r.as_os_str() != name.as_os_str()) {
                    let list = lists.entry(to.join(root)).or_default();
                    let inside: Vec<_> = name.components().skip(1).map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                    list.0 += 1;
                    list.1.push_str(&format!("{:08x} {n} {}\n", entry.crc32(), inside.join("/")));
                }
            }
            // Half of it only: it is one of those left out.
            Err(_) if missed.load(Ordering::SeqCst) => {
                drop(out);
                std::fs::remove_file(&path).map_err(|e| e.to_string())?;
            }
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    for (root, (n, mut list)) in lists {
        list.push_str(&format!("{n}\n"));
        crate::patience::write(&root.join(LIST), list.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(count)
}

/// Whether the compiler of `root` is as it was unpacked: what is wrong with it, None when nothing is known (a launcher up
/// to 0.1.35 unpacked it, and wrote nothing down).
pub(crate) fn whole(root: &Path, cancel: &AtomicBool) -> Option<Result<(), String>> {
    let list = match crate::patience::patiently(|| std::fs::read(root.join(LIST))) {
        Ok(l) => String::from_utf8_lossy(&l).into_owned(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
        Err(e) => return Some(Err(format!("{LIST}: {e}"))),
    };
    let lines: Vec<&str> = list.lines().collect();
    let Some((_, files)) = lines.split_last().filter(|(n, files)| n.parse() == Ok(files.len())) else {
        return Some(Err(format!("{LIST}: cut short")));
    };
    for line in files {
        if cancel.load(Ordering::SeqCst) {
            break;
        }
        let mut words = line.splitn(3, ' ');
        let (Some(crc), Some(size), Some(name)) = (words.next(), words.next(), words.next()) else { return Some(Err(format!("{LIST}: {line}"))) };
        let mut h = crc32fast::Hasher::new();
        let read = open(&root.join(name)).and_then(|mut f| {
            let mut block = vec![0u8; 1 << 16];
            let mut n = 0u64;
            loop {
                match f.read(&mut block)? {
                    0 => return Ok(n),
                    k => {
                        h.update(&block[..k]);
                        n += k as u64;
                    }
                }
            }
        });
        match read {
            Ok(n) if n.to_string() == size && format!("{:08x}", h.finalize()) == crc => {}
            Ok(_) => return Some(Err(format!("{name} is damaged"))),
            Err(e) => return Some(Err(format!("{name}: {e}"))),
        }
    }
    Some(Ok(()))
}

/// The same, once for each compiler: what has been read again after it was unpacked is on the disk for good.
pub(crate) fn whole_once(root: &Path, cancel: &AtomicBool) -> Result<(), String> {
    if root.join(READ_AGAIN).is_file() {
        return Ok(());
    }
    match whole(root, cancel) {
        Some(Ok(())) if !cancel.load(Ordering::SeqCst) => {
            let _ = crate::patience::write(&root.join(READ_AGAIN), b"");
            Ok(())
        }
        Some(Err(e)) => Err(e),
        _ => Ok(()),
    }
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
        // What is there is known: a file emptied by a power cut, or taken away.
        let (cc, first) = (out.join("cc"), out.join("cc/first"));
        assert_eq!(whole(&cc, &go), Some(Ok(())));
        assert_eq!(whole_once(&cc, &go), Ok(()));
        std::fs::write(&first, vec![0u8; 10_000]).unwrap();
        assert_eq!(whole(&cc, &go), Some(Err("first is damaged".into())));
        std::fs::remove_file(&first).unwrap();
        assert!(whole(&cc, &go).unwrap().is_err());
        // Read again once already: only a failure makes it look again.
        assert_eq!(whole_once(&cc, &go), Ok(()));
        std::fs::remove_file(cc.join(READ_AGAIN)).unwrap();
        assert!(whole_once(&cc, &go).is_err());
        std::fs::write(cc.join(LIST), "").unwrap();
        assert!(whole(&cc, &go).unwrap().is_err());
        std::fs::remove_file(cc.join(LIST)).unwrap();
        assert_eq!(whole(&cc, &go), None);
        assert!(left_out(Path::new("cc/i686-w64-mingw32/lib/x.a")) && !left_out(Path::new("cc/x86_64-w64-mingw32/lib/x.a")));
        // The whole archive gives everything.
        std::fs::write(dir.join("all.zip"), &bytes).unwrap();
        assert_eq!(unpack_whole(&dir.join("all.zip"), &dir.join("all"), &go), Ok(4));
        assert_eq!(whole(&dir.join("all/cc"), &go), Some(Ok(())));
        // Damaged: not good, and the archive's own sum says so too.
        let mut bad = std::fs::read(parts[0].file(&dir)).unwrap();
        bad[500] ^= 1;
        std::fs::write(parts[0].file(&dir), bad).unwrap();
        assert!(!parts[0].good(&dir));
        assert!(unpack(&dir, size, &parts, &out, &go).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
