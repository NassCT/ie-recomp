//! Côté Rust du launcher (feuille de route 2.3.e-4) : lit les fichiers du jeu installé
//! (sauvegardes pour l'instant ; ensuite la cartouche, les mods, les captures) et lance le jeu.

pub mod saves;

/// Pour l'exemple `save_info` et les tests.
pub fn list_saves_in(dir: &std::path::Path) -> Vec<saves::SaveFile> {
    saves::list(dir)
}

use std::path::PathBuf;

/// Le dossier du jeu : `IE2_ROOT` s'il est défini (développement), sinon le dossier du launcher.
fn root() -> PathBuf {
    if let Some(dir) = std::env::var_os("IE2_ROOT") {
        return PathBuf::from(dir);
    }
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default()
}

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Les sauvegardes du dossier `saves/` du jeu, la plus récente d'abord.
#[tauri::command]
fn list_saves() -> Vec<saves::SaveFile> {
    saves::list(&root().join("saves"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![version, list_saves])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer le launcher");
}
