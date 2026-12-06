//! Côté Rust du launcher (feuille de route 2.3.e-4) : lit les fichiers du jeu installé
//! (sauvegardes, captures, mods ; ensuite la cartouche) et lance le jeu.

pub mod game;
pub mod mods;
pub mod saves;
pub mod shots;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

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

/// Importe une sauvegarde choisie par le joueur ; renvoie son nom dans saves/.
#[tauri::command]
fn import_save(path: String) -> Result<String, String> {
    saves::import(&root().join("saves"), std::path::Path::new(&path))
}

/// Copie une sauvegarde sous un nouveau nom ; renvoie ce nom.
#[tauri::command]
fn duplicate_save(id: String) -> Result<String, String> {
    saves::duplicate(&root().join("saves"), &id)
}

/// Donne un nom à une sauvegarde (vide : le nom de départ).
#[tauri::command]
fn rename_save(id: String, name: String) -> Result<(), String> {
    saves::rename(&root().join("saves"), &id, &name)
}

/// Copie une sauvegarde là où le joueur l'a choisi.
#[tauri::command]
fn export_save(id: String, path: String) -> Result<(), String> {
    saves::export(&root().join("saves"), &id, std::path::Path::new(&path))
}

/// Met une sauvegarde de côté (saves/supprimees/). Pas pendant que le jeu tourne : il l'utilise peut-être.
#[tauri::command]
fn delete_save(id: String) -> Result<(), String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("ferme le jeu avant de supprimer une sauvegarde".into());
    }
    saves::remove(&root().join("saves"), &id)
}

/// Les captures du dossier `screenshots/` du jeu, la plus récente d'abord.
#[tauri::command]
fn list_shots() -> Vec<shots::ShotFile> {
    shots::list(&root().join("screenshots"))
}

/// Les mods du dossier `mods/` du jeu, les activés d'abord.
#[tauri::command]
fn list_mods() -> Vec<mods::ModInfo> {
    mods::list(&root())
}

/// Active ou désactive un mod (liste `[mods] enabled` de `ie2.ini`).
#[tauri::command]
fn set_mod_enabled(id: String, on: bool) -> Result<(), String> {
    mods::set_enabled(&root(), &id, on)
}

/// Installe un mod (dossier ou .zip) en le copiant dans `mods/`.
#[tauri::command]
fn install_mod(path: String) -> Result<mods::Installed, String> {
    mods::install(&root(), std::path::Path::new(&path))
}

/// Désinstalle un mod (mis de côté dans `mods/.supprimes/`).
#[tauri::command]
fn uninstall_mod(id: String) -> Result<(), String> {
    mods::uninstall(&root(), &id)
}

/// Ouvre un dossier du jeu dans l'explorateur : `screenshots` ou `saves`.
#[tauri::command]
fn open_folder(name: String) -> Result<(), String> {
    match name.as_str() {
        "screenshots" | "saves" | "mods" => shots::open_folder(&root().join(name)),
        _ => Err(format!("dossier inconnu : {name}")),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // L'interface peut afficher les captures du jeu (et seulement elles) par le protocole asset:.
            let _ = app.asset_protocol_scope().allow_directory(root().join("screenshots"), false);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![version, list_saves, current_save, play, list_shots, open_folder, list_mods, set_mod_enabled, import_save, duplicate_save, rename_save, export_save, delete_save, install_mod, uninstall_mod])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer le launcher");
}
