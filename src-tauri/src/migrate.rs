//! Reprendre une ancienne installation (fiche de décision 0005) : le joueur montre le dossier
//! d'une installation où tout était à côté du jeu (l'ancien paquet), et le launcher en copie les
//! sauvegardes, les mods, les captures et les réglages dans les nouveaux dossiers. Rien n'est
//! déplacé ni effacé dans l'ancien dossier, et rien n'est écrasé dans le nouveau : une sauvegarde
//! déjà là (même contenu) n'est pas copiée deux fois.

use crate::{game, mods, paths::Paths, saves};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub saves: usize,
    pub mods: usize,
    pub shots: usize,
    pub settings: bool,
}

/// Le dossier ressemble à une installation : des sauvegardes ou un fichier de réglages.
pub fn looks_like_install(dir: &Path) -> bool {
    dir.join("saves").is_dir() || game::ini(dir).is_file() || dir.join("boej.ini").is_file()
}

pub fn import(to: &Paths, from: &Path) -> Result<Report, String> {
    if !looks_like_install(from) {
        return Err("ce dossier n'est pas une installation du jeu : il n'a ni dossier saves ni ie2.ini".into());
    }
    if from == to.data {
        return Err("c'est déjà le dossier des données".into());
    }
    let mut r = Report::default();

    // Réglages du jeu (touches, affichage, mods activés…) : seulement s'il n'y en a pas encore.
    // Avant les mods, qui écrivent leur liste dans ce fichier.
    let ini = game::ini(&to.data);
    let old = [game::ini(from), from.join("boej.ini")].into_iter().find(|p| p.is_file());
    if let (false, Some(old)) = (ini.is_file(), old) {
        std::fs::create_dir_all(&to.data).map_err(|e| e.to_string())?;
        std::fs::copy(old, &ini).map_err(|e| format!("copie des réglages impossible : {e}"))?;
        r.settings = true;
    }

    // Sauvegardes : celles d'IE2, sauf si une sauvegarde identique est déjà là.
    let dest = to.saves();
    let present: Vec<Vec<u8>> = saves::list(&dest).iter().filter_map(|s| std::fs::read(dest.join(&s.id)).ok()).collect();
    for s in saves::list(&from.join("saves")) {
        let path = from.join("saves").join(&s.id);
        let Ok(data) = std::fs::read(&path) else { continue };
        if present.contains(&data) {
            continue;
        }
        if let Ok(name) = saves::import(&dest, &path) {
            // Le nom donné à la sauvegarde (`.label.json`, `.nom.json` avant).
            let label = [path.with_extension("label.json"), path.with_extension("nom.json")].into_iter().find(|p| p.is_file());
            if let Some(label) = label {
                let _ = std::fs::copy(&label, dest.join(&name).with_extension("label.json"));
            }
            r.saves += 1;
        }
    }

    // Mods : installés comme si le joueur les déposait (les versions plus anciennes sont remplacées).
    for e in std::fs::read_dir(from.join("mods")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if mods::install(&to.data, &e.path()).is_ok() {
            r.mods += 1;
        }
    }

    // Captures : celles qui ne sont pas déjà là.
    for e in std::fs::read_dir(from.join("screenshots")).into_iter().flatten().flatten() {
        let target = to.shots.join(e.file_name());
        if e.path().is_file() && !target.exists() {
            std::fs::create_dir_all(&to.shots).map_err(|e| e.to_string())?;
            if std::fs::copy(e.path(), &target).is_ok() {
                r.shots += 1;
            }
        }
    }

    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_old_install() {
        let d = std::env::temp_dir().join(format!("ie-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let old = d.join("old");
        let new = Paths { data: d.join("AppData"), shots: d.join("Images"), local: d.join("Local"), single: false };
        assert!(import(&new, &old).is_err());

        std::fs::create_dir_all(old.join("saves")).unwrap();
        std::fs::create_dir_all(old.join("screenshots")).unwrap();
        std::fs::create_dir_all(old.join("mods/ecran-large")).unwrap();
        std::fs::write(old.join("mods/ecran-large/mod.ini"), "[mod]\nname = Écran large\n").unwrap();
        std::fs::write(old.join("screenshots/ie2-1.png"), b"png").unwrap();
        std::fs::write(old.join("ie2.ini"), "[game]\nsave = mark-1.sav\n").unwrap();
        std::fs::write(old.join("saves/not-a-save.sav"), b"x").unwrap();
        // Une vraie sauvegarde, prise dans les tests de saves.rs par l'exemple de dossier.
        let save = saves::tests_save();
        std::fs::write(old.join("saves/mark-1.sav"), &save).unwrap();

        let r = import(&new, &old).unwrap();
        assert_eq!(r, Report { saves: 1, mods: 1, shots: 1, settings: true });
        assert!(new.saves().join("mark-1.sav").is_file());
        assert!(new.shots.join("ie2-1.png").is_file());
        assert!(old.join("saves/mark-1.sav").is_file()); // l'ancien dossier ne bouge pas

        // Une deuxième fois : rien n'est copié deux fois, les réglages ne sont pas écrasés.
        let r = import(&new, &old).unwrap();
        assert_eq!((r.saves, r.shots, r.settings), (0, 0, false));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
