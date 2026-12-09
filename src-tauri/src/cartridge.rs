//! The player's cartridge (roadmap 2.3.e-6, decision record 0005): recognise it (size then
//! SHA-1, like the runtime), copy it into `cartridge/`, and build the game's data pack from it
//! (`ie2firestorm.pak`). The original file is never modified.
//!
//! IE2 comes in two versions, Tempête de Feu (BEEF) and Tempête de Glace (BEBF): the same code,
//! so the same executable plays both, but their own data and player files (`VERSIONS`). The
//! cartridge says which one it is; each has its own copy (`cartridge/ie2firestorm.nds`,
//! `cartridge/ie2blizzard.nds`), data pack (`ie2firestorm.pak`, `ie2blizzard.pak`), settings
//! (`ie2firestorm.ini`, `ie2blizzard.ini`) and saves (`ie2firestorm.sav`, `ie2blizzard.sav`; the
//! game code is in each save). Older launchers and games named them `ie2.*` and `ie2glace.*`:
//! rename.rs renames them at startup.
//!
//! Inazuma Eleven 1 (YEEF) is recognised the same way: `cartridge/ie1.nds`, `ie1.pak`, `ie1.ini`.
//!
//! The pack is byte for byte the runtime's (`runtime/src/setup.cpp`, `write_pak`) and
//! `tools/ntr/pak.py`'s: an "NTRPAK" header, then the cartridge areas the game reads, aligned
//! on 4 KiB.

use crate::error::fail;
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};

/// A version of the game (`config/ie2fr/dumps.json` in the game's repository; keep in step).
#[derive(Debug, PartialEq)]
pub struct Version {
    /// The game code in the cartridge header (and in the saves, at 0x14).
    pub code: &'static str,
    /// The name of its files: `<stem>.nds`, `<stem>.pak`, `<stem>.ini`, `<stem>.sav`.
    pub stem: &'static str,
    /// The name older launchers and games gave them (rename.rs).
    pub old_stem: &'static str,
    /// The interface's name for it (`games.<id>` in the translations).
    pub id: &'static str,
    /// The game it is a version of, and the name of that game's executable (`ie2`, `ie1`): the
    /// versions of a game share their executable, their saves and their mods.
    pub game: &'static str,
}

/// The versions, Tempête de Feu first: the one an installation of an older launcher has. Inazuma
/// Eleven 1 (YEEF, `config/ie1/dumps.json`) is another game: its own executable, built from its
/// kit's files for that game (a kit of one game, or `games/ie1/` of a kit of several; prepare.rs,
/// `Sdk::supports`, `Sdk::for_version`).
pub const VERSIONS: &[Version] = &[
    Version { code: "BEEF", stem: "ie2firestorm", old_stem: "ie2", id: "fire", game: "ie2" },
    Version { code: "BEBF", stem: "ie2blizzard", old_stem: "ie2glace", id: "ice", game: "ie2" },
    Version { code: "YEEF", stem: "ie1", old_stem: "ie1", id: "ie1", game: "ie1" },
];

pub fn version_of(code: &str) -> Option<&'static Version> {
    VERSIONS.iter().find(|v| v.code == code)
}

/// The version a save belongs to, from its game code, whatever the region: the code's last letter
/// is the region (BEEF French, BEEP European, BEBS Spanish…), the first three the version (BEE Fire
/// Storm, BEB Blizzard, YEE Inazuma Eleven 1). Every region has the same game data, so a save of
/// any region plays.
pub fn version_of_save(code: &str) -> Option<&'static Version> {
    let family = code.get(..3)?;
    VERSIONS.iter().find(|v| v.code.starts_with(family))
}

/// The recognised cartridges (`config/ie2fr/dumps.json` in the game's repository; keep in step).
pub struct Known {
    pub sha1: &'static str,
    pub size: u64,
    pub variant: &'static str,
    pub region: &'static str,
    pub supported: bool,
    /// Its version's game code.
    pub code: &'static str,
}

pub const KNOWN: &[Known] = &[
    Known { sha1: "233487cc3526194a40cc0f83e6b69b771c48eb31", size: 268_435_456, variant: "retail", region: "EUR-FR", supported: true, code: "BEEF" },
    Known { sha1: "8d14f2c396c52502f3c1b2386fb9b94648f1bd22", size: 268_435_456, variant: "glace", region: "EUR-FR", supported: true, code: "BEBF" },
    Known { sha1: "7fd6dfbd3821b17e0f8dbbf0bcea151c659d2b52", size: 268_435_456, variant: "retail", region: "EUR-FR", supported: true, code: "YEEF" },
];

/// The game code of IE2 Fire Storm, the first version.
pub const GAME_CODE: &[u8; 4] = b"BEEF";
/// The game code of Inazuma Eleven 1 (French cartridge).
pub const IE1_CODE: &str = "YEEF";

/// The versions of the same game as `v` (IE2's two, or IE1).
pub fn same_game(v: &Version) -> impl Iterator<Item = &'static Version> + '_ {
    VERSIONS.iter().filter(move |x| x.game == v.game)
}

/// The copy of a version's cartridge, in `cartridge/`: `ie2firestorm.nds`, `ie2blizzard.nds`, `ie1.nds`.
pub fn file(v: &Version) -> String {
    format!("{}.nds", v.stem)
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    pub sha1: String,
    pub region: String,
    /// The version's game code.
    pub code: String,
}

fn load32(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0)
}

/// Recognises the cartridge; a clear message if it is not the right one.
pub fn check(rom: &[u8], progress: &mut dyn FnMut(f64)) -> Result<Checked, String> {
    if rom.len() < 0x4000 {
        return Err(fail("cartridge.notNds").into());
    }
    let code = &rom[0x0C..0x10];
    if !VERSIONS.iter().any(|v| v.code.as_bytes() == code) {
        let name = String::from_utf8_lossy(&rom[0..12]).trim_end_matches('\0').trim().to_string();
        return Err(fail("cartridge.wrongGame").with("name", name).with("code", String::from_utf8_lossy(code)).into());
    }
    let mut sha = sha1_smol::Sha1::new();
    for (i, chunk) in rom.chunks(8 << 20).enumerate() {
        sha.update(chunk);
        progress(((i + 1) * (8 << 20)).min(rom.len()) as f64 / rom.len() as f64);
    }
    let sha1 = sha.digest().to_string();
    match KNOWN.iter().find(|k| k.sha1 == sha1) {
        Some(k) if k.supported => Ok(Checked { sha1, region: k.region.into(), code: k.code.into() }),
        Some(k) => Err(fail("cartridge.modified").with("variant", k.variant).into()),
        None => Err(fail("cartridge.unknown").with("sha1", sha1).with("expected", KNOWN[0].sha1).into()),
    }
}

/// Copies the cartridge to `dir/<stem>.nds` (`ie2firestorm.nds`, `ie2blizzard.nds`; through a temporary
/// file). Nothing if it is already there.
pub fn copy_in(dir: &Path, from: &Path, rom: &[u8], v: &Version) -> Result<PathBuf, String> {
    let to = dir.join(file(v));
    if std::fs::canonicalize(from).ok().is_some_and(|f| std::fs::canonicalize(&to).ok() == Some(f)) {
        return Ok(to);
    }
    std::fs::create_dir_all(dir).map_err(|e| fail("fs.createFailed").with("path", dir.display()).detail(e))?;
    let tmp = to.with_extension("nds.tmp");
    std::fs::write(&tmp, rom).map_err(|e| fail("cartridge.copyDiskFull").detail(e))?;
    std::fs::rename(&tmp, &to).map_err(|e| fail("cartridge.copyFailed").detail(e))?;
    Ok(to)
}

const ALIGN: u64 = 0x1000;
const MERGE_GAP: u64 = 0x1000;

fn align_up(v: u64) -> u64 {
    v.div_ceil(ALIGN) * ALIGN
}

/// The areas the game may read, sorted and merged (the runtime's `rom_ranges`).
fn rom_ranges(rom: &[u8]) -> Vec<(u64, u64)> {
    let size = rom.len() as u64;
    let mut spans: Vec<(u64, u64)> = vec![(0, 0x4000)];
    for at in [0x20usize, 0x30, 0x40, 0x48, 0x50, 0x58] {
        let off = load32(rom, at) as u64;
        let len = load32(rom, at + if at < 0x40 { 0x0C } else { 4 }) as u64;
        if len != 0 {
            spans.push((off, off + len));
        }
    }
    let banner = load32(rom, 0x68) as u64;
    if banner != 0 {
        spans.push((banner, banner + 0x1240));
    }
    let (fat, fat_size) = (load32(rom, 0x48) as u64, load32(rom, 0x4C) as u64);
    let mut i = 0;
    while i + 8 <= fat_size && fat + i + 8 <= size {
        let (start, end) = (load32(rom, (fat + i) as usize) as u64, load32(rom, (fat + i + 4) as usize) as u64);
        if end > start {
            spans.push((start, end));
        }
        i += 8;
    }
    spans.sort();
    let mut merged: Vec<(u64, u64)> = Vec::new();
    for (start, end) in spans {
        let end = end.min(size);
        if start >= end {
            continue;
        }
        match merged.last_mut() {
            Some(last) if start <= last.1 + MERGE_GAP => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

/// Writes the data pack (through a temporary file).
pub fn write_pak(rom: &[u8], sha1: &str, path: &Path, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let ranges = rom_ranges(rom);
    let mut pos = align_up(0x38 + 24 * ranges.len() as u64);
    let mut head = vec![0u8; pos as usize];
    head[0..8].copy_from_slice(b"NTRPAK\0\0");
    head[8..12].copy_from_slice(&1u32.to_le_bytes());
    head[0x0C..0x10].copy_from_slice(&rom[0x0C..0x10]);
    for i in 0..20 {
        head[0x10 + i] = u8::from_str_radix(&sha1[2 * i..2 * i + 2], 16).map_err(|_| fail("cartridge.badSha1"))?;
    }
    head[0x28..0x30].copy_from_slice(&(rom.len() as u64).to_le_bytes());
    head[0x30..0x34].copy_from_slice(&(ranges.len() as u32).to_le_bytes());
    let mut total = 0u64;
    for (i, (start, end)) in ranges.iter().enumerate() {
        let at = 0x38 + 24 * i;
        head[at..at + 8].copy_from_slice(&start.to_le_bytes());
        head[at + 8..at + 16].copy_from_slice(&(end - start).to_le_bytes());
        head[at + 16..at + 24].copy_from_slice(&pos.to_le_bytes());
        pos = align_up(pos + end - start);
        total += end - start;
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| fail("fs.createFailed").with("path", dir.display()).detail(e))?;
    }
    let tmp = path.with_extension("pak.tmp");
    let mut write = || -> std::io::Result<()> {
        let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        f.write_all(&head)?;
        let zeros = [0u8; ALIGN as usize];
        let mut written = 0u64;
        for &(start, end) in &ranges {
            for chunk in rom[start as usize..end as usize].chunks(8 << 20) {
                f.write_all(chunk)?;
                written += chunk.len() as u64;
                progress(written as f64 / total as f64);
            }
            let pad = (align_up(end - start) - (end - start)) as usize;
            f.write_all(&zeros[..pad])?;
        }
        f.flush()
    };
    if let Err(e) = write().and_then(|()| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(fail("fs.writeDiskFull").with("path", path.display()).detail(e).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn saves_of_every_region() {
        assert_eq!(version_of_save("BEEF").map(|v| v.id), Some("fire"));
        assert_eq!(version_of_save("BEEP").map(|v| v.id), Some("fire"));
        assert_eq!(version_of_save("BEBS").map(|v| v.id), Some("ice"));
        assert_eq!(version_of_save("BEBJ").map(|v| v.id), Some("ice"));
        assert_eq!(version_of_save("YEEF").map(|v| (v.id, v.game)), Some(("ie1", "ie1")));
        assert!(version_of_save("BOEJ").is_none());
        assert!(version_of_save("").is_none());
    }

    use super::*;
    use crate::error::code_of;

    /// A small "cartridge": header, ARM9 and two files in the FAT.
    fn rom() -> Vec<u8> {
        let mut r = vec![0u8; 0x20000];
        r[0..9].copy_from_slice(b"INAZUMA11");
        r[0x0C..0x10].copy_from_slice(GAME_CODE);
        r[0x20..0x24].copy_from_slice(&0x4000u32.to_le_bytes()); // ARM9 at 0x4000
        r[0x2C..0x30].copy_from_slice(&0x100u32.to_le_bytes()); // of 0x100 bytes
        r[0x48..0x4C].copy_from_slice(&0x5000u32.to_le_bytes()); // FAT at 0x5000
        r[0x4C..0x50].copy_from_slice(&16u32.to_le_bytes());
        for (i, (s, e)) in [(0x8000u32, 0x8100u32), (0x10000, 0x10010)].iter().enumerate() {
            r[0x5000 + 8 * i..0x5004 + 8 * i].copy_from_slice(&s.to_le_bytes());
            r[0x5004 + 8 * i..0x5008 + 8 * i].copy_from_slice(&e.to_le_bytes());
        }
        for (i, b) in r.iter_mut().enumerate().skip(0x8000) {
            *b = (i % 251) as u8;
        }
        r
    }

    #[test]
    fn ranges() {
        // Header + ARM9 + FAT merged (gap ≤ 4 KiB), then the two files.
        assert_eq!(rom_ranges(&rom()), vec![(0, 0x5010), (0x8000, 0x8100), (0x10000, 0x10010)]);
    }

    #[test]
    fn recognize() {
        let r = rom();
        let mut p = |_| {};
        assert_eq!(code_of(&check(&r, &mut p).unwrap_err()).as_deref(), Some("cartridge.unknown"));
        let mut other = r.clone();
        other[0x0C..0x10].copy_from_slice(b"BOEJ");
        assert_eq!(code_of(&check(&other, &mut p).unwrap_err()).as_deref(), Some("cartridge.wrongGame"));
        assert!(check(&[0u8; 10], &mut p).is_err());
        // Tempête de Glace's code is IE2's too: an unknown dump of it, not another game.
        other[0x0C..0x10].copy_from_slice(b"BEBF");
        assert_eq!(code_of(&check(&other, &mut p).unwrap_err()).as_deref(), Some("cartridge.unknown"));
        // Inazuma Eleven 1 is recognised too: an unknown dump of it.
        other[0x0C..0x10].copy_from_slice(b"YEEF");
        assert_eq!(code_of(&check(&other, &mut p).unwrap_err()).as_deref(), Some("cartridge.unknown"));
    }

    #[test]
    fn versions() {
        assert_eq!(version_of("BEBF").map(|v| (v.stem, v.id)), Some(("ie2blizzard", "ice")));
        assert_eq!(version_of("BEEF").map(|v| file(v)).as_deref(), Some("ie2firestorm.nds"));
        assert!(version_of("BOEJ").is_none());
        // Every known dump belongs to a version; each version has its own files.
        assert!(KNOWN.iter().all(|k| version_of(k.code).is_some()));
        let stems: std::collections::HashSet<_> = VERSIONS.iter().map(|v| v.stem).collect();
        assert_eq!(stems.len(), VERSIONS.len());
        assert_eq!(VERSIONS[0].code.as_bytes(), GAME_CODE);
        // IE1 is its own game: its own files, executable, and no IE2 version beside it.
        let ie1 = version_of(IE1_CODE).unwrap();
        assert_eq!((file(ie1).as_str(), ie1.game), ("ie1.nds", "ie1"));
        assert_eq!(same_game(ie1).map(|v| v.code).collect::<Vec<_>>(), ["YEEF"]);
        assert_eq!(same_game(&VERSIONS[1]).map(|v| v.code).collect::<Vec<_>>(), ["BEEF", "BEBF"]);
    }

    #[test]
    fn pak() {
        let r = rom();
        let d = std::env::temp_dir().join(format!("ie-pak-{}", std::process::id()));
        let path = d.join("ie2firestorm.pak");
        let sha = sha1_smol::Sha1::from(&r).digest().to_string();
        write_pak(&r, &sha, &path, &mut |_| {}).unwrap();
        let pak = std::fs::read(&path).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(&pak[0..6], b"NTRPAK");
        assert_eq!(&pak[0x0C..0x10], GAME_CODE);
        assert_eq!(load32(&pak, 0x30), 3);
        // 4 KiB header, then each area aligned: 0x5010 → 0x6000, 0x100 → 0x1000, 0x10 → 0x1000.
        assert_eq!(pak.len(), 0x1000 + 0x6000 + 0x1000 + 0x1000);
        assert_eq!(&pak[0x7000..0x7100], &r[0x8000..0x8100]);
    }

    /// With the real cartridge (on the developer's machine only): the pack is the runtime's.
    /// `IE_TEST_ROM=…/ie2.nds IE_TEST_PAK=…/ie2fr.pak cargo test real_cartridge -- --ignored`
    /// (a Tempête de Glace cartridge too, with its package: `IE_TEST_CODE=BEBF`).
    #[test]
    #[ignore]
    fn real_cartridge() {
        let rom = std::fs::read(std::env::var("IE_TEST_ROM").unwrap()).unwrap();
        let c = check(&rom, &mut |_| {}).unwrap();
        assert_eq!(c.code, std::env::var("IE_TEST_CODE").unwrap_or_else(|_| "BEEF".into()));
        let out = std::env::temp_dir().join("ie-real.pak");
        write_pak(&rom, &c.sha1, &out, &mut |_| {}).unwrap();
        let same = std::fs::read(&out).unwrap() == std::fs::read(std::env::var("IE_TEST_PAK").unwrap()).unwrap();
        std::fs::remove_file(&out).unwrap();
        assert!(same, "the pack differs from the runtime's");
    }
}
