//! The saves: list, import, copy, rename, delete, edit, backups, quick saves.

use super::*;

/// Read-only, app-private logical storage sizes, off the UI thread.
#[tauri::command]
pub(crate) async fn mobile_storage_snapshot(app: tauri::AppHandle) -> Option<serde_json::Value> {
    #[cfg(target_os = "android")]
    {
        let root = app.path().data_dir().ok()?;
        blocking_or_default(move || {
            // Only a single scan may run at a time; repeatedly opening Settings
            // cannot build up a queue of expensive directory walks.
            static SCAN: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _scan = SCAN.try_lock().ok()?;
            serde_json::to_value(crate::mobile_storage::snapshot(&root).ok()?).ok()
        }).await
    }
    #[cfg(not(target_os = "android"))]
    { let _ = app; None }
}

/// The saves of the version played in the game's `saves/` folder, most recent first.
#[tauri::command]
pub(crate) async fn list_saves() -> Vec<saves::SaveFile> {
    blocking_or_default(|| {
        let v = game::version();
        let mut all = saves::list_for(&root().join("saves"), v.code);
        if v.is_3ds() {
            all.retain(|s| !s.summary.empty); // a game never saved, or a damaged save (list_damaged_saves)
        }
        all
    })
    .await
}

/// Imports a save chosen by the player; returns its name in saves/.
#[tauri::command]
pub(crate) async fn import_save(app: tauri::AppHandle, path: String, force: Option<bool>) -> Result<String, String> {
    #[cfg(target_os = "android")]
    let doc = crate::mobile::read_document(&app, &path, 4 * 1024 * 1024).await?;
    #[cfg(not(target_os = "android"))]
    let _ = app;
    blocking(move || {
        #[cfg(target_os = "android")]
        let from = doc.path();
        #[cfg(not(target_os = "android"))]
        let from = std::path::Path::new(&path);
        let v = game::version();
        let saves_dir = root().join("saves");
        // Held to the end: the game cannot start while its folder is filled. It runs already: beside.
        let reserved = if v.is_3ds() { OPS.reserve_game().ok() } else { None };
        // A save of another version of the same game asks first (« Import anyway »), like Play.
        #[cfg(target_os = "android")]
        let prefs = paths::mobile_storage().map(settings::load).unwrap_or_default();
        #[cfg(not(target_os = "android"))]
        let prefs = settings::load(&root());
        let warn = !force.unwrap_or(false) && prefs.launcher.warn_other_version;
        let id = saves::import_checked(&saves_dir, from, Some(v.code), warn, v.is_3ds() && (reserved.is_none() || prepare_3ds::game_open(&dirs())))?;
        if v.is_3ds() {
            cloud::forget_local(&root(), &id)?; // another save's, deleted from there
        }
        Ok(id)
    })
    .await
}

/// Copies a save under a new name; returns that name.
#[tauri::command]
pub(crate) async fn duplicate_save(id: String) -> Result<String, String> {
    blocking(move || {
        let dir = root().join("saves");
        match save_3ds(&id) {
            Some(v) => saves_3ds::duplicate(&dir, v, &id),
            None => saves::duplicate(&dir, &id),
        }
    })
    .await
}

/// Names a save (empty: the original name).
#[tauri::command]
pub(crate) async fn rename_save(id: String, name: String) -> Result<(), String> {
    blocking(move || {
        let dir = root().join("saves");
        match save_3ds(&id) {
            Some(_) => saves::write_name(&dir.join(&id), &name),
            None => saves::rename(&dir, &id, &name),
        }
    })
    .await
}

/// Copies a save where the player chose.
#[tauri::command]
pub(crate) async fn export_save(app: tauri::AppHandle, id: String, path: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if path.starts_with("content://") {
        let name = if save_3ds(&id).is_some() { "export.dat" } else { "export.sav" };
        let doc = crate::mobile::export_document(&app, name)?;
        let to = doc.path().to_path_buf();
        blocking(move || export_save_to(&id, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, 4 * 1024 * 1024).await;
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    blocking(move || export_save_to(&id, std::path::Path::new(&path))).await
}

fn export_save_to(id: &str, path: &std::path::Path) -> Result<(), String> {
    let saves_dir = root().join("saves");
    if let Some(v) = save_3ds(id) {
        return saves::export_3ds(&saves_dir, v, id, path);
    }
    saves::export(&saves_dir, id, path)
}

/// Sets a save aside (saves/deleted/). Not while the game runs: it may be using it.
#[tauri::command]
pub(crate) async fn delete_save(id: String) -> Result<(), String> {
    blocking(move || {
        let _reserved = OPS.reserve_game().map_err(|e| fail(if e == "game.alreadyRunning" { "saves.closeGameToDelete" } else { e }))?;
        if game::version().is_3ds() && prepare_3ds::game_open(&dirs()) { return Err(fail("saves.closeGameToDelete").into()); }
        cloud::recover_pending_bundle(&root().join("saves"))?;
        if save_3ds(&id).is_some() {
            return saves::remove_3ds(&root().join("saves"), &id);
        }
        saves::remove(&root().join("saves"), &id)
    })
    .await
}

/// The saves set aside in `saves/deleted/` (the version's game), most recent first.
#[tauri::command]
pub(crate) async fn list_deleted_saves() -> Vec<saves::SaveFile> {
    blocking_or_default(|| {
        let v = game::version();
        if v.is_3ds() {
            return saves::list_deleted_3ds(&root().join("saves"), v);
        }
        saves::list_deleted(&root().join("saves"), v.code)
    })
    .await
}

/// Puts a deleted save back in `saves/`; returns its name there.
#[tauri::command]
pub(crate) async fn restore_save(id: String) -> Result<String, String> {
    blocking(move || {
        let v = game::version();
        if v.is_3ds() {
            let reserved = OPS.reserve_game().ok();
            let dir = root().join("saves");
            let last = saves::last_deleted_3ds(&dir, &id);
            let to = saves::restore_3ds(&dir, v, &id, reserved.is_none() || prepare_3ds::game_open(&dirs()))?;
            // The cloud link follows the folder's name: kept only for the save it was made with.
            let from = id.split('/').next().unwrap_or_default();
            if to != from || !last {
                cloud::forget_local(&root(), &to)?;
            }
            if to != from && !saves_3ds::has_save_files(&dir.join(from), v) {
                cloud::forget_local(&root(), from)?;
            }
            return Ok(to);
        }
        saves::restore(&root().join("saves"), &id)
    })
    .await
}

/// The damaged saves of the version played that a copy can bring back (save_repair.rs), by file name.
#[tauri::command]
pub(crate) async fn list_damaged_saves() -> Vec<String> {
    blocking_or_default(|| {
        let (d, v) = (dirs(), game::version());
        if v.is_3ds() {
            return save_repair::list_3ds(&d.saves(), &d.backups(), v);
        }
        save_repair::list(&d.saves(), &d.backups(), v.code)
    })
    .await
}

/// Puts a damaged save back from its best copy. Not while the game runs: it may be using it.
#[tauri::command]
pub(crate) async fn repair_save(id: String) -> Result<(), String> {
    blocking(move || {
        let _reserved = OPS.reserve_game().map_err(fail)?;
        let (d, v) = (dirs(), game::version());
        if v.is_3ds() && prepare_3ds::game_open(&d) { return Err(fail("game.alreadyRunning").into()); }
        cloud::recover_pending_bundle(&d.saves())?;
        if v.is_3ds() {
            let exe = prepare_3ds::clockwork_exe(&d);
            return save_repair::repair_3ds(&d.saves(), &d.backups(), v, &id, |save| save_repair::check_in_engine(&exe, save));
        }
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d));
        let (exe, pak) = (prepare::exe_of(&d, sdk.as_ref(), v), prepare::pak(&d, v));
        save_repair::repair(&d.saves(), &d.backups(), &id, |save| {
            exe.is_file() && save_repair::open_in_game(&exe, &pak, save)
        })
    })
    .await
}

/// The quick saves of the version played (`savestates/`, and per set of mods).
#[tauri::command]
pub(crate) async fn list_states() -> Vec<states::StateFile> {
    blocking_or_default(|| {
        let (d, v) = (dirs(), game::version());
        let exe = prepare::exe_of(&d, prepare::Sdk::open(prepare::sdk_dir(&d)).as_ref(), v);
        states::list_marked(&root().join("savestates"), v, &exe)
    })
    .await
}

/// The quick saves, of every version, that an update of the games makes useless: [DS games, Inazuma Eleven 3].
#[tauri::command]
pub(crate) async fn states_lost_by_update() -> (usize, usize) {
    blocking_or_default(|| {
        let d = dirs();
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d));
        states::lost_by_update(&root().join("savestates"), cartridge::versions(), |v| prepare::exe_of(&d, sdk.as_ref(), v))
    })
    .await
}

/// Deletes a quick save for good. Not while the game runs: it may be writing it.
#[tauri::command]
pub(crate) async fn delete_state(id: String) -> Result<(), String> {
    blocking(move || {
        if game_running() {
            return Err(fail("states.closeGame").into());
        }
        states::delete(&root().join("savestates"), game::version(), &id)
    })
    .await
}

/// The safety copy settings and the space the copies take.
#[tauri::command]
pub(crate) async fn backup_settings() -> (backups::Settings, backups::Usage) {
    tauri::async_runtime::spawn_blocking(|| {
        let d = dirs();
        let conf = settings::load(&d.data).backups;
        (conf, backups::usage(&d.backups(), &conf))
    })
    .await
    .unwrap_or_else(|_| {
        let conf = backups::Settings::default();
        (conf, backups::Usage { bytes: 0, copies: 0, max_mb: conf.max_mb, protected_copies: 0 })
    })
}

/// Changes the safety copy settings; recycles right away if the space was lowered.
#[tauri::command]
pub(crate) async fn set_backup_settings(conf: backups::Settings) -> Result<backups::Usage, String> {
    blocking(move || {
        let d = dirs();
        if conf.max_mb != 0 && !(50..=1024).contains(&conf.max_mb) {
            return Err(fail("backups.sizeRange").into());
        }
        let mut s = settings::load(&d.data);
        s.backups = conf;
        settings::save(&d.data, &s)?;
        let dir = d.backups();
        // Rotation must not race a cloud publication or game safety copy.
        // If another operation holds the lease, defer until the next play.
        if let Ok(_reserved) = OPS.reserve_game() {
            if cloud::check_pending_bundle(&d.saves()).is_ok() { backups::recycle(&dir, &conf); }
        }
        Ok(backups::usage(&dir, &conf))
    })
    .await
}

/// The safety copies of a save, most recent first.
#[tauri::command]
pub(crate) async fn list_backups(save: String) -> Vec<backups::Copy> {
    blocking_or_default(move || backups::list(&dirs().backups(), &save)).await
}

/// The 3DS version whose save `id` is (saves_3ds.rs), when it is the one played.
pub(crate) fn save_3ds(id: &str) -> Option<&'static cartridge::Version> {
    save_3ds_for(&dirs(), game::version(), id)
}

fn save_3ds_for(d: &paths::Paths, v: &'static cartridge::Version, id: &str) -> Option<&'static cartridge::Version> {
    (v.is_3ds() && v.game == "ie3" && saves_3ds::is_id(v, id) && d.saves().join(id).is_dir()).then_some(v)
}

/// The save editor's view of a save (save_edit.rs): money, items, players' levels. `lang` is the
/// interface's language: an IE3 cartridge holds several, its names are read in that one if it can.
#[tauri::command]
pub(crate) async fn save_edit_read(id: String, lang: Option<String>, expected_code: Option<String>) -> Result<save_edit::View, String> {
    blocking(move || {
        let (current, d) = edition_paths(expected_code.as_deref())?;
        if let Some(v) = save_3ds_for(&d, current, &id) {
            // Every European IE3 cartridge shares the checked layout (docs/IE3-SAVE.md of the 3DS engine).
            let dump = cartridge_3ds::resolve_dump(&d, v);
            return save_edit::read_3ds(&d.saves(), &id, v.code, dump.as_deref(), lang.as_deref());
        }
        let mut view = save_edit::read(&d.saves(), &id, &cartridge_file_of(&d, current))?;
        // A save of a region whose layout is not checked is shown, never changed.
        if !save_checked_for(&d, current, &id) {
            view.editable = false;
            view.checked = false;
        }
        Ok(view)
    })
    .await
}

/// The save's version (its game code) and the version shown are both checked by the editor.
pub(crate) fn save_checked(d: &paths::Paths, id: &str) -> bool {
    save_checked_for(d, game::version(), id)
}

fn save_checked_for(d: &paths::Paths, current: &cartridge::Version, id: &str) -> bool {
    if !saves::valid_name(id) {
        return false;
    }
    let code = std::fs::read(d.saves().join(id)).map(|data| saves::read(&data).code).unwrap_or_default();
    current.editor && cartridge::version_of(&code).is_some_and(|v| v.editor)
}

/// Writes the save editor's changes, after a safety copy; returns the copy's id. Not while the
/// game runs: it would write the save again.
#[tauri::command]
pub(crate) async fn save_edit_write(id: String, edit: save_edit::Edit, lang: Option<String>, expected_code: Option<String>) -> Result<Option<String>, String> {
    blocking(move || {
        let (_reserved, current, d) = reserve_edition_paths(expected_code.as_deref())?;
        cloud::recover_pending_bundle(&d.saves())?;
        if let Some(v) = save_3ds_for(&d, current, &id) {
            let dump = cartridge_3ds::resolve_dump(&d, v);
            return save_edit::write_3ds(&d.saves(), &d.backups(), &id, v.code, dump.as_deref(), lang.as_deref(), &edit);
        }
        if !save_checked_for(&d, current, &id) {
            return Err(fail("saveEdit.regionNotChecked").into());
        }
        save_edit::write(&d.saves(), &d.backups(), &id, &cartridge_file_of(&d, current), &edit)
    })
    .await
}

/// Restores a safety copy (the current save is copied first).
#[tauri::command]
pub(crate) async fn restore_backup(id: String, expected_code: Option<String>) -> Result<String, String> {
    blocking(move || {
        let (_reserved, _current, d) = reserve_edition_paths(expected_code.as_deref())?;
        cloud::recover_pending_bundle(&d.saves())?;
        backups::restore(&d.backups(), &d.saves(), &id)
    })
    .await
}

/// The teams received from friends that a save holds (shared_team.rs).
#[tauri::command]
pub(crate) async fn shared_teams(id: String) -> Result<Vec<shared_team::Team>, String> {
    blocking(move || shared_team::list(&save_edit::bytes_of(&dirs().saves(), &id)?)).await
}

/// Writes the team of a save in a file, for a friend.
#[tauri::command]
pub(crate) async fn export_shared_team(app: tauri::AppHandle, id: String, path: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if path.starts_with("content://") {
        let doc = crate::mobile::export_document(&app, "team.ieteam")?;
        let to = doc.path().to_path_buf();
        let source = dirs().saves();
        blocking(move || export_team_to(&source, &id, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, shared_team::FILE_SIZE as u64).await;
    }
    let _ = app;
    blocking(move || export_team_to(&dirs().saves(), &id, std::path::Path::new(&path))).await
}

fn export_team_to(saves: &std::path::Path, id: &str, path: &std::path::Path) -> Result<(), String> {
    let team = shared_team::export(&save_edit::bytes_of(saves, id)?)?;
    std::fs::write(path, team).map_err(|e| fail("fs.writeFailed").with("path", path.display()).detail(e).into())
}

/// Adds a friend's team to a save, after a safety copy; not while the game runs.
#[tauri::command]
pub(crate) async fn add_shared_team(app: tauri::AppHandle, id: String, path: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        // Hold the original edition and prohibit launch while staging/adding
        // the selected document. The existing editor still makes its backup.
        let (_guard, v) = crate::mobile::reserve_play().map_err(|_| fail("saveEdit.closeGame"))?;
        let data = paths::mobile_game_storage(v).ok_or_else(|| fail("saveEdit.regionNotChecked"))?;
        let doc = crate::mobile::read_document(&app, &path, shared_team::FILE_SIZE as u64).await?;
        return blocking(move || {
            let d = paths::Paths::single(data);
            if !save_checked(&d, &id) { return Err(fail("saveEdit.regionNotChecked").into()); }
            let team = shared_team::read_file(doc.path())?;
            save_edit::change(&d.saves(), &d.backups(), &id, |bytes| shared_team::add(bytes, &team).map(|_| ())).map(|_| ())
        }).await;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        change_teams(id, move |d| {
            shared_team::add(d, &shared_team::read_file(std::path::Path::new(&path))?)?;
            Ok(())
        }).await
    }
}

/// Takes a friend's team out of a save, after a safety copy; not while the game runs.
#[tauri::command]
pub(crate) async fn remove_shared_team(id: String, place: usize) -> Result<(), String> {
    change_teams(id, move |d| shared_team::remove(d, place)).await
}

async fn change_teams(id: String, f: impl FnOnce(&mut [u8]) -> Result<(), String> + Send + 'static) -> Result<(), String> {
    blocking(move || {
        if game_running() {
            return Err(fail("saveEdit.closeGame").into());
        }
        let d = dirs();
        if !save_checked(&d, &id) {
            return Err(fail("saveEdit.regionNotChecked").into());
        }
        save_edit::change(&d.saves(), &d.backups(), &id, f).map(|_| ())
    })
    .await
}
