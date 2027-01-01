//! The mods, the translations and the randomizer.

use super::*;

/// The mods in the game's `mods/` folder, enabled ones first.
#[tauri::command]
pub(crate) async fn list_mods(expected_code: Option<String>) -> Result<Vec<mods::ModInfo>, String> {
    blocking(move || {
        let (v, d) = edition_paths(expected_code.as_deref())?;
        let kit = prepare::sdk_dir(&d);
        let builtin = mods::builtin_ids(&mods::kit_mod_dirs(&kit));
        let mut list = mods::list_for(&d.data, v);
        for m in &mut list {
            m.builtin = builtin.contains(&m.id);
        }
        mods::check_native_kit(&mut list, native_mods::kit_api_version(&kit));
        Ok(list)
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

fn require_native_approval(actual: Option<&str>, expected: Option<&str>) -> Result<(), String> {
    if actual != expected { return Err(fail("mods.nativeChanged").into()); }
    Ok(())
}

#[cfg(test)]
mod native_approval_tests {
    #[test]
    fn a_changed_or_new_native_binary_cannot_reuse_an_old_data_mod_approval() {
        use super::require_native_approval;
        assert!(require_native_approval(None, None).is_ok());
        assert!(require_native_approval(Some("one"), Some("one")).is_ok());
        assert!(require_native_approval(Some("two"), Some("one")).is_err());
        assert!(require_native_approval(Some("one"), None).is_err());
        assert!(require_native_approval(None, Some("one")).is_err());
    }
}

/// Enables or disables a mod in the exact edition's enabled list.
#[tauri::command]
pub(crate) async fn set_mod_enabled(id: String, on: bool, expected_code: Option<String>, expected_native_hash: Option<String>) -> Result<(), String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        if on {
            // A previously viewed data-only mod might now contain native code,
            // or a native build might have changed after trust was confirmed.
            let actual_native = mods::list_for(&d.data, v).into_iter().find(|m| m.id == id).and_then(|m| m.native.map(|n| n.hash));
            if actual_native.is_some() {
                if let Some(problem) = native_mods::platform_problem(native_mods::platform()) {
                    return Err(fail("mods.nativeBlocked").with("id", &id).with("problem", problem).into());
                }
            }
            require_native_approval(actual_native.as_deref(), expected_native_hash.as_deref())?;
            if let Some(problem) = mods::native_problem(&d.data, v, &id, native_mods::kit_api_version(&prepare::sdk_dir(&d))) {
                return Err(fail("mods.nativeBlocked").with("id", &id).with("problem", problem).into());
            }
        }
        mods::set_enabled_for(&d.data, v, &id, on)
    }).await
}

/// Moves an enabled mod one place earlier (-1) or later (1) in the load order.
#[tauri::command]
pub(crate) async fn move_mod(id: String, step: i32, expected_code: Option<String>) -> Result<(), String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        mods::move_enabled_for(&d.data, v, &id, step)
    }).await
}

/// The uninstalled mods (mods/.deleted/) of the selected edition.
#[tauri::command]
pub(crate) async fn list_deleted_mods(expected_code: Option<String>) -> Result<Vec<mods::ModInfo>, String> {
    blocking(move || {
        let (v, d) = edition_paths(expected_code.as_deref())?;
        Ok(mods::list_deleted_for(&d.data, v))
    }).await
}

/// Puts an uninstalled mod back (turned off); returns its id.
#[tauri::command]
pub(crate) async fn restore_mod(id: String, expected_code: Option<String>) -> Result<String, String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        mods::restore_for(&d.data, v, &id)
    }).await
}

/// The language of the game's text: enables this translation mod and turns the others off.
#[tauri::command]
pub(crate) async fn set_translation(id: Option<String>, expected_code: Option<String>) -> Result<(), String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        mods::set_translation_for(&d.data, v, id.as_deref())
    }).await
}

/// Installs a mod (folder or .zip) only for the edition the picker was opened for.
#[tauri::command]
pub(crate) async fn install_mod(app: tauri::AppHandle, path: String, expected_code: Option<String>) -> Result<mods::Installed, String> {
    let (selected, _) = edition_paths(expected_code.as_deref())?;
    let requested = selected.code;
    #[cfg(target_os = "android")]
    {
        let doc = crate::mobile::read_document(&app, &path, 2 * 1024 * 1024 * 1024).await?;
        return blocking(move || {
            let (_guard, v, d) = reserve_edition_paths(Some(requested))?;
            install_mod_from(&d, v, doc.path())
        }).await;
    }
    #[cfg(not(target_os = "android"))]
    { let _ = app; blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(Some(requested))?;
        install_mod_from(&d, v, std::path::Path::new(&path))
    }).await }
}

fn install_mod_from(d: &paths::Paths, v: &cartridge::Version, from: &std::path::Path) -> Result<mods::Installed, String> {
    let added = mods::install_for(&d.data, v, from)?;
    if let Some(dir) = v.is_3ds().then(|| mods::remade_from_values(&d.data, &added.id)).flatten() {
        if let Err(e) = super::editing::remake_3ds_mod(d, v, &dir, &added.name) {
            let _ = mods::uninstall_for(&d.data, v, &added.id);
            return Err(e);
        }
    }
    Ok(added)
}

/// Exports the requested edition's mod as a verified patch, never a later edition's file.
#[tauri::command]
pub(crate) async fn export_mod(app: tauri::AppHandle, id: String, path: String, expected_code: Option<String>) -> Result<(), String> {
    let (v, d) = edition_paths(expected_code.as_deref())?;
    #[cfg(target_os = "android")]
    {
        let doc = crate::mobile::export_document(&app, &path, "export.zip").await?;
        let to = doc.path().to_path_buf();
        blocking(move || export_mod_to(&d, v, &id, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, 2 * 1024 * 1024 * 1024).await;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        blocking(move || export_mod_to(&d, v, &id, std::path::Path::new(&path))).await
    }
}

fn export_mod_to(d: &paths::Paths, v: &cartridge::Version, id: &str, path: &std::path::Path) -> Result<(), String> {
    let mut rom = None;
    let ds = !v.is_3ds();
    mods::export(&d.data, id, path, |file| {
        if rom.is_none() && ds {
            rom = nds::NdsFile::open(&cartridge_file_of(d, v)).ok();
        }
        rom.as_mut()?.read_file(file).ok().flatten()
    })
}

/// Uninstalls a mod (set aside in mods/.deleted, never a different edition).
#[tauri::command]
pub(crate) async fn uninstall_mod(id: String, expected_code: Option<String>) -> Result<(), String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        if mods::builtin_ids(&mods::kit_mod_dirs(&prepare::sdk_dir(&d))).contains(&id) {
            return Err(fail("mods.builtin").with("id", &id).into());
        }
        mods::uninstall_for(&d.data, v, &id)
    }).await
}

/// Makes a randomizer mod from the cartridge of the selected edition, installs
/// and enables it. Keep the reservation through the complete write.
#[tauri::command]
pub(crate) async fn randomizer_generate(seed: String, options: serde_json::Value, expected_code: Option<String>) -> Result<randomizer::Generated, String> {
    blocking(move || {
        let (_guard, v, d) = reserve_edition_paths(expected_code.as_deref())?;
        if !v.supports_table_tools() { return Err(fail("editor.regionNotChecked").with("version", v.id).with("region", v.region).into()); }
        // Inazuma Eleven 3 (randomizer_3ds.rs): its own options and exact dump.
        if v.is_3ds() {
            let options: randomizer_3ds::Options = serde_json::from_value(options).map_err(|e| String::from(fail("randomizer.badOptions").detail(e)))?;
            let dump = table_cartridge_of(&d, v)?;
            let mut romfs = cartridge_3ds::RomFs3ds::open(&dump).map_err(|e| String::from(fail("fs.readFailed").with("path", dump.display()).detail(e)))?;
            let b123 = cartridge_3ds::B123Index::open(&mut romfs).ok().flatten().ok_or_else(|| fail("editor.ie3Tables"))?;
            let units = editor_3ds::Units::read(&b123, &mut romfs).ok_or_else(|| fail("editor.ie3Tables"))?;
            return randomizer_3ds::generate(&units, &d.data, v, &seed, &options);
        }
        let options: randomizer::Options = serde_json::from_value(options).map_err(|e| String::from(fail("randomizer.badOptions").detail(e)))?;
        let tables = editor::load_tables(&table_cartridge_of(&d, v)?)?;
        randomizer::generate(&tables, &d.data, v, &seed, &options, table_rows::read_by_kit(&prepare::sdk_dir(&d)))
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
        let (_, d) = edition_paths(expected_code.as_deref())?;
        std::fs::read_to_string(randomizer::spoiler_path(&d.data, &id)).map_err(|_| fail("randomizer.noSpoiler").into())
    })
    .await
}
