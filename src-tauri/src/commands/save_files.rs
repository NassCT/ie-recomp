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
pub(crate) async fn list_saves(expected_code: Option<String>) -> Vec<saves::SaveFile> {
    blocking_or_default(move || {
        let Ok((v, d)) = edition_paths(expected_code.as_deref()) else { return Vec::new() };
        recover_interrupted(&d.saves(), || reserve_edition_paths(expected_code.as_deref()).map(|(guard, ..)| guard));
        let mut all = saves::list_for(&d.saves(), v.code);
        if v.is_3ds() {
            all.retain(|s| !s.summary.empty); // a game never saved, or a damaged save (list_damaged_saves)
        }
        all
    })
    .await
}

/// A stop in the middle of putting a copy back or a cloud save in place leaves the save set aside: it comes back before
/// the list is read, or the player would be told that there is no save. Left for later while a game or another
/// operation is under way (`reserve`).
fn recover_interrupted<G>(saves_dir: &std::path::Path, reserve: impl FnOnce() -> Result<G, String>) {
    if cloud::check_pending_bundle(saves_dir).is_ok() {
        return;
    }
    if let Err(e) = reserve().and_then(|_guard| cloud::recover_pending_bundle(saves_dir)) {
        eprintln!("[saves] an interrupted change is still to be undone: {e}");
    }
}

/// Imports a save chosen by the player; returns its name in saves/.
#[tauri::command]
pub(crate) async fn import_save(app: tauri::AppHandle, path: String, force: Option<bool>, expected_code: Option<String>) -> Result<String, String> {
    // Capture before the SAF read; recheck after staging, before writing player data.
    let (selected, _) = edition_paths(expected_code.as_deref())?;
    let expected = Some(selected.code);
    #[cfg(target_os = "android")]
    let doc = crate::mobile::read_document(&app, &path, 4 * 1024 * 1024).await?;
    #[cfg(not(target_os = "android"))]
    let _ = app;
    blocking(move || {
        #[cfg(target_os = "android")]
        let from = doc.path();
        #[cfg(not(target_os = "android"))]
        let from = std::path::Path::new(&path);
        #[cfg(target_os = "android")]
        let (_guard, v, d) = reserve_edition_paths(expected)?;
        #[cfg(not(target_os = "android"))]
        let (v, d) = edition_paths(expected)?;
        let saves_dir = d.saves();
        #[cfg(target_os = "android")]
        cloud::recover_pending_bundle(&saves_dir)?;
        // Held to the end: the game cannot start while its folder is filled. It runs already: beside.
        #[cfg(not(target_os = "android"))]
        let reserved = if v.is_3ds() { OPS.reserve_game().ok() } else { None };
        #[cfg(not(target_os = "android"))]
        let beside = v.is_3ds() && (reserved.is_none() || prepare_3ds::game_open(&d));
        #[cfg(target_os = "android")]
        let beside = false;
        // A save of another version of the same game asks first (« Import anyway »), like Play.
        #[cfg(target_os = "android")]
        let prefs = paths::mobile_storage().map(settings::load).unwrap_or_default();
        #[cfg(not(target_os = "android"))]
        let prefs = settings::load(&d.data);
        let warn = !force.unwrap_or(false) && prefs.launcher.warn_other_version;
        let id = saves::import_checked(&saves_dir, from, Some(v.code), warn, beside)?;
        if v.is_3ds() {
            cloud::forget_local(&d.data, &id)?; // another save's, deleted from there
        }
        Ok(id)
    })
    .await
}

/// Copies a save under a new name; returns that name.
#[tauri::command]
pub(crate) async fn duplicate_save(id: String, expected_code: Option<String>) -> Result<String, String> {
    blocking(move || {
        #[cfg(target_os = "android")]
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        #[cfg(not(target_os = "android"))]
        let (v, d) = edition_paths(expected_code.as_deref())?;
        let dir = d.saves();
        #[cfg(target_os = "android")]
        cloud::recover_pending_bundle(&dir)?;
        match save_3ds_for(&d, v, &id) {
            Some(v) => saves_3ds::duplicate(&dir, v, &id),
            None => saves::duplicate(&dir, &id),
        }
    })
    .await
}

/// Names a save (empty: the original name).
#[tauri::command]
pub(crate) async fn rename_save(id: String, name: String, expected_code: Option<String>) -> Result<(), String> {
    blocking(move || {
        #[cfg(target_os = "android")]
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        #[cfg(not(target_os = "android"))]
        let (v, d) = edition_paths(expected_code.as_deref())?;
        let dir = d.saves();
        #[cfg(target_os = "android")]
        cloud::recover_pending_bundle(&dir)?;
        match save_3ds_for(&d, v, &id) {
            Some(_) => saves::write_name(&dir.join(&id), &name),
            None => saves::rename(&dir, &id, &name),
        }
    })
    .await
}

/// Copies a save where the player chose.
#[tauri::command]
pub(crate) async fn export_save(app: tauri::AppHandle, id: String, path: String, expected_code: Option<String>) -> Result<(), String> {
    let (v, d) = edition_paths(expected_code.as_deref())?;
    #[cfg(target_os = "android")]
    {
        let name = if save_3ds_for(&d, v, &id).is_some() { "export.dat" } else { "export.sav" };
        let doc = crate::mobile::export_document(&app, &path, name).await?;
        let to = doc.path().to_path_buf();
        blocking(move || export_save_to(&d, v, &id, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, 4 * 1024 * 1024).await;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        blocking(move || export_save_to(&d, v, &id, std::path::Path::new(&path))).await
    }
}

fn export_save_to(d: &paths::Paths, current: &'static cartridge::Version, id: &str, path: &std::path::Path) -> Result<(), String> {
    let saves_dir = d.saves();
    if let Some(v) = save_3ds_for(d, current, id) {
        return saves::export_3ds(&saves_dir, v, id, path);
    }
    saves::export(&saves_dir, id, path)
}

/// Sets a save aside (saves/deleted/). Not while the game runs: it may be using it.
#[tauri::command]
pub(crate) async fn delete_save(id: String, expected_code: Option<String>) -> Result<(), String> {
    blocking(move || {
        let (_reserved, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        cloud::recover_pending_bundle(&d.saves())?;
        if save_3ds_for(&d, v, &id).is_some() {
            return saves::remove_3ds(&d.saves(), &id);
        }
        saves::remove(&d.saves(), &id)
    })
    .await
}

/// The saves set aside in `saves/deleted/` (the version's game), most recent first.
#[tauri::command]
pub(crate) async fn list_deleted_saves(expected_code: Option<String>) -> Vec<saves::SaveFile> {
    blocking_or_default(move || {
        let Ok((v, d)) = edition_paths(expected_code.as_deref()) else { return Vec::new() };
        if v.is_3ds() {
            return saves::list_deleted_3ds(&d.saves(), v);
        }
        saves::list_deleted(&d.saves(), v.code)
    })
    .await
}

/// Puts a deleted save back in `saves/`; returns its name there.
#[tauri::command]
pub(crate) async fn restore_save(id: String, expected_code: Option<String>) -> Result<String, String> {
    blocking(move || {
        #[cfg(target_os = "android")]
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        #[cfg(not(target_os = "android"))]
        let (v, d) = edition_paths(expected_code.as_deref())?;
        #[cfg(target_os = "android")]
        cloud::recover_pending_bundle(&d.saves())?;
        if v.is_3ds() {
            #[cfg(not(target_os = "android"))]
            let reserved = OPS.reserve_game().ok();
            #[cfg(not(target_os = "android"))]
            let beside = reserved.is_none() || prepare_3ds::game_open(&d);
            #[cfg(target_os = "android")]
            let beside = false;
            let dir = d.saves();
            let last = saves::last_deleted_3ds(&dir, &id);
            let to = saves::restore_3ds(&dir, v, &id, beside)?;
            // The cloud link follows the folder's name: kept only for the save it was made with.
            let from = id.split('/').next().unwrap_or_default();
            if to != from || !last {
                cloud::forget_local(&d.data, &to)?;
            }
            if to != from && !saves_3ds::has_save_files(&dir.join(from), v) {
                cloud::forget_local(&d.data, from)?;
            }
            return Ok(to);
        }
        saves::restore(&d.saves(), &id)
    })
    .await
}

/// The damaged saves of the version played that a copy can bring back (save_repair.rs), by file name.
#[tauri::command]
pub(crate) async fn list_damaged_saves(expected_code: Option<String>) -> Vec<String> {
    blocking_or_default(move || {
        let Ok((v, d)) = edition_paths(expected_code.as_deref()) else { return Vec::new() };
        if v.is_3ds() {
            return save_repair::list_3ds(&d.saves(), &d.backups(), v);
        }
        save_repair::list(&d.saves(), &d.backups(), v.code)
    })
    .await
}

/// Puts a damaged save back from its best copy. Not while the game runs: it may be using it.
#[tauri::command]
pub(crate) async fn repair_save(id: String, expected_code: Option<String>) -> Result<(), String> {
    blocking(move || {
        let (_reserved, v, d) = reserve_edition_paths(expected_code.as_deref())?;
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
pub(crate) async fn list_states(expected_code: Option<String>) -> Vec<states::StateFile> {
    blocking_or_default(move || {
        let Ok((v, d)) = edition_paths(expected_code.as_deref()) else { return Vec::new() };
        let exe = prepare::exe_of(&d, prepare::Sdk::open(prepare::sdk_dir(&d)).as_ref(), v);
        states::list_marked(&d.data.join("savestates"), v, &exe)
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
pub(crate) async fn delete_state(id: String, expected_code: Option<String>) -> Result<(), String> {
    blocking(move || {
        let (_reserved, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        states::delete(&d.data.join("savestates"), v, &id)
    })
    .await
}

/// The safety copy settings and the space the copies take, for one edition
/// snapshot (shared desktop data; installed edition data only on Android).
#[tauri::command]
pub(crate) async fn backup_settings(expected_code: Option<String>) -> Result<(backups::Settings, backups::Usage), String> {
    blocking(move || {
        let (_, d) = edition_paths(expected_code.as_deref())?;
        let conf = settings::load(&d.data).backups;
        Ok((conf, backups::usage(&d.backups(), &conf)))
    }).await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BackupSettingsApplied {
    pub conf: backups::Settings,
    pub usage: backups::Usage,
    pub rotation_deferred: bool,
}

/// Save the exact snapshot's policy and rotate only when the player lowered
/// the enabled limit and an exclusive native reservation is held. Pending
/// bundle recovery and retained originals are never removed by this command.
fn apply_backup_settings(d: &paths::Paths, conf: backups::Settings, may_rotate: bool) -> Result<BackupSettingsApplied, String> {
    if conf.max_mb != 0 && !(50..=1024).contains(&conf.max_mb) {
        return Err(fail("backups.sizeRange").into());
    }
    let mut s = settings::load(&d.data);
    let lowered = conf.enabled && conf.max_mb != 0
        && (s.backups.max_mb == 0 || conf.max_mb < s.backups.max_mb);
    s.backups = conf;
    settings::save(&d.data, &s)?;
    let dir = d.backups();
    let mut usage = backups::usage(&dir, &conf);
    let needs_rotation = lowered && usage.bytes > conf.max_mb.saturating_mul(1024 * 1024);
    let can_rotate = needs_rotation && may_rotate && cloud::check_pending_bundle(&d.saves()).is_ok();
    if needs_rotation && can_rotate {
        backups::recycle(&dir, &conf);
        usage = backups::usage(&dir, &conf);
    }
    Ok(BackupSettingsApplied { conf, usage, rotation_deferred: needs_rotation && !can_rotate })
}

/// During a running game its launcher-only policy may still be changed, but
/// no backup is recycled. During another launcher mutation the player retries
/// instead of racing that operation's launcher.json update.
#[cfg(not(target_os = "android"))]
fn game_busy_for_backup_policy(error: &str) -> bool {
    matches!(crate::error::code_of(error).as_deref(), Some("game.alreadyRunning" | "prepare.closeGame"))
}

/// Reserve the actual edition and native game lease before any rotation.
/// A different edition or unverified path cannot inherit the prior quota.
#[tauri::command]
pub(crate) async fn set_backup_settings(conf: backups::Settings, expected_code: Option<String>) -> Result<BackupSettingsApplied, String> {
    blocking(move || {
        let (selected, snapshot) = edition_paths(expected_code.as_deref())?;
        let code = Some(selected.code);
        #[cfg(target_os = "android")]
        {
            // Holds the launcher reservation even if the native game is busy:
            // launcher.json can be saved but no rotation is permitted.
            let (_reserved, _, d, idle) = mobile::reserve_edition_policy(code)?;
            if d.data != snapshot.data { return Err(fail("game.editionChanged").into()); }
            apply_backup_settings(&d, conf, idle)
        }
        #[cfg(not(target_os = "android"))]
        match reserve_edition_paths(code) {
            Ok((_reserved, _, d)) => {
                if d.data != snapshot.data { return Err(fail("game.editionChanged").into()); }
                apply_backup_settings(&d, conf, true)
            }
            Err(e) if game_busy_for_backup_policy(&e) => {
                // Capture again; never save another edition's policy after a
                // rejected rotation reservation. The next safe play recycles.
                let (_, d) = edition_paths(code)?;
                if d.data != snapshot.data { return Err(fail("game.editionChanged").into()); }
                apply_backup_settings(&d, conf, false)
            }
            Err(e) => Err(e),
        }
    }).await
}

#[cfg(test)]
mod backup_policy_tests {
    use super::*;
    #[test]
    fn backup_policy_deferred_leaves_both_editions_and_retained_originals_untouched() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("ier-backup-policy-{}-{stamp}", std::process::id()));
        let fire = paths::Paths::single(base.join("fire"));
        let ice = paths::Paths::single(base.join("ice"));
        for d in [&fire, &ice] {
            let folder = d.backups().join("mark-1");
            std::fs::create_dir_all(&folder).unwrap();
            // Sparse synthetic copies: exercise metadata-based budget, no real game data.
            for i in 1..=5 {
                std::fs::File::create(folder.join(format!("{i}.sav"))).unwrap().set_len(16 * 1024 * 1024).unwrap();
            }
            std::fs::create_dir_all(folder.join("1.retained")).unwrap();
            std::fs::write(folder.join("1.retained/original"), b"synthetic-original").unwrap();
        }
        let limit = backups::Settings { enabled: true, max_mb: 50 };
        let deferred = apply_backup_settings(&fire, limit, false).unwrap();
        assert_eq!(deferred.conf, limit);
        assert!(deferred.rotation_deferred);
        assert_eq!(deferred.usage.copies, 5);
        assert_eq!(settings::load(&ice.data).backups, backups::Settings::default());
        assert_eq!(backups::usage(&ice.backups(), &limit).copies, 5);
        // A pending/invalid recovery marker prevents even reserved rotation.
        apply_backup_settings(&fire, backups::Settings { enabled: true, max_mb: 0 }, false).unwrap();
        std::fs::create_dir_all(fire.saves()).unwrap();
        let pending = fire.saves().join(".cloud-apply-recovery");
        std::fs::write(&pending, b"synthetic unreadable journal root").unwrap();
        let pending_ack = apply_backup_settings(&fire, limit, true).unwrap();
        assert!(pending_ack.rotation_deferred);
        assert_eq!(pending_ack.usage.copies, 5);
        assert!(pending.is_file());
        std::fs::remove_file(&pending).unwrap();
        // Disabling backups is also not consent to immediate pruning.
        apply_backup_settings(&fire, backups::Settings { enabled: true, max_mb: 0 }, false).unwrap();
        let disabled = apply_backup_settings(&fire, backups::Settings { enabled: false, max_mb: 50 }, true).unwrap();
        assert!(!disabled.rotation_deferred);
        assert_eq!(disabled.usage.copies, 5);
        // A later safely reserved reduction can remove only ordinary older
        // copies, never the retained original, newest three or another edition.
        apply_backup_settings(&fire, backups::Settings { enabled: true, max_mb: 0 }, false).unwrap();
        let ack = apply_backup_settings(&fire, limit, true).unwrap();
        assert!(!ack.rotation_deferred);
        assert!(fire.backups().join("mark-1/1.sav").is_file());
        assert_eq!(std::fs::read(fire.backups().join("mark-1/1.retained/original")).unwrap(), b"synthetic-original");
        assert!(!fire.backups().join("mark-1/2.sav").exists());
        for i in 3..=5 { assert!(fire.backups().join(format!("mark-1/{i}.sav")).is_file()); }
        assert_eq!(backups::usage(&ice.backups(), &limit).copies, 5);
        let _ = std::fs::remove_dir_all(&base);
    }
    #[cfg(not(target_os = "android"))]
    #[test]
    fn only_a_running_game_accepts_policy_without_rotation_lease() {
        assert!(game_busy_for_backup_policy(&String::from(fail("game.alreadyRunning"))));
        assert!(game_busy_for_backup_policy(&String::from(fail("prepare.closeGame"))));
        for code in ["prepare.alreadyRunning", "updates.alreadyRunning", "game.editionChanged", "fs.readFailed"] {
            assert!(!game_busy_for_backup_policy(&String::from(fail(code))));
        }
    }
}

/// The safety copies of a save, most recent first.
#[tauri::command]
pub(crate) async fn list_backups(save: String, expected_code: Option<String>) -> Vec<backups::Copy> {
    blocking_or_default(move || {
        let Ok((_, d)) = edition_paths(expected_code.as_deref()) else { return Vec::new() };
        backups::list(&d.backups(), &save)
    }).await
}

/// The 3DS version whose save `id` is (saves_3ds.rs), when it is the one played.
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
#[cfg(test)]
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

/// The bytes of a save, of a DS game or of IE3.
fn save_bytes(d: &paths::Paths, v: &'static cartridge::Version, id: &str) -> Result<Vec<u8>, String> {
    match save_3ds_for(d, v, id) {
        Some(v) => save_edit::bytes_of_3ds(&d.saves(), id, v.code),
        None => save_edit::bytes_of(&d.saves(), id),
    }
}

/// The teams received from friends that a save holds (shared_team.rs).
#[tauri::command]
pub(crate) async fn shared_teams(id: String, expected_code: Option<String>) -> Result<Vec<shared_team::Team>, String> {
    blocking(move || {
        let (v, d) = edition_paths(expected_code.as_deref())?;
        shared_team::list(&save_bytes(&d, v, &id)?)
    }).await
}

/// Writes the team of a save in a file, for a friend.
#[tauri::command]
pub(crate) async fn export_shared_team(app: tauri::AppHandle, id: String, path: String, expected_code: Option<String>) -> Result<(), String> {
    let (v, d) = edition_paths(expected_code.as_deref())?;
    #[cfg(target_os = "android")]
    {
        let doc = crate::mobile::export_document(&app, &path, "team.ieteam").await?;
        let to = doc.path().to_path_buf();
        blocking(move || export_team_to(&d, v, &id, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, shared_team::MAX_FILE_SIZE as u64).await;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        blocking(move || export_team_to(&d, v, &id, std::path::Path::new(&path))).await
    }
}

fn export_team_to(d: &paths::Paths, v: &'static cartridge::Version, id: &str, path: &std::path::Path) -> Result<(), String> {
    let team = shared_team::export(&save_bytes(d, v, id)?)?;
    std::fs::write(path, team).map_err(|e| fail("fs.writeFailed").with("path", path.display()).detail(e).into())
}

/// Adds a friend's team to a save, after a safety copy; not while the game runs.
#[tauri::command]
pub(crate) async fn add_shared_team(app: tauri::AppHandle, id: String, path: String, expected_code: Option<String>) -> Result<(), String> {
    let (selected, _) = edition_paths(expected_code.as_deref())?;
    let expected = Some(selected.code.to_string());
    #[cfg(target_os = "android")]
    {
        let doc = crate::mobile::read_document(&app, &path, shared_team::MAX_FILE_SIZE as u64).await?;
        change_teams(id, expected, move |bytes| {
            shared_team::add(bytes, &shared_team::read_file(doc.path())?)?;
            Ok(())
        }).await
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        change_teams(id, expected, move |bytes| {
            shared_team::add(bytes, &shared_team::read_file(std::path::Path::new(&path))?)?;
            Ok(())
        }).await
    }
}

/// Takes a friend's team out of a save, after a safety copy; not while the game runs.
#[tauri::command]
pub(crate) async fn remove_shared_team(id: String, place: usize, expected_code: Option<String>) -> Result<(), String> {
    change_teams(id, expected_code, move |d| shared_team::remove(d, place)).await
}

async fn change_teams(id: String, expected_code: Option<String>, f: impl FnOnce(&mut [u8]) -> Result<(), String> + Send + 'static) -> Result<(), String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        cloud::recover_pending_bundle(&d.saves())?;
        if let Some(v) = save_3ds_for(&d, v, &id) {
            return save_edit::change_3ds(&d.saves(), &d.backups(), &id, v.code, f).map(|_| ());
        }
        if !save_checked_for(&d, v, &id) {
            return Err(fail("saveEdit.regionNotChecked").into());
        }
        save_edit::change(&d.saves(), &d.backups(), &id, f).map(|_| ())
    })
    .await
}
