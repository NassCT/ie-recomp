//! Côté Rust du launcher (feuille de route 2.3.e-4) : lit les fichiers du jeu installé
//! (sauvegardes, captures, mods ; ensuite la cartouche) et lance le jeu.

pub mod backups;
pub mod cartridge;
pub mod game;
pub mod migrate;
pub mod mods;
pub mod paths;
pub mod prepare;
pub mod saves;
pub mod settings;
pub mod shots;
pub mod updates;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager};

/// Pour l'exemple `save_info` et les tests.
pub fn list_saves_in(dir: &std::path::Path) -> Vec<saves::SaveFile> {
    saves::list(dir)
}

/// Les dossiers du joueur (paths.rs, fiche 0005).
fn dirs() -> paths::Paths {
    paths::Paths::system()
}

/// Le dossier des données du joueur : réglages, sauvegardes, mods.
fn root() -> PathBuf {
    dirs().data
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

/// Lance le jeu avec la sauvegarde choisie (aucune : une nouvelle partie) ; renvoie la sauvegarde
/// utilisée. Envoie `game-exited` à l'interface quand il se ferme.
#[tauri::command]
fn play(app: tauri::AppHandle, save: Option<String>) -> Result<String, String> {
    let d = dirs();
    let root = d.data.clone();
    let exe = game::exe(&d.game());
    if !exe.is_file() {
        return Err(format!("le jeu est introuvable : {}", exe.display()));
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("le jeu est déjà lancé".into());
    }
    // Une copie de sécurité avant la partie (fiche 0005) ; un échec n'empêche pas de jouer.
    let conf = settings::load(&d.data).backups;
    if let (true, Some(save)) = (conf.enabled, &save) {
        let copies = d.data.join("copies");
        if let Err(e) = backups::backup_save(&copies, &d.saves(), save) {
            eprintln!("[copies] {e}");
        }
        if conf.states {
            let _ = backups::backup_states(&copies, &d.data.join("savestates"));
        }
        backups::recycle(&copies, &conf);
    }
    let chosen = match &save {
        Some(s) => game::choose_save(&root, s).map(|()| s.clone()),
        None => game::new_save(&root),
    };
    let started = chosen.and_then(|name| {
        std::process::Command::new(&exe)
            .current_dir(d.game())
            .env("NTR_DATA_DIR", &d.data)
            .env("NTR_SHOTS_DIR", &d.shots)
            .spawn().map(|c| (c, name)).map_err(|e| format!("impossible de lancer {} : {e}", exe.display()))
    });
    let (mut child, name) = match started {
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
    Ok(name)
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
    shots::list(&dirs().shots)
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

/// Les réglages des copies de sécurité et la place qu'elles prennent.
#[tauri::command]
fn backup_settings() -> (backups::Settings, backups::Usage) {
    let d = dirs();
    let conf = settings::load(&d.data).backups;
    (conf, backups::usage(&d.data.join("copies"), &conf))
}

/// Change les réglages des copies de sécurité ; recycle tout de suite si la place a baissé.
#[tauri::command]
fn set_backup_settings(conf: backups::Settings) -> Result<backups::Usage, String> {
    let d = dirs();
    if conf.max_mb != 0 && !(50..=1024).contains(&conf.max_mb) {
        return Err("la place des copies va de 50 Mo à 1 Go, ou illimitée".into());
    }
    let mut s = settings::load(&d.data);
    s.backups = conf;
    settings::save(&d.data, &s)?;
    let copies = d.data.join("copies");
    backups::recycle(&copies, &conf);
    Ok(backups::usage(&copies, &conf))
}

/// Les copies de sécurité d'une sauvegarde, la plus récente d'abord.
#[tauri::command]
fn list_backups(save: String) -> Vec<backups::Copy> {
    backups::list(&dirs().data.join("copies"), &save)
}

/// Remet une copie de sécurité (la sauvegarde actuelle est d'abord copiée).
#[tauri::command]
fn restore_backup(id: String) -> Result<String, String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("ferme le jeu avant de remettre une copie".into());
    }
    let d = dirs();
    backups::restore(&d.data.join("copies"), &d.saves(), &id)
}

/// Les dossiers du joueur, pour Paramètres > Dossiers.
#[derive(serde::Serialize)]
struct Folders {
    data: String,
    shots: String,
    game: String,
}

#[tauri::command]
fn folders() -> Folders {
    let d = dirs();
    Folders { data: d.data.display().to_string(), shots: d.shots.display().to_string(), game: d.local.display().to_string() }
}

/// Reprend les sauvegardes, mods, captures et réglages d'une ancienne installation.
#[tauri::command]
fn import_install(path: String) -> Result<migrate::Report, String> {
    migrate::import(&dirs(), std::path::Path::new(&path))
}

// ---------- préparer le jeu (prepare.rs) ----------

/// Une préparation est en cours ; la demande d'arrêt.
static PREPARING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);

/// Où en est le jeu : `noSdk`, `needsCartridge`, `needsBuild` ou `ready`.
#[tauri::command]
fn readiness() -> prepare::Readiness {
    prepare::readiness(&dirs(), prepare::Sdk::open(prepare::sdk_dir(&dirs())).as_ref())
}

/// Le résultat d'une préparation, envoyé avec `prepare-done`.
#[derive(serde::Serialize, Clone)]
struct Done {
    ok: bool,
    error: Option<String>,
}

/// Prépare le jeu (cartouche donnée par le joueur, ou la copie déjà faite). Envoie
/// `prepare-step` à chaque étape, puis `prepare-done`.
#[tauri::command]
fn prepare_game(app: tauri::AppHandle, cartridge: Option<String>) -> Result<(), String> {
    if RUNNING.load(Ordering::SeqCst) {
        return Err("ferme le jeu avant de le préparer".into());
    }
    let sdk = prepare::Sdk::open(prepare::sdk_dir(&dirs())).ok_or("le kit du jeu manque à côté du launcher : retélécharge le launcher")?;
    if PREPARING.swap(true, Ordering::SeqCst) {
        return Err("la préparation est déjà en cours".into());
    }
    CANCEL.store(false, Ordering::SeqCst);
    std::thread::spawn(move || {
        let emitter = app.clone();
        let report = move |s: prepare::Step| {
            let _ = emitter.emit("prepare-step", s);
        };
        let from = cartridge.map(PathBuf::from);
        let result = prepare::prepare(&dirs(), &sdk, from.as_deref(), &report, &CANCEL);
        PREPARING.store(false, Ordering::SeqCst);
        let _ = app.emit("prepare-done", Done { ok: result.is_ok(), error: result.err() });
    });
    Ok(())
}

/// Arrête la préparation au prochain fichier.
#[tauri::command]
fn cancel_prepare() {
    CANCEL.store(true, Ordering::SeqCst);
}

// ---------- mises à jour (updates.rs) ----------

/// Une version installée et la dernière publiée.
#[derive(serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Versions {
    current: Option<String>,
    latest: Option<String>,
    notes: Option<String>,
    date: Option<String>,
}

#[derive(serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct UpdateStatus {
    token: bool,
    launcher: Versions,
    kit: Versions,
    error: Option<String>,
}

/// Les versions installées et, avec un jeton, les dernières publiées (une demande à GitHub par dépôt).
#[tauri::command]
async fn update_status() -> UpdateStatus {
    tauri::async_runtime::spawn_blocking(|| {
        let d = dirs();
        let mut st = UpdateStatus::default();
        st.launcher.current = Some(env!("CARGO_PKG_VERSION").to_string());
        st.kit.current = prepare::Sdk::open(prepare::sdk_dir(&d)).map(|s| s.version);
        let Some(token) = updates::token() else { return st };
        st.token = true;
        let fill = |v: &mut Versions, repo: &str| -> Result<(), String> {
            if let Some(r) = updates::latest(&token, repo)? {
                v.latest = r.version().map(|x| x.to_string());
                v.notes = r.body.clone();
                v.date = r.published_at.clone();
            }
            Ok(())
        };
        if let Err(e) = fill(&mut st.kit, updates::KIT_REPO).and_then(|()| fill(&mut st.launcher, updates::LAUNCHER_REPO)) {
            st.error = Some(e);
        }
        st
    })
    .await
    .unwrap_or_default()
}

/// Vérifie le jeton auprès de GitHub (il doit ouvrir le dépôt du jeu), puis le range.
#[tauri::command]
async fn set_token(token: String) -> Result<(), String> {
    let token = token.trim().to_string();
    if !updates::looks_like_token(&token) {
        return Err("ce n'est pas un jeton GitHub (il commence par github_pat_)".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        updates::latest(&token, updates::KIT_REPO)?;
        updates::store_token(&token)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn forget_token() -> Result<(), String> {
    updates::forget_token()
}

/// Une mise à jour est en cours.
static UPDATING: AtomicBool = AtomicBool::new(false);

#[derive(serde::Serialize, Clone)]
struct UpdateDone {
    target: &'static str,
    ok: bool,
    version: Option<String>,
    error: Option<String>,
}

/// Met à jour le kit (`kit`) ou le launcher (`launcher`). Envoie `update-step` puis `update-done`.
/// Le launcher mis à jour redémarre de lui-même.
#[tauri::command]
fn update(app: tauri::AppHandle, target: String) -> Result<(), String> {
    let target: &'static str = match target.as_str() {
        "kit" => "kit",
        "launcher" => "launcher",
        _ => return Err(format!("mise à jour inconnue : {target}")),
    };
    if RUNNING.load(Ordering::SeqCst) || PREPARING.load(Ordering::SeqCst) {
        return Err("ferme le jeu et attends la fin de la préparation".into());
    }
    let token = updates::token().ok_or("il faut d'abord coller ton jeton GitHub")?;
    if UPDATING.swap(true, Ordering::SeqCst) {
        return Err("une mise à jour est déjà en cours".into());
    }
    std::thread::spawn(move || {
        let emitter = app.clone();
        let report = move |s: updates::Step| {
            let _ = emitter.emit("update-step", s);
        };
        let d = dirs();
        let result = if target == "kit" { updates::update_kit(&d, &token, &report) } else { updates::update_launcher(&d, &token, &report) };
        UPDATING.store(false, Ordering::SeqCst);
        let ok = result.is_ok();
        let (version, error) = match result {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(e)),
        };
        let _ = app.emit("update-done", UpdateDone { target, ok, version, error });
        if ok && target == "launcher" {
            std::thread::sleep(std::time::Duration::from_millis(800));
            app.restart();
        }
    });
    Ok(())
}

/// Ouvre un dossier du jeu dans l'explorateur : `screenshots` ou `saves`.
#[tauri::command]
fn open_folder(name: String) -> Result<(), String> {
    match name.as_str() {
        "screenshots" => shots::open_folder(&dirs().shots),
        "saves" | "mods" | "copies" | "logs" => shots::open_folder(&root().join(name)),
        "donnees" => shots::open_folder(&dirs().data),
        "jeu" => shots::open_folder(&dirs().local),
        _ => Err(format!("dossier inconnu : {name}")),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            updates::cleanup_old_exe();
            // L'interface peut afficher les captures du jeu (et seulement elles) par le protocole asset:.
            let _ = app.asset_protocol_scope().allow_directory(dirs().shots, false);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![version, list_saves, current_save, play, list_shots, open_folder, list_mods, set_mod_enabled, import_save, duplicate_save, rename_save, export_save, delete_save, install_mod, uninstall_mod, backup_settings, set_backup_settings, list_backups, restore_backup, import_install, folders, readiness, prepare_game, cancel_prepare, update_status, set_token, forget_token, update])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer le launcher");
}
