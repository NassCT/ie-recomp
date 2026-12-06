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
    /// Le nom donné par le joueur et le numéro de copie (à côté, dans `<nom>-<n>.nom.json`).
    #[serde(flatten)]
    pub label: Label,
    #[serde(flatten)]
    pub summary: Summary,
}

/// Comment la sauvegarde s'appelle à l'écran. Sans nom, le launcher affiche « JOUEUR · Chapitre N » ;
/// `copy` ajoute « (Copie) », « (Copie 2) »… Rangé à côté du .sav, jamais dedans : le jeu écrase
/// le .sav à chaque enregistrement et sa somme de contrôle doit rester juste.
#[derive(Debug, Default, Clone, PartialEq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<u32>,
}

fn label_of(path: &Path) -> std::path::PathBuf {
    path.with_extension("nom.json")
}

fn read_label(path: &Path) -> Label {
    std::fs::read_to_string(label_of(path)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn write_label(path: &Path, l: &Label) -> Result<(), String> {
    let file = label_of(path);
    if *l == Label::default() {
        let _ = std::fs::remove_file(&file);
        return Ok(());
    }
    std::fs::write(&file, serde_json::to_string_pretty(l).unwrap()).map_err(|e| format!("écriture du nom impossible : {e}"))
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
            Some(SaveFile { id: e.file_name().to_string_lossy().into_owned(), modified, label: read_label(&e.path()), summary })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

// ---------- gérer les fichiers : mêmes règles que l'ancien launcher (launcher/saves.cpp) ----------
// Chaque sauvegarde s'appelle « <nom>-<n>.sav » : le nom en minuscules ASCII (lettres et chiffres),
// n le premier numéro libre. Ses succès sont dans « <nom>-<n>.achievements.json », à côté : ils
// suivent la sauvegarde quand elle est copiée. Une sauvegarde supprimée va dans saves/supprimees/
// (on peut la remettre à la main) : rien n'est effacé pour de bon.

/// Le nom de fichier tiré d'un nom (« Mark » → « mark »), vide s'il ne reste rien.
pub fn file_name_for(name: &str) -> String {
    name.chars()
        .filter_map(|c| {
            let c = match c {
                'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
                'ç' | 'Ç' => 'c',
                'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
                'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
                'ñ' | 'Ñ' => 'n',
                'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => 'o',
                'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
                'ý' | 'ÿ' | 'Ý' => 'y',
                c => c,
            };
            c.is_ascii_alphanumeric().then(|| c.to_ascii_lowercase())
        })
        .collect()
}

/// « mark-2 » → « mark » ; un nom sans numéro reste tel quel.
fn base_of(stem: &str) -> &str {
    match stem.rsplit_once('-') {
        Some((b, n)) if !b.is_empty() && !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) => b,
        _ => stem,
    }
}

/// « <base>-<n>.sav » avec le premier n libre dans le dossier.
pub fn free_name(dir: &Path, base: &str) -> String {
    let base = if base.is_empty() { "save" } else { base };
    (1..).map(|n| format!("{base}-{n}.sav")).find(|f| !dir.join(f).exists()).unwrap()
}

fn achievements_of(path: &Path) -> std::path::PathBuf {
    path.with_extension("achievements.json")
}

/// Un nom de fichier de saves/ (pas de chemin, pas de « .. »).
fn checked(dir: &Path, id: &str) -> Result<std::path::PathBuf, String> {
    let path = dir.join(id);
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") || !path.is_file() {
        return Err(format!("« {id} » n'est pas une sauvegarde du dossier saves/"));
    }
    Ok(path)
}

/// Copie une sauvegarde (et ses succès) sous un nouveau nom libre ; renvoie ce nom.
fn copy_in(dir: &Path, from: &Path, base: &str) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = free_name(dir, base);
    let to = dir.join(&name);
    std::fs::copy(from, &to).map_err(|e| format!("copie impossible : {e}"))?;
    let ach = achievements_of(from);
    if ach.is_file() {
        let _ = std::fs::copy(&ach, achievements_of(&to));
    }
    Ok(name)
}

/// Importe une sauvegarde d'IE2 choisie par le joueur ; refuse un autre fichier.
pub fn import(dir: &Path, from: &Path) -> Result<String, String> {
    let data = std::fs::read(from).map_err(|e| format!("lecture de {} impossible : {e}", from.display()))?;
    let s = read(&data);
    if !s.valid {
        return Err("ce fichier n'est pas une sauvegarde d'Inazuma Eleven 2".into());
    }
    let stem = from.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let base = Some(file_name_for(&s.player)).filter(|b| !b.is_empty()).unwrap_or_else(|| file_name_for(base_of(&stem)));
    copy_in(dir, from, &base)
}

/// Une copie de la sauvegarde, sous le premier numéro libre (« mark-1 » → « mark-2 »).
/// Elle garde le nom de l'originale avec le premier numéro de copie libre parmi les sauvegardes
/// du même nom : la copie d'une copie devient « (Copie 2) », pas « (Copie) (Copie) ».
pub fn duplicate(dir: &Path, id: &str) -> Result<String, String> {
    let from = checked(dir, id)?;
    let stem = from.file_stem().unwrap().to_string_lossy().into_owned();
    let label = read_label(&from);
    // Sans nom donné, ce sont les sauvegardes du même joueur qui comptent.
    let key = |f: &SaveFile| match &f.label.name {
        Some(n) => format!("nom:{n}"),
        None => format!("joueur:{}", f.summary.player),
    };
    let all = list(dir);
    let mine = all.iter().find(|f| f.id == id).map(key).unwrap_or_default();
    let used: Vec<u32> = all.iter().filter(|f| key(f) == mine).filter_map(|f| f.label.copy).collect();
    let copy = (1..).find(|n| !used.contains(n)).unwrap();
    let name = copy_in(dir, &from, &file_name_for(base_of(&stem)))?;
    write_label(&dir.join(&name), &Label { name: label.name, copy: Some(copy) })?;
    Ok(name)
}

/// Donne un nom à la sauvegarde ; un nom vide remet le nom de départ. Ce n'est plus une « copie ».
pub fn rename(dir: &Path, id: &str, name: &str) -> Result<(), String> {
    let path = checked(dir, id)?;
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    write_label(&path, &Label { name: (!name.is_empty()).then_some(name), copy: None })
}

/// Copie la sauvegarde là où le joueur l'a choisi.
pub fn export(dir: &Path, id: &str, to: &Path) -> Result<(), String> {
    let from = checked(dir, id)?;
    std::fs::copy(&from, to).map(|_| ()).map_err(|e| format!("copie vers {} impossible : {e}", to.display()))
}

/// Met la sauvegarde (et ses succès) de côté dans saves/supprimees/.
pub fn remove(dir: &Path, id: &str) -> Result<(), String> {
    let from = checked(dir, id)?;
    let bin = dir.join("supprimees");
    std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    let stem = from.file_stem().unwrap().to_string_lossy().into_owned();
    let name = (0..).map(|n| if n == 0 { format!("{stem}.sav") } else { format!("{stem}.{n}.sav") }).find(|f| !bin.join(f).exists()).unwrap();
    let to = bin.join(&name);
    std::fs::rename(&from, &to).map_err(|e| format!("impossible de supprimer {id} : {e}"))?;
    for side in [achievements_of(&from), label_of(&from)] {
        if side.is_file() {
            let ext = side.file_name().unwrap().to_string_lossy().split_once('.').map(|(_, x)| x.to_string()).unwrap();
            let _ = std::fs::rename(&side, to.with_extension(ext));
        }
    }
    Ok(())
}

/// Une sauvegarde d'IE2 fabriquée, pour les tests des autres modules.
#[cfg(test)]
pub fn tests_save() -> Vec<u8> {
    tests::save(Some(4), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une sauvegarde fabriquée par le test : seulement le format, comme `test_ie2_save_info.py`.
    pub(crate) fn save(chapter: Option<u8>, good_crc: bool) -> Vec<u8> {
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

    #[test]
    fn noms() {
        assert_eq!(file_name_for("Mark Évans"), "markevans");
        assert_eq!(file_name_for("ナ"), "");
        assert_eq!(base_of("mark-12"), "mark");
        assert_eq!(base_of("ma-rk"), "ma-rk");
        assert_eq!(base_of("blizzard"), "blizzard");
    }

    #[test]
    fn importer_dupliquer_exporter_supprimer() {
        let root = std::env::temp_dir().join(format!("ie2-gerer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("saves");
        std::fs::create_dir_all(&dir).unwrap();
        let src = root.join("Ma Partie.sav");
        std::fs::write(&src, save(Some(4), true)).unwrap();
        std::fs::write(root.join("Ma Partie.achievements.json"), b"{}").unwrap();
        std::fs::write(root.join("autre.sav"), b"pas une sauvegarde").unwrap();

        // Le nom vient du joueur (« MARK ») ; les succès suivent.
        assert_eq!(import(&dir, &src).unwrap(), "mark-1.sav");
        assert!(dir.join("mark-1.achievements.json").is_file());
        assert!(import(&dir, &root.join("autre.sav")).is_err());

        assert_eq!(duplicate(&dir, "mark-1.sav").unwrap(), "mark-2.sav");
        assert!(duplicate(&dir, "../Ma Partie.sav").is_err());

        export(&dir, "mark-2.sav", &root.join("copie.sav")).unwrap();
        assert_eq!(std::fs::read(root.join("copie.sav")).unwrap(), save(Some(4), true));

        // Noms : la copie d'une copie prend le numéro suivant ; renommer en fait une sauvegarde à part.
        assert_eq!(read_label(&dir.join("mark-2.sav")), Label { name: None, copy: Some(1) });
        assert_eq!(duplicate(&dir, "mark-2.sav").unwrap(), "mark-3.sav");
        assert_eq!(read_label(&dir.join("mark-3.sav")).copy, Some(2));
        rename(&dir, "mark-3.sav", "  Avant la finale ").unwrap();
        assert_eq!(read_label(&dir.join("mark-3.sav")), Label { name: Some("Avant la finale".into()), copy: None });
        duplicate(&dir, "mark-3.sav").unwrap();
        assert_eq!(read_label(&dir.join("mark-4.sav")), Label { name: Some("Avant la finale".into()), copy: Some(1) });
        rename(&dir, "mark-4.sav", "").unwrap();
        assert!(!dir.join("mark-4.nom.json").exists());
        remove(&dir, "mark-3.sav").unwrap();
        assert!(dir.join("supprimees/mark-3.nom.json").is_file());
        remove(&dir, "mark-4.sav").unwrap();

        remove(&dir, "mark-1.sav").unwrap();
        remove(&dir, "mark-2.sav").unwrap();
        duplicate(&dir, "mark-2.sav").unwrap_err();
        let kept: Vec<String> = std::fs::read_dir(dir.join("supprimees")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        let ids: Vec<String> = list(&dir).into_iter().map(|s| s.id).collect();
        std::fs::remove_dir_all(&root).unwrap();
        assert!(ids.is_empty());
        assert_eq!(kept.len(), 10); // mark-1 à mark-4 avec leurs succès, et les noms de mark-2 et mark-3
    }
}
