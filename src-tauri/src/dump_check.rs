//! Is the copy of a 3DS cartridge whole inside? A bad copy has the right size and the right headers, so it is prepared,
//! then the game stops hours later, at the first file that is wrong.
//!
//! The cartridge carries its own sums: RomFS has one per 4 KiB block, kept in two tables and a master one in the header
//! (IVFC), ExeFS one per file, and the extended header one. They are read once per copy, after the preparation (1.7 GB),
//! and nothing is refused: a translation written straight into the file has wrong sums too, and works.
//! (A DS copy needs none of this: `cartridge::check` knows the sum of each whole cartridge.)

use crate::cartridge::Version;
use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

const MEDIA_UNIT: u64 = 0x200;
/// What is read at a time.
const CHUNK: u64 = 4 * 1024 * 1024;
/// The two tables of sums, at most (3.4 MB for the 1.7 GB of Inazuma Eleven 3).
const MAX_TABLE: u64 = 64 * 1024 * 1024;

/// The parts looked at, and those whose sum is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sums {
    pub parts: u64,
    pub wrong: u64,
}

/// What the launcher does about a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Act {
    Nothing,
    /// It is damaged or modified, and the player was not told.
    Tell,
    /// It takes the place of a damaged one, whose code the game was made from: the preparation is to be done again.
    Rebuild,
}

/// What is known of a copy, in `<local>/cartridge/<stem>.sums.json`.
#[derive(Debug, Serialize, Deserialize)]
struct Known {
    size: u64,
    modified: u128,
    sums: Sums,
    /// The player was told.
    told: bool,
}

fn u32_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as u64)
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    b.get(at..at + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()))
}

fn read_at<R: Read + Seek>(r: &mut R, at: u64, len: u64) -> io::Result<Vec<u8>> {
    r.seek(SeekFrom::Start(at))?;
    let mut out = vec![0; len as usize];
    r.read_exact(&mut out)?;
    Ok(out)
}

fn odd(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// The blocks of `len` bytes at `at` whose sum is not the one of `table`. The last one is filled up with zeros.
fn wrong_blocks<R: Read + Seek>(r: &mut R, at: u64, len: u64, block: u64, table: &[u8]) -> io::Result<Sums> {
    let parts = len.div_ceil(block);
    if (table.len() as u64) < parts * 32 {
        return Err(odd("table of sums too short"));
    }
    let chunk = CHUNK.max(block) / block * block;
    let mut sums = Sums { parts, wrong: 0 };
    let mut table = table.chunks_exact(32);
    let mut done = 0;
    while done < len {
        let mut bytes = read_at(r, at + done, chunk.min(len - done))?;
        done += bytes.len() as u64;
        bytes.resize(bytes.len().next_multiple_of(block as usize), 0);
        sums.wrong += bytes.chunks_exact(block as usize).zip(&mut table).filter(|(b, sum)| Sha256::digest(b)[..] != **sum).count() as u64;
    }
    Ok(sums)
}

/// The sums of the game's partition of a decrypted `.3ds` (`cartridge_3ds::check_file` has accepted its headers).
/// What cannot be followed because a size or a place is wrong counts as one wrong part.
fn sums_of<R: Read + Seek>(r: &mut R) -> io::Result<Sums> {
    let mut all = Sums { parts: 0, wrong: 0 };
    match add_sums(r, &mut all) {
        Err(e) if matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof) => Ok(Sums { parts: all.parts + 1, wrong: all.wrong + 1 }),
        other => other.map(|()| all),
    }
}

fn add_sums<R: Read + Seek>(r: &mut R, all: &mut Sums) -> io::Result<()> {
    let part = u32_at(&read_at(r, 0, 0x200)?, 0x120) * MEDIA_UNIT;
    let ncch = read_at(r, part, 0x200)?;
    let mut add = |s: Sums| {
        all.parts += s.parts;
        all.wrong += s.wrong;
    };
    let whole = |r: &mut R, at: u64, len: u64, sum: &[u8]| -> io::Result<Sums> {
        if len > MAX_TABLE {
            return Err(odd("part too large"));
        }
        Ok(Sums { parts: 1, wrong: (Sha256::digest(read_at(r, at, len)?)[..] != *sum) as u64 })
    };

    if u32_at(&ncch, 0x180) == 0x400 {
        add(whole(r, part + 0x200, 0x400, &ncch[0x160..0x180])?);
    }
    let exefs = part + u32_at(&ncch, 0x1A0) * MEDIA_UNIT;
    let files = read_at(r, exefs, 0x200)?;
    add(whole(r, exefs, u32_at(&ncch, 0x1A8) * MEDIA_UNIT, &ncch[0x1C0..0x1E0])?);
    for i in 0..10 {
        let (at, len) = (u32_at(&files, i * 16 + 8), u32_at(&files, i * 16 + 12));
        if len > 0 {
            // The sums are in the opposite order of the files.
            let sum = 0x200 - 32 * (i + 1);
            add(whole(r, exefs + 0x200 + at, len, &files[sum..sum + 32])?);
        }
    }

    let romfs = part + u32_at(&ncch, 0x1B0) * MEDIA_UNIT;
    let room = u32_at(&ncch, 0x1B4) * MEDIA_UNIT;
    add(whole(r, romfs, u32_at(&ncch, 0x1B8) * MEDIA_UNIT, &ncch[0x1E0..0x200])?);
    let head = read_at(r, romfs, 0x60)?;
    let master = u32_at(&head, 0x08);
    // (bytes, size of a block) of the two tables and of the files.
    let level = |i: usize| (u64_at(&head, 0x14 + 0x18 * i), 1u64 << u32_at(&head, 0x1C + 0x18 * i).min(63));
    let (one, two, data) = (level(0), level(1), level(2));
    if &head[..4] != b"IVFC"
        || master > MAX_TABLE || one.0 > MAX_TABLE || two.0 > MAX_TABLE || data.0 > room
        || [one.1, two.1, data.1].iter().any(|b| !(0x200..=CHUNK).contains(b))
    {
        return Err(odd("unknown RomFS layout"));
    }
    // The files come first, then the two tables.
    let data_at = (0x60 + master).next_multiple_of(data.1);
    let one_at = (data_at + data.0).next_multiple_of(data.1);
    let two_at = one_at + one.0.next_multiple_of(one.1);
    if two_at + two.0 > room {
        return Err(odd("RomFS tables out of the partition"));
    }
    let sums = read_at(r, romfs + 0x60, master)?;
    add(wrong_blocks(r, romfs + one_at, one.0, one.1, &sums)?);
    let sums = read_at(r, romfs + one_at, one.0)?;
    add(wrong_blocks(r, romfs + two_at, two.0, two.1, &sums)?);
    let sums = read_at(r, romfs + two_at, two.0)?;
    add(wrong_blocks(r, romfs + data_at, data.0, data.1, &sums)?);
    Ok(())
}

fn file_of(paths: &Paths, v: &Version) -> PathBuf {
    paths.local.join("cartridge").join(format!("{}.sums.json", v.stem))
}

fn stamp_of(dump: &Path) -> Option<(u64, u128)> {
    let m = std::fs::metadata(dump).ok()?;
    Some((m.len(), m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos())))
}

/// What was found last, maybe of another copy.
fn last(paths: &Paths, v: &Version) -> Option<Known> {
    serde_json::from_str(&std::fs::read_to_string(file_of(paths, v)).ok()?).ok()
}

/// What is known of the copy in use, if it was looked at.
fn known(paths: &Paths, v: &Version, dump: &Path) -> Option<Known> {
    let stamp = stamp_of(dump)?;
    last(paths, v).filter(|k| stamp == (k.size, k.modified))
}

fn keep(paths: &Paths, v: &Version, known: &Known) {
    let file = file_of(paths, v);
    let _ = std::fs::create_dir_all(file.parent().unwrap_or(&paths.local));
    if let Ok(text) = serde_json::to_string(known) {
        let _ = std::fs::write(file, text);
    }
}

/// One copy read at a time: who asks meanwhile gets the same answer.
static READING: Mutex<()> = Mutex::new(());

/// Looks at the 3DS copy of `v` the first time it is asked for.
pub fn look(paths: &Paths, v: &Version) -> Act {
    let Some(dump) = crate::cartridge_3ds::resolve_dump(paths, v).filter(|_| v.is_3ds()) else { return Act::Nothing };
    let _one = READING.lock().unwrap_or_else(|e| e.into_inner());
    let known = match known(paths, v, &dump) {
        Some(known) => known,
        None => {
            let Some((size, modified)) = stamp_of(&dump) else { return Act::Nothing };
            if crate::cartridge_3ds::check_file(&dump).is_err() {
                return Act::Nothing;
            }
            // A disk unplugged meanwhile is not the copy's fault: asked again next time.
            let Ok(sums) = File::open(&dump).and_then(|mut f| sums_of(&mut f)) else { return Act::Nothing };
            let known = Known { size, modified, sums, told: false };
            crate::prepare::log(paths, &format!("[cartridge-3ds] {}: {}", v.code, in_words(sums)));
            let before = last(paths, v);
            keep(paths, v, &known);
            if before.is_some_and(|b| b.sums.wrong > 0) {
                let _ = std::fs::remove_file(crate::prepare_3ds::stamp_file(paths, v));
                return Act::Rebuild;
            }
            known
        }
    };
    if known.sums.wrong > 0 && !known.told { Act::Tell } else { Act::Nothing }
}

/// The player closed the message: it is not shown again for this copy.
pub fn told(paths: &Paths, v: &Version) {
    if let Some(known) = crate::cartridge_3ds::resolve_dump(paths, v).and_then(|d| known(paths, v, &d)) {
        keep(paths, v, &Known { told: true, ..known });
    }
}

fn in_words(sums: Sums) -> String {
    match sums {
        Sums { parts, wrong: 0 } => format!("the {parts} sums of the copy are right"),
        Sums { parts, wrong } => format!("{wrong} of the {parts} sums of the copy are wrong (damaged or modified)"),
    }
}

/// The line of the report.
pub fn line(paths: &Paths, v: &Version) -> Option<String> {
    let dump = crate::cartridge_3ds::resolve_dump(paths, v).filter(|_| v.is_3ds())?;
    Some(known(paths, v, &dump).map_or_else(|| "not checked yet".into(), |k| in_words(k.sums)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `.3ds` with right sums: an extended header, an ExeFS of one file, a RomFS of `data` bytes.
    fn copy(data: usize) -> Vec<u8> {
        let sum = |b: &[u8]| Sha256::digest(b).to_vec();
        let table = |b: &[u8]| b.chunks(0x1000).flat_map(|c| { let mut c = c.to_vec(); c.resize(0x1000, 0); sum(&c) }).collect::<Vec<u8>>();
        let pad = |mut b: Vec<u8>| { b.resize(b.len().next_multiple_of(0x1000), 0); b };
        let files: Vec<u8> = (0..data).map(|i| (i / 7) as u8).collect();
        let two = table(&files);
        let one = table(&two);
        let master = table(&one);
        let mut romfs = vec![0u8; 0x60];
        romfs[..4].copy_from_slice(b"IVFC");
        romfs[8..12].copy_from_slice(&(master.len() as u32).to_le_bytes());
        for (i, l) in [one.len(), two.len(), files.len()].iter().enumerate() {
            romfs[0x14 + 0x18 * i..][..8].copy_from_slice(&(*l as u64).to_le_bytes());
            romfs[0x1C + 0x18 * i..][..4].copy_from_slice(&12u32.to_le_bytes());
        }
        romfs.extend(&master);
        let romfs = [pad(romfs), pad(files), pad(one), pad(two)].concat();

        let code = vec![7u8; 0x300];
        let mut exefs = vec![0u8; 0x200];
        exefs[..5].copy_from_slice(b".code");
        exefs[12..16].copy_from_slice(&(code.len() as u32).to_le_bytes());
        exefs[0x1E0..].copy_from_slice(&sum(&code));
        let exefs_sum = sum(&exefs);
        exefs.extend(&code);
        exefs.resize(0x600, 0);

        let extended = vec![3u8; 0x800];
        let mut ncch = vec![0u8; 0x200];
        ncch[0x100..0x104].copy_from_slice(b"NCCH");
        ncch[0x118..0x120].copy_from_slice(&0x0004_0000_000F_7F00u64.to_le_bytes());
        ncch[0x150..0x15A].copy_from_slice(b"CTR-P-AXGP");
        ncch[0x160..0x180].copy_from_slice(&sum(&extended[..0x400]));
        ncch[0x18F] = 4;
        for (at, n) in [(0x180, 0x400), (0x1A0, 5), (0x1A4, 3), (0x1A8, 1), (0x1B0, 8), (0x1B4, romfs.len() / 0x200)] {
            ncch[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
        }
        ncch[0x1B8] = 1;
        ncch[0x1C0..0x1E0].copy_from_slice(&exefs_sum);
        ncch[0x1E0..0x200].copy_from_slice(&sum(&romfs[..0x200]));
        let part = [ncch, extended, exefs, romfs].concat();

        let mut out = vec![0u8; 0x200];
        out[0x100..0x104].copy_from_slice(b"NCSD");
        out[0x120..0x124].copy_from_slice(&1u32.to_le_bytes());
        out[0x124..0x128].copy_from_slice(&((part.len() / 0x200) as u32).to_le_bytes());
        out.extend(part);
        out
    }

    fn sums(bytes: &[u8]) -> Sums {
        sums_of(&mut io::Cursor::new(bytes)).unwrap()
    }

    #[test]
    fn a_wrong_byte_is_found_wherever_it_is() {
        // More than one chunk, and a last block that is not full.
        let good = copy(5 * 1024 * 1024 + 123);
        let parts = sums(&good).parts;
        assert_eq!(sums(&good), Sums { parts, wrong: 0 });
        // Extended header, .code, first and last byte of the files.
        let data = 0x200 + 0x1000 + 0x1000;
        for at in [0x410, 0x200 + 0xA00 + 0x210, data, data + 5 * 1024 * 1024 + 122] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            assert_eq!(sums(&bad), Sums { parts, wrong: 1 }, "{at:#x}");
        }
        // Cut in the middle, or a layout that makes no sense: still said, never a crash.
        assert_eq!(sums(&good[..good.len() / 2]).wrong, 1);
        let mut odd = good.clone();
        odd[0x200 + 0x1000 + 0x1C] = 200;
        assert_eq!(sums(&odd).wrong, 2);
        let mut odd = good.clone();
        odd[0x200 + 0xA00 + 12..][..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(sums(&odd).wrong, 2);
    }

    #[test]
    fn the_player_is_told_once_per_copy() {
        let d = std::env::temp_dir().join(format!("ie-sums-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let v = crate::cartridge::version_of("AXGP").unwrap();
        std::fs::create_dir_all(&d).unwrap();
        assert!(look(&paths, v) == Act::Nothing && line(&paths, v).is_none());

        let (good, dump) = (copy(9000), d.join("ogre.3ds"));
        let mut bad = good.clone();
        bad[0x200 + 0x1000 + 0x1000] ^= 1;
        std::fs::write(&dump, &bad).unwrap();
        crate::cartridge_3ds::save_dump_path(&paths.data, v, &dump).unwrap();
        assert_eq!(line(&paths, v).unwrap(), "not checked yet");
        // Until the message is closed, a launcher that stops meanwhile says it again.
        assert_eq!([look(&paths, v), look(&paths, v)], [Act::Tell; 2]);
        told(&paths, v);
        assert_eq!(look(&paths, v), Act::Nothing);
        assert!(line(&paths, v).unwrap().starts_with("1 of the "));
        assert!(crate::crash_report::summary(&paths, v, None, &[]).contains("\n3DS copy: 1 of the "));
        let log = std::fs::read_to_string(paths.data.join("logs/preparation.log")).unwrap();
        assert_eq!(log.matches("(damaged or modified)").count(), 1, "{log}");

        // A good copy then: looked at, and the game made from the bad one is made again, once.
        let stamp = crate::prepare_3ds::stamp_file(&paths, v);
        std::fs::write(&stamp, "x").unwrap();
        std::fs::write(&dump, [good, vec![0; 0x200]].concat()).unwrap();
        assert_eq!([look(&paths, v), look(&paths, v)], [Act::Rebuild, Act::Nothing]);
        assert!(!stamp.exists());
        assert!(line(&paths, v).unwrap().ends_with("are right"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
