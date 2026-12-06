//! Lancer le jeu (feuille de route 2.3.e-4), comme l'ancien launcher C++ (`launcher/main.cpp`, `play`) :
//! la sauvegarde choisie est écrite dans `ie2.ini` (`[game] save = <fichier de saves/>`, lu par le
//! jeu au démarrage), puis le jeu `ie2` (`ie2.exe` sous Windows) est lancé depuis son dossier.

use std::path::{Path, PathBuf};

pub const STEM: &str = "ie2";

pub fn exe(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) { format!("{STEM}.exe") } else { STEM.to_string() })
}

pub fn ini(root: &Path) -> PathBuf {
    root.join(format!("{STEM}.ini"))
}

/// La valeur de `key` dans la section `[section]` d'un fichier .ini (commentaires `;` ignorés).
pub fn ini_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            inside = l.trim_matches(|c| c == '[' || c == ']').trim() == section;
        } else if inside && !l.starts_with(';') {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

/// Le texte du .ini avec `key = value` dans `[section]` : la ligne est remplacée si elle existe,
/// ajoutée à la fin de la section sinon (et la section créée au besoin). Le reste ne bouge pas.
pub fn ini_set(text: &str, section: &str, key: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let entry = format!("{key} = {value}");
    let start = lines.iter().position(|l| l.trim().trim_matches(|c| c == '[' || c == ']').trim() == section && l.trim().starts_with('['));
    match start {
        Some(s) => {
            let end = lines[s + 1..].iter().position(|l| l.trim().starts_with('[')).map_or(lines.len(), |i| s + 1 + i);
            let found = (s + 1..end).find(|&i| {
                let l = lines[i].trim();
                !l.starts_with(';') && l.split_once('=').is_some_and(|(k, _)| k.trim() == key)
            });
            match found {
                Some(i) => lines[i] = entry,
                None => {
                    // Après la dernière ligne non vide de la section.
                    let mut at = end;
                    while at > s + 1 && lines[at - 1].trim().is_empty() {
                        at -= 1;
                    }
                    lines.insert(at, entry);
                }
            }
        }
        None => {
            if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[{section}]"));
            lines.push(entry);
        }
    }
    let mut out = lines.join(nl);
    out.push_str(nl);
    out
}

/// La sauvegarde que le jeu utilisera (celle de `ie2.ini`), si elle est indiquée.
pub fn current_save(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(ini(root)).ok()?;
    ini_get(&text, "game", "save").filter(|s| !s.is_empty())
}

/// Écrit la sauvegarde choisie dans `ie2.ini`. Le nom doit être un fichier de `saves/`.
pub fn choose_save(root: &Path, save: &str) -> Result<(), String> {
    if save.is_empty() || save.contains(['/', '\\']) || save.contains("..") || !root.join("saves").join(save).is_file() {
        return Err(format!("« {save} » n'est pas une sauvegarde du dossier saves/"));
    }
    let path = ini(root);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::write(&path, ini_set(&text, "game", "save", save)).map_err(|e| format!("écriture de {} impossible : {e}", path.display()))
}

/// Une nouvelle partie : un fichier de `saves/` libre (`ie2.sav`, sinon `ie2-1.sav`…), écrit dans
/// `ie2.ini`. Le jeu commence une partie neuve et l'enregistre là. Un fichier que le jeu a créé
/// sans qu'on ait jamais enregistré (partie quittée tout de suite) est repris, pas multiplié.
pub fn new_save(root: &Path) -> Result<String, String> {
    let dir = root.join("saves");
    let free = |f: &str| match std::fs::read(dir.join(f)) {
        Err(_) => true,
        Ok(data) => {
            let s = crate::saves::read(&data);
            s.valid && s.empty
        }
    };
    let first = format!("{STEM}.sav");
    let name = if free(&first) { first } else { (1..).map(|n| format!("{STEM}-{n}.sav")).find(|f| free(f)).unwrap() };
    let path = ini(root);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    std::fs::write(&path, ini_set(&text, "game", "save", &name)).map_err(|e| format!("écriture de {} impossible : {e}", path.display()))?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "[audio]\nvolume = 100\n\n[game]\n; La sauvegarde du jeu\nsave = ie2.sav\nrewind = true\n\n[mods]\nenabled =\n";

    #[test]
    fn nouvelle_partie() {
        let d = std::env::temp_dir().join(format!("ie-nouvelle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(new_save(&d).unwrap(), "ie2.sav");
        assert_eq!(current_save(&d).as_deref(), Some("ie2.sav"));
        std::fs::create_dir_all(d.join("saves")).unwrap();
        // Une partie jamais enregistrée : le fichier est repris.
        let mut blank = crate::saves::tests_save();
        blank[0x40..0xC0].fill(0xFF);
        std::fs::write(d.join("saves/ie2.sav"), blank).unwrap();
        assert_eq!(new_save(&d).unwrap(), "ie2.sav");
        // Une vraie sauvegarde : on n'y touche pas.
        std::fs::write(d.join("saves/ie2.sav"), crate::saves::tests_save()).unwrap();
        assert_eq!(new_save(&d).unwrap(), "ie2-1.sav");
        assert_eq!(current_save(&d).as_deref(), Some("ie2-1.sav"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn lire() {
        assert_eq!(ini_get(INI, "game", "save").as_deref(), Some("ie2.sav"));
        assert_eq!(ini_get(INI, "audio", "save"), None);
        assert_eq!(ini_get(INI, "mods", "enabled").as_deref(), Some(""));
    }

    #[test]
    fn remplacer() {
        let out = ini_set(INI, "game", "save", "mark-1.sav");
        assert_eq!(out, INI.replace("save = ie2.sav", "save = mark-1.sav"));
    }

    #[test]
    fn ajouter_dans_la_section() {
        let text = "[game]\nrewind = true\n\n[mods]\nenabled =\n";
        assert_eq!(ini_set(text, "game", "save", "a.sav"), "[game]\nrewind = true\nsave = a.sav\n\n[mods]\nenabled =\n");
    }

    #[test]
    fn creer_la_section() {
        assert_eq!(ini_set("", "game", "save", "a.sav"), "[game]\nsave = a.sav\n");
        assert_eq!(ini_set("[audio]\nvolume = 1\n", "game", "save", "a.sav"), "[audio]\nvolume = 1\n\n[game]\nsave = a.sav\n");
    }

    #[test]
    fn garder_les_fins_de_ligne_windows() {
        let out = ini_set("[game]\r\nsave = x.sav\r\n", "game", "save", "y.sav");
        assert_eq!(out, "[game]\r\nsave = y.sav\r\n");
    }

    #[test]
    fn choisir_une_sauvegarde() {
        let root = std::env::temp_dir().join(format!("ie2-game-{}", std::process::id()));
        std::fs::create_dir_all(root.join("saves")).unwrap();
        std::fs::write(root.join("saves").join("mark-1.sav"), b"x").unwrap();
        assert!(choose_save(&root, "../ie2.ini").is_err());
        assert!(choose_save(&root, "absente.sav").is_err());
        choose_save(&root, "mark-1.sav").unwrap();
        assert_eq!(current_save(&root).as_deref(), Some("mark-1.sav"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
