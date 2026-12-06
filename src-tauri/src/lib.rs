//! Côté Rust du launcher (feuille de route 2.3.e-4) : lit les fichiers du jeu installé
//! (sauvegardes pour l'instant ; ensuite la cartouche, les mods, les captures) et lance le jeu.

pub mod game;
pub mod saves;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

/// Pour l'exemple `save_info` et les tests.
pub fn list_saves_in(dir: &std::path::Path) -> Vec<saves::SaveFile> {
    saves::list(dir)
}

/// Le dossier du jeu : `IE2_ROOT` s'il est défini (développement), sinon le dossier du launcher.
fn root() -> PathBuf {
    if let Some(dir) = std::env::var_os("IE2_ROOT") {
        return PathBuf::from(dir);
    }
    std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default()
}

/// Le jeu tourne (lancé par ce launcher).
static RUNNING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Les sauvegardes du dossier `saves/` du jeu, la plus récente d'abord.
#[tauri::command]
fn list_saves() -> Vec<saves::SaveFile> {
    saves::list(&root().join("saves"))
}

/// La sauvegarde que le jeu utilisera (`[game] save` de `ie2.ini`).
#[tauri::command]
fn current_save() -> Option<String> {
    game::current_save(&root())
}

/// Lance le jeu avec la sauvegarde choisie. Envoie `game-exited` à l'interface quand il se ferme.
#[tauri::command]
fn play(app: tauri::AppHandle, save: String) -> Result<(), String> {
    let root = root();
    let exe = game::exe(&root);
    if !exe.is_file() {
        return Err(format!("le jeu est introuvable : {}", exe.display()));
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("le jeu est déjà lancé".into());
    }
    let started = game::choose_save(&root, &save).and_then(|()| {
        std::process::Command::new(&exe).current_dir(&root).spawn().map_err(|e| format!("impossible de lancer {} : {e}", exe.display()))
    });
    let mut child = match started {
        Ok(c) => c,
        Err(e) => {
            RUNNING.store(false, Ordering::SeqCst);
            return Err(e);
        }
    };
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        RUNNING.store(false, Ordering::SeqCst);
        let _ = app.emit("game-exited", code);
    });
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![version, list_saves, current_save, play])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer le launcher");
}
