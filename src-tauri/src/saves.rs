//! Les sauvegardes d'IE2 : le même résumé que le port C++ (`runtime/src/savedata.cpp`,
//! `read_ie2`), lu directement par le launcher (feuille de route 2.3.e-4).
//!
//! Format (aucune donnée du jeu ici, seulement la place des champs) :
//!   0x00  CRC32 des octets 4..0x3F, puis « INAZUMA2_ » et le code du jeu
//!   0x40  CRC32 des octets 0x44..0xBF, puis à 0x50 : temps de jeu en images (u32),
//!         chapitre, niveau, ?, effectif ; nom du joueur à 0x5C (Shift-JIS), équipe à 0x74
//! Chapitre : 1 à 10 tels quels ; au-delà, l'histoire est finie (le jeu montre 10 et un éclair).

use serde::Serialize;
use std::path::Path;

pub const SAVE_SIZE: usize = 0x10000;

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// Une sauvegarde d'IE2.
    pub valid: bool,
    /// Valide, mais la partie n'a jamais été enregistrée.
    pub empty: bool,
    /// Valide, mais illisible (somme de contrôle fausse).
    pub unknown: bool,
    pub play_frames: u32,
    pub chapter: u8,
    pub finished: bool,
    pub level: u8,
    pub members: u8,
    pub player: String,
    pub team: String,
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = (c >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(c & 1));
        }
    }
    !c
}

fn u32le(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

/// Les noms du jeu sont en Shift-JIS ; les lettres et chiffres pleine largeur deviennent ASCII.
fn from_sjis(raw: &[u8]) -> String {
    let len = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let (text, _, _) = encoding_rs::SHIFT_JIS.decode(&raw[..len]);
    text.chars()
        .map(|c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            '\u{3000}' => ' ',
            c => c,
        })
        .collect::<String>()
        .trim()
        .to_string()
}

pub fn read(data: &[u8]) -> Summary {
    let mut s = Summary { empty: true, ..Default::default() };
    if data.len() < SAVE_SIZE || &data[4..13] != b"INAZUMA2_" {
        return s;
    }
    s.valid = true;
    let block = &data[0x40..0xC0];
    if block.iter().all(|&b| b == 0xFF) {
        return s; // jamais enregistrée
    }
    if u32le(block, 0) != crc32(&block[4..]) {
        s.unknown = true;
        return s;
    }
    s.empty = false;
    s.play_frames = u32le(data, 0x50);
    s.chapter = data[0x54].min(10);
    s.finished = data[0x54] > 10;
    s.level = data[0x55];
    s.members = data[0x57];
    s.player = from_sjis(&data[0x5C..0x5C + 24]);
    s.team = from_sjis(&data[0x74..0x74 + 16]);
    s
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFile {
    /// Le nom du fichier, qui sert d'identifiant.
    pub id: String,
    /// Date de la dernière modification, en millisecondes depuis 1970.
    pub modified: u64,
    #[serde(flatten)]
    pub summary: Summary,
}

/// Les sauvegardes `.sav` d'un dossier (les fichiers illisibles ou d'un autre jeu sont ignorés).
pub fn list(dir: &Path) -> Vec<SaveFile> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<SaveFile> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("sav")))
        .filter_map(|e| {
            let data = std::fs::read(e.path()).ok()?;
            let summary = read(&data);
            if !summary.valid || summary.empty {
                return None;
            }
            let modified = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
            Some(SaveFile { id: e.file_name().to_string_lossy().into_owned(), modified, summary })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une sauvegarde fabriquée par le test : seulement le format, comme `test_ie2_save_info.py`.
    fn save(chapter: Option<u8>, good_crc: bool) -> Vec<u8> {
        let mut d = vec![0xFFu8; SAVE_SIZE];
        d[4..0x40].fill(0);
        d[4..0x18].copy_from_slice(b"INAZUMA2_12_EU\0\0BEEF");
        let c = crc32(&d[4..0x40]);
        d[0..4].copy_from_slice(&c.to_le_bytes());
        let Some(chapter) = chapter else { return d };
        d[0x40..0xC0].fill(0);
        d[0x50..0x54].copy_from_slice(&266_922u32.to_le_bytes());
        d[0x54..0x58].copy_from_slice(&[chapter, 7, 1, 9]);
        // « MARK » en lettres pleine largeur (Shift-JIS), comme le jeu les écrit.
        d[0x5C..0x64].copy_from_slice(&[0x82, 0x6C, 0x82, 0x60, 0x82, 0x71, 0x82, 0x6A]);
        d[0x74..0x7A].copy_from_slice(b"Raimon");
        let c = crc32(&d[0x44..0xC0]) ^ if good_crc { 0 } else { 1 };
        d[0x40..0x44].copy_from_slice(&c.to_le_bytes());
        d
    }

    #[test]
    fn resume() {
        let s = read(&save(Some(5), true));
        assert!(s.valid && !s.empty && !s.unknown);
        assert_eq!((s.chapter, s.level, s.members, s.play_frames), (5, 7, 9, 266_922));
        assert_eq!((s.player.as_str(), s.team.as_str()), ("MARK", "Raimon"));
        assert!(!s.finished);
    }

    #[test]
    fn histoire_finie() {
        let s = read(&save(Some(11), true));
        assert_eq!((s.chapter, s.finished), (10, true));
        assert_eq!(read(&save(Some(10), true)).finished, false);
    }

    #[test]
    fn jamais_enregistree() {
        let s = read(&save(None, true));
        assert!(s.valid && s.empty);
    }

    #[test]
    fn somme_fausse() {
        let s = read(&save(Some(3), false));
        assert!(s.valid && s.unknown && s.empty);
        assert_eq!(s.chapter, 0);
    }

    #[test]
    fn autre_fichier() {
        assert!(!read(&[0u8; 100]).valid);
        assert!(!read(&vec![0u8; SAVE_SIZE]).valid);
    }

    #[test]
    fn dossier() {
        let dir = std::env::temp_dir().join(format!("ie2-saves-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.sav"), save(Some(3), true)).unwrap();
        std::fs::write(dir.join("vide.sav"), save(None, true)).unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let l = list(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].id.as_str(), l[0].summary.chapter), ("a.sav", 3));
    }
}
