//! La cartouche du joueur (feuille de route 2.3.e-6, fiche de décision 0005) : la reconnaître
//! (taille puis SHA-1, comme le runtime), la copier dans `cartouche/`, et en tirer le paquet de
//! données du jeu (`ie2.pak`). Le fichier d'origine n'est jamais modifié.
//!
//! Le paquet est octet pour octet celui du runtime (`runtime/src/setup.cpp`, `write_pak`) et de
//! `tools/ntr/pak.py` : un en-tête « NTRPAK », puis les zones de la cartouche que le jeu lit,
//! alignées sur 4 Kio.

use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Les cartouches reconnues (`config/ie2fr/dumps.json` du dépôt du jeu ; à garder en accord).
pub struct Known {
    pub sha1: &'static str,
    pub size: u64,
    pub variant: &'static str,
    pub region: &'static str,
    pub supported: bool,
}

pub const KNOWN: &[Known] = &[Known {
    sha1: "233487cc3526194a40cc0f83e6b69b771c48eb31",
    size: 268_435_456,
    variant: "retail",
    region: "EUR-FR",
    supported: true,
}];

/// Le code du jeu dans l'en-tête de la cartouche (IE2 Tempête de Feu).
pub const GAME_CODE: &[u8; 4] = b"BEEF";
pub const FILE: &str = "ie2.nds";

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    pub sha1: String,
    pub region: String,
}

fn load32(d: &[u8], at: usize) -> u32 {
    d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).unwrap_or(0)
}

/// Reconnaît la cartouche ; un message clair si ce n'est pas la bonne.
pub fn check(rom: &[u8], progress: &mut dyn FnMut(f64)) -> Result<Checked, String> {
    if rom.len() < 0x4000 {
        return Err("ce fichier n'est pas une cartouche de DS (.nds)".into());
    }
    let code = &rom[0x0C..0x10];
    if code != GAME_CODE {
        let name = String::from_utf8_lossy(&rom[0..12]).trim_end_matches('\0').trim().to_string();
        return Err(format!(
            "ce n'est pas Inazuma Eleven 2 Tempête de Feu (cartouche « {name} », code {})",
            String::from_utf8_lossy(code)
        ));
    }
    let mut sha = sha1_smol::Sha1::new();
    for (i, chunk) in rom.chunks(8 << 20).enumerate() {
        sha.update(chunk);
        progress(((i + 1) * (8 << 20)).min(rom.len()) as f64 / rom.len() as f64);
    }
    let sha1 = sha.digest().to_string();
    match KNOWN.iter().find(|k| k.sha1 == sha1) {
        Some(k) if k.supported => Ok(Checked { sha1, region: k.region.into() }),
        Some(k) => Err(format!("cette cartouche est une version modifiée ({}) qui n'est pas encore prise en charge", k.variant)),
        None => Err(format!(
            "cette cartouche d'IE2 n'est pas reconnue (elle a peut-être été modifiée, ou mal copiée). SHA-1 : {sha1}, attendu : {}",
            KNOWN[0].sha1
        )),
    }
}

/// Copie la cartouche dans `dir/ie2.nds` (par un fichier temporaire). Rien si c'est déjà elle.
pub fn copy_in(dir: &Path, from: &Path, rom: &[u8]) -> Result<PathBuf, String> {
    let to = dir.join(FILE);
    if std::fs::canonicalize(from).ok().is_some_and(|f| std::fs::canonicalize(&to).ok() == Some(f)) {
        return Ok(to);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("création de {} impossible : {e}", dir.display()))?;
    let tmp = to.with_extension("nds.tmp");
    std::fs::write(&tmp, rom).map_err(|e| format!("copie de la cartouche impossible (disque plein ?) : {e}"))?;
    std::fs::rename(&tmp, &to).map_err(|e| format!("copie de la cartouche impossible : {e}"))?;
    Ok(to)
}

const ALIGN: u64 = 0x1000;
const MERGE_GAP: u64 = 0x1000;

fn align_up(v: u64) -> u64 {
    v.div_ceil(ALIGN) * ALIGN
}

/// Les zones que le jeu peut lire, triées et fusionnées (`rom_ranges` du runtime).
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

/// Écrit le paquet de données (par un fichier temporaire).
pub fn write_pak(rom: &[u8], sha1: &str, path: &Path, progress: &mut dyn FnMut(f64)) -> Result<(), String> {
    let ranges = rom_ranges(rom);
    let mut pos = align_up(0x38 + 24 * ranges.len() as u64);
    let mut head = vec![0u8; pos as usize];
    head[0..8].copy_from_slice(b"NTRPAK\0\0");
    head[8..12].copy_from_slice(&1u32.to_le_bytes());
    head[0x0C..0x10].copy_from_slice(&rom[0x0C..0x10]);
    for i in 0..20 {
        head[0x10 + i] = u8::from_str_radix(&sha1[2 * i..2 * i + 2], 16).map_err(|_| "SHA-1 invalide")?;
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
        std::fs::create_dir_all(dir).map_err(|e| format!("création de {} impossible : {e}", dir.display()))?;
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
        return Err(format!("écriture de {} impossible (disque plein ?) : {e}", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une petite « cartouche » : en-tête, ARM9 et deux fichiers dans la FAT.
    fn rom() -> Vec<u8> {
        let mut r = vec![0u8; 0x20000];
        r[0..9].copy_from_slice(b"INAZUMA11");
        r[0x0C..0x10].copy_from_slice(GAME_CODE);
        r[0x20..0x24].copy_from_slice(&0x4000u32.to_le_bytes()); // ARM9 à 0x4000
        r[0x2C..0x30].copy_from_slice(&0x100u32.to_le_bytes()); // de 0x100 octets
        r[0x48..0x4C].copy_from_slice(&0x5000u32.to_le_bytes()); // FAT à 0x5000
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
    fn zones() {
        // En-tête + ARM9 + FAT fusionnés (écart ≤ 4 Kio), puis les deux fichiers.
        assert_eq!(rom_ranges(&rom()), vec![(0, 0x5010), (0x8000, 0x8100), (0x10000, 0x10010)]);
    }

    #[test]
    fn reconnaitre() {
        let r = rom();
        let mut p = |_| {};
        assert!(check(&r, &mut p).unwrap_err().contains("pas reconnue"));
        let mut autre = r.clone();
        autre[0x0C..0x10].copy_from_slice(b"BOEJ");
        assert!(check(&autre, &mut p).unwrap_err().contains("pas Inazuma Eleven 2"));
        assert!(check(&[0u8; 10], &mut p).is_err());
    }

    #[test]
    fn paquet() {
        let r = rom();
        let d = std::env::temp_dir().join(format!("ie-pak-{}", std::process::id()));
        let path = d.join("ie2.pak");
        let sha = sha1_smol::Sha1::from(&r).digest().to_string();
        write_pak(&r, &sha, &path, &mut |_| {}).unwrap();
        let pak = std::fs::read(&path).unwrap();
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(&pak[0..6], b"NTRPAK");
        assert_eq!(&pak[0x0C..0x10], GAME_CODE);
        assert_eq!(load32(&pak, 0x30), 3);
        // En-tête de 4 Kio, puis chaque zone alignée : 0x5010 → 0x6000, 0x100 → 0x1000, 0x10 → 0x1000.
        assert_eq!(pak.len(), 0x1000 + 0x6000 + 0x1000 + 0x1000);
        assert_eq!(&pak[0x7000..0x7100], &r[0x8000..0x8100]);
    }

    /// Avec la vraie cartouche (chez le développeur seulement) : le paquet est celui du runtime.
    /// `IE_TEST_ROM=…/ie2.nds IE_TEST_PAK=…/ie2fr.pak cargo test vraie_cartouche -- --ignored`
    #[test]
    #[ignore]
    fn vraie_cartouche() {
        let rom = std::fs::read(std::env::var("IE_TEST_ROM").unwrap()).unwrap();
        let c = check(&rom, &mut |_| {}).unwrap();
        let out = std::env::temp_dir().join("ie-vraie.pak");
        write_pak(&rom, &c.sha1, &out, &mut |_| {}).unwrap();
        let same = std::fs::read(&out).unwrap() == std::fs::read(std::env::var("IE_TEST_PAK").unwrap()).unwrap();
        std::fs::remove_file(&out).unwrap();
        assert!(same, "le paquet diffère de celui du runtime");
    }
}
