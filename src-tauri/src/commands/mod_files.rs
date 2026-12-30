//! The mods, the translations and the randomizer.

use super::*;

/// The mods in the game's `mods/` folder, enabled ones first.
#[tauri::command]
pub(crate) async fn list_mods() -> Vec<mods::ModInfo> {
    blocking_or_default(|| {
        let builtin = mods::builtin_ids(&kit_mods());
        let mut list = mods::list(&root());
        for m in &mut list {
            m.builtin = builtin.contains(&m.id);
        }
        mods::check_native_kit(&mut list, native_mods::kit_api_version(&prepare::sdk_dir(&dirs())));
        list
    })
    .await
}

/// The folders of the kit holding the mods that come with its games.
pub(crate) fn kit_mods() -> Vec<PathBuf> {
    mods::kit_mod_dirs(&prepare::sdk_dir(&dirs()))
}

/// Serializes built-in mod sync + `builtin_mods_seen` settings persistence across startup and play.
pub(crate) static BUILTIN_MODS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn sync_builtin_mods_locked(d: &paths::Paths, conf: &mut settings::Settings) {
    let kit_dirs = mods::kit_mod_dirs(&prepare::sdk_dir(d));
    match mods::sync_builtin(&d.data, &kit_dirs, game::version(), &mut conf.builtin_mods_seen) {
        Ok(true) => {
            let _ = settings::save(&d.data, conf);
        }
        Ok(false) => {}
        Err(e) => eprintln!("[mods] {e}"),
    }
}

/// Puts the kit's mods in mods/ (enabled the first time the version played gets them) using an
/// already-loaded settings struct; a failure does not stop the launcher.
pub(crate) fn sync_builtin_mods_with(d: &paths::Paths, conf: &mut settings::Settings) {
    let _guard = BUILTIN_MODS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    sync_builtin_mods_locked(d, conf);
}

/// Puts the kit's mods in mods/ (enabled the first time the version played gets them); a
/// failure does not stop the launcher.
pub(crate) fn sync_builtin_mods(d: &paths::Paths) {
    let _guard = BUILTIN_MODS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut conf = settings::load(&d.data);
    sync_builtin_mods_locked(d, &mut conf);
}

/// Enables or disables a mod (the `[mods] enabled` list in `ie2firestorm.ini`).
#[tauri::command]
pub(crate) async fn set_mod_enabled(id: String, on: bool) -> Result<(), String> {
    blocking(move || {
        if on {
            // A native mod made for a newer game than the kit, or a kit without native mods.
            if let Some(problem) = mods::native_problem(&root(), game::version(), &id, native_mods::kit_api_version(&prepare::sdk_dir(&dirs()))) {
                return Err(fail("mods.nativeBlocked").with("id", &id).with("problem", problem).into());
            }
        }
        mods::set_enabled(&root(), &id, on)
    })
    .await
}

/// Moves an enabled mod one place earlier (-1) or later (1) in the load order.
#[tauri::command]
pub(crate) async fn move_mod(id: String, step: i32) -> Result<(), String> {
    blocking(move || mods::move_enabled(&root(), &id, step)).await
}

/// The uninstalled mods (`mods/.deleted/`) of the game played.
#[tauri::command]
pub(crate) async fn list_deleted_mods() -> Vec<mods::ModInfo> {
    blocking_or_default(|| mods::list_deleted(&root())).await
}

/// Puts an uninstalled mod back (turned off); returns its id.
#[tauri::command]
pub(crate) async fn restore_mod(id: String) -> Result<String, String> {
    blocking(move || mods::restore(&root(), &id)).await
}

/// The language of the game's text: enables this translation mod and turns the others off (None: the cartridge's).
#[tauri::command]
pub(crate) async fn set_translation(id: Option<String>) -> Result<(), String> {
    blocking(move || mods::set_translation(&root(), id.as_deref())).await
}

/// Installs a mod (folder or .zip) by copying it into `mods/`.
#[tauri::command]
pub(crate) async fn install_mod(app: tauri::AppHandle, path: String) -> Result<mods::Installed, String> {
    #[cfg(target_os = "android")]
    {
        let doc = crate::mobile::read_document(&app, &path, 2 * 1024 * 1024 * 1024).await?;
        return blocking(move || mods::install(&root(), doc.path())).await;
    }
    #[cfg(not(target_os = "android"))]
    { let _ = app; blocking(move || mods::install(&root(), std::path::Path::new(&path))).await }
}

/// Writes a mod as the .zip to share; the game's files in it become patches over the player's cartridge.
#[tauri::command]
pub(crate) async fn export_mod(app: tauri::AppHandle, id: String, path: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if path.starts_with("content://") {
        let doc = crate::mobile::export_document(&app, "export.zip")?;
        let to = doc.path().to_path_buf();
        blocking(move || export_mod_to(&id, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, 2 * 1024 * 1024 * 1024).await;
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    blocking(move || export_mod_to(&id, std::path::Path::new(&path))).await
}

fn export_mod_to(id: &str, path: &std::path::Path) -> Result<(), String> {
    let mut rom = None;
    let ds = !game::version().is_3ds();
    mods::export(&root(), id, path, |file| {
        if rom.is_none() && ds {
            rom = nds::NdsFile::open(&cartridge_file(&dirs())).ok();
        }
        rom.as_mut()?.read_file(file).ok().flatten()
    })
}

/// Uninstalls a mod (set aside in `mods/.deleted/`).
#[tauri::command]
pub(crate) async fn uninstall_mod(id: String) -> Result<(), String> {
    blocking(move || {
        if mods::builtin_ids(&kit_mods()).contains(&id) {
            return Err(fail("mods.builtin").with("id", &id).into());
        }
        mods::uninstall(&root(), &id)
    })
    .await
}

/// Capture a single edition and storage location, never re-read global game
/// selection between opening its cartridge and publishing the generated mod.
fn selected_mod_data(expected: Option<&str>) -> Result<(&'static cartridge::Version, paths::Paths), String> {
    #[cfg(target_os = "android")]
    return crate::mobile::edition_data_snapshot(expected);
    #[cfg(not(target_os = "android"))]
    {
        let v = game::version();
        game::require_edition(v, expected)?;
        Ok((v, dirs()))
    }
}

/// Makes a randomizer mod from the cartridge of the selected edition, installs
/// and enables it. Keep the reservation through the complete write.
#[tauri::command]
pub(crate) async fn randomizer_generate(seed: String, options: serde_json::Value, expected_code: Option<String>) -> Result<randomizer::Generated, String> {
    blocking(move || {
        #[cfg(target_os = "android")]
        let (_guard, v, d) = crate::mobile::reserve_edition_data(expected_code.as_deref())?;
        #[cfg(not(target_os = "android"))]
        let (_guard, v, d) = {
            let guard = OPS.start_prepare().map_err(fail)?;
            let (v, d) = selected_mod_data(expected_code.as_deref())?;
            (guard, v, d)
        };
        // Inazuma Eleven 3 (randomizer_3ds.rs): its own options and exact dump.
        if v.is_3ds() {
            let options: randomizer_3ds::Options = serde_json::from_value(options).map_err(|e| String::from(fail("randomizer.badOptions").detail(e)))?;
            let dump = cartridge_3ds::resolve_dump(&d, v).ok_or_else(|| fail("editor.noCartridge"))?;
            let mut romfs = cartridge_3ds::RomFs3ds::open(&dump).map_err(|e| String::from(fail("fs.readFailed").with("path", dump.display()).detail(e)))?;
            let b123 = cartridge_3ds::B123Index::open(&mut romfs).ok().flatten().ok_or_else(|| fail("editor.ie3Tables"))?;
            let units = editor_3ds::Units::read(&b123, &mut romfs).ok_or_else(|| fail("editor.ie3Tables"))?;
            return randomizer_3ds::generate(&units, &d.data, v, &seed, &options);
        }
        if !v.editor { return Err(fail("editor.regionNotChecked").with("version", v.id).with("region", v.region).into()); }
        let options: randomizer::Options = serde_json::from_value(options).map_err(|e| String::from(fail("randomizer.badOptions").detail(e)))?;
        let tables = editor::load_tables(&cartridge_file_of(&d, v))?;
        randomizer::generate(&tables, &d.data, v, &seed, &options)
    })
    .await
}

/// The spoiler of a randomizer mod (what changed), read only when the player asks for it.
#[tauri::command]
pub(crate) async fn randomizer_spoiler(id: String, expected_code: Option<String>) -> Result<String, String> {
    blocking(move || {
        if !id.starts_with(randomizer::ID_PREFIX) || id.contains(['/', '\\']) || id.contains("..") {
            return Err(fail("randomizer.noSpoiler").into());
        }
        let (_, d) = selected_mod_data(expected_code.as_deref())?;
        std::fs::read_to_string(randomizer::spoiler_path(&d.data, &id)).map_err(|_| fail("randomizer.noSpoiler").into())
    })
    .await
}
