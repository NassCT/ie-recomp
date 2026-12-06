//! Les captures du jeu (feuille de route 2.3.e-4) : les PNG du dossier `screenshots/`, faits avec
//! la touche de capture (F12 par défaut), et les BMP qu'on y met, comme l'ancienne Galerie
//! (`launcher/gallery.cpp`). Leur nom est la date : elles ne sont liées à aucune sauvegarde.

use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotFile {
    /// Le nom du fichier, qui sert d'identifiant.
    pub id: String,
    /// Le chemin complet, pour l'afficher (protocole `asset:` de Tauri).
    pub path: String,
    /// Date de la dernière modification, en millisecondes depuis 1970.
    pub modified: u64,
}

/// Les captures d'un dossier, la plus récente d'abord.
pub fn list(dir: &Path) -> Vec<ShotFile> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<ShotFile> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("png") || x.eq_ignore_ascii_case("bmp")))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
            Some(ShotFile { id: e.file_name().to_string_lossy().into_owned(), path: e.path().to_string_lossy().into_owned(), modified })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| b.id.cmp(&a.id)));
    out
}

/// Ouvre un dossier dans l'explorateur du système (créé s'il n'existe pas encore).
pub fn open_folder(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("création de {} impossible : {e}", dir.display()))?;
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(program).arg(dir).spawn().map(|_| ()).map_err(|e| format!("impossible d'ouvrir {} : {e}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dossier() {
        let dir = std::env::temp_dir().join(format!("ie2-shots-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sous-dossier.png")).unwrap();
        std::fs::write(dir.join("ie2-20261206-101500.png"), b"x").unwrap();
        std::fs::write(dir.join("vieille.BMP"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let mut ids: Vec<String> = list(&dir).into_iter().map(|s| s.id).collect();
        ids.sort();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ids, ["ie2-20261206-101500.png", "vieille.BMP"]);
    }

    #[test]
    fn dossier_absent() {
        assert!(list(Path::new("/nulle/part/ie2")).is_empty());
    }
}
