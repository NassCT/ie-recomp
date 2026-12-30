//! The games and their versions: the list, the one played, their pictures.

use super::*;

/// A version for the game menu.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VersionInfo {
    pub(crate) code: &'static str,
    /// The interface's name: `games.<id>` (`fire`, `ice`, `ie1`, `ogre`, `bomb`, `spark`).
    pub(crate) id: &'static str,
    /// The game it is a version of (`ie2`, `ie1`, `ie3`).
    pub(crate) game: &'static str,
    /// Console platform (`nds` or `3ds`).
    pub(crate) platform: &'static str,
    /// Its region (FR, EU, IT, JP), its title in the cartridge's language, its files' stem.
    pub(crate) region: &'static str,
    pub(crate) title: &'static str,
    pub(crate) stem: &'static str,
    /// Its save and tables are known to the editors (otherwise they are read only).
    pub(crate) editor: bool,
    /// The edition's table editor / randomizer layout has been checked.
    pub(crate) table_editor: bool,
    /// Android alone: a verified, exact private source cartridge is available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cartridge_linked: Option<bool>,
    /// The kit plays it (otherwise its cartridge is kept and waits for a kit that does).
    pub(crate) playable: bool,
    /// Its game was made once (3DS): the next build is an update, not the first preparation.
    pub(crate) built: bool,
    /// Its cartridge was given: it can be played (after a preparation if needed).
    pub(crate) ready: bool,
    /// Android's advisory origin of an installed module; never a compatibility rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) preparation_origin: Option<&'static str>,
    pub(crate) current: bool,
    /// Its cartridge's icon (DS 32 × 32 banner or 3DS 48 × 48 SMDH), once read from the cartridge (art.rs).
    pub(crate) icon: Option<String>,
    /// The languages of the cartridge's text (en, fr, it, ja, de).
    pub(crate) languages: &'static [&'static str],
    /// Real last session-log update (milliseconds). No synthetic value for an unplayed game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_session: Option<u64>,
    /// The launcher takes its cartridge (YEEJ is recognised only: the game menu shows it, greyed).
    pub(crate) supported: bool,
}

pub(crate) fn version_icon(d: &paths::Paths, v: &cartridge::Version) -> Option<String> {
    let art_dir = d.art_of(v);
    if v.is_3ds() && art::icon(&art_dir).is_none() {
        if let Some(dump) = cartridge_3ds::resolve_dump(d, v) {
            let _ = art::extract_icon_3ds(&dump, &art_dir);
        }
    }
    art::icon(&art_dir).map(|p| p.display().to_string())
}

#[tauri::command]
pub(crate) async fn versions(app: tauri::AppHandle) -> Result<Vec<VersionInfo>, String> {
    #[cfg(target_os = "android")]
    {
        // The launcher may have been killed while the isolated game kept playing.
        if crate::mobile::game_running(&app).await.unwrap_or(true) {
            if let Ok(guard) = OPS.reserve_game() { crate::mobile::follow_game(app.clone(), guard, true, None); }
        }
        let inv = crate::mobile::inventory(&app).await.map_err(|_| String::from(fail("game.inventoryUnavailable")))?;
        let ready = |v: &cartridge::Version| inv.modules.iter().any(|m| m.game_code == v.code && m.compatible);
        let current = crate::mobile::select_current(&app, &inv).code;
        return Ok(cartridge::versions().iter().map(|v| VersionInfo {
            code: v.code, id: v.id, game: v.game, platform: v.platform, region: v.region,
            title: v.title, stem: v.stem, editor: v.editor, table_editor: v.supports_table_tools(),
            cartridge_linked: Some(crate::mobile::cartridge_source(v).is_some()),
            playable: if v.is_3ds() { v.config == "ie3_eur" && !inv.engine_3ds_version.is_empty() }
                else { !inv.engine_version.is_empty() && cartridge::supported(v) },
            built: inv.modules.iter().any(|m| m.game_code == v.code), ready: ready(v),
            preparation_origin: inv.modules.iter().find(|m| m.game_code == v.code).map(|m| crate::preparation_provenance::origin(&m.preparation_origin)),
            current: current == v.code, icon: paths::mobile_game_storage(v).and_then(|data| {
                let d = paths::Paths::single(data);
                backfill_version_art(&d, v, false);
                let icon = version_icon(&d, v)?;
                let _ = app.asset_protocol_scope().allow_file(&icon);
                Some(icon)
            }), languages: v.languages, supported: cartridge::supported(v),
            last_session: paths::mobile_game_storage(v).and_then(|d| report::latest_session_updates(&report::logs_dir(&d)).into_values().max()),
        }).collect());
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    #[cfg(not(target_os = "android"))]
    blocking(|| {
        let d = dirs();
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d));
        let sdk3 = prepare_3ds::Sdk3ds::open(prepare_3ds::sdk_dir(&d));
        let current = game::version().code;
        let sessions = report::latest_session_updates(&report::logs_dir(&d.data));
        Ok(cartridge::versions()
            .iter()
            .map(|v| VersionInfo {
                code: v.code,
                id: v.id,
                game: v.game,
                platform: v.platform,
                region: v.region,
                title: v.title,
                stem: v.stem,
                editor: v.editor,
                table_editor: v.supports_table_tools(),
                cartridge_linked: None,
                playable: if v.is_3ds() { sdk3.as_ref().is_some_and(|s| s.supports(v)) } else { sdk.as_ref().is_some_and(|s| s.supports(v)) },
                built: !v.is_3ds() || prepare_3ds::module_path(&d, v).is_file(),
                ready: prepare::has_cartridge(&d, v),
                preparation_origin: None,
                current: v.code == current,
                icon: version_icon(&d, v),
                languages: v.languages,
                supported: cartridge::supported(v),
                last_session: sessions.get(v.stem).copied(),
            })
            .collect())
    })
    .await
}

/// The game's lettering for the launcher's Arcade look, as a TrueType file: of the first European DS cartridge given.
/// Empty without one (the page keeps the launcher's fonts).
#[tauri::command]
pub(crate) async fn game_font(bold: bool) -> tauri::ipc::Response {
    let font = blocking_or_default(move || {
        let d = dirs();
        let mut given: Vec<_> = cartridge::versions().iter().filter(|v| !v.is_3ds() && v.region != "JP").collect();
        given.sort_by_key(|v| v.game); // IE1 first: its font is the one of the look
        given.iter().find_map(|v| game_font::from_cartridge(&mut nds::NdsFile::open(&prepare::cartridge_source(&d, v)).ok()?, bold)).unwrap_or_default()
    });
    tauri::ipc::Response::new(font.await)
}

/// Best-effort backfill of the cartridge's icon (always) and ending stills (when `want_stills`
/// is true) into `<local>/art-<stem>/`. Returns whether any art files were written.
pub(crate) fn backfill_version_art(d: &paths::Paths, v: &cartridge::Version, want_stills: bool) -> bool {
    let art_dir = d.art_of(v);
    let need_stills = want_stills && art::ready(&art_dir).is_none();
    let need_icon = art::icon(&art_dir).is_none();
    if !(need_stills || need_icon) {
        return false;
    }
    if v.is_3ds() {
        let Some(dump) = cartridge_3ds::resolve_dump(d, v) else {
            return false;
        };
        return if need_stills {
            art::extract_3ds(&dump, &art_dir).map(|n| n > 0 || (need_icon && art::icon(&art_dir).is_some())).unwrap_or(false)
        } else {
            art::extract_icon_3ds(&dump, &art_dir).unwrap_or(false)
        };
    }
    let rom = prepare::cartridge_source(d, v);
    if !rom.is_file() {
        return false;
    }
    if need_stills {
        art::extract_from_path(&rom, &art_dir).map(|n| n > 0 || (need_icon && art::icon(&art_dir).is_some())).unwrap_or(false)
    } else {
        art::extract_icon_from_path(&rom, &art_dir).unwrap_or(false)
    }
}

/// Plays another version (one whose cartridge was given): its saves, settings and mods list.
#[tauri::command]
pub(crate) fn set_version(app: tauri::AppHandle, code: String) -> Result<(), String> {
    OPS.check_idle("game.alreadyRunning", "prepare.wait").map_err(fail)?;
    let v = cartridge::version_of(&code).ok_or_else(|| fail("cartridge.wrongGame").with("name", "").with("code", &code))?;
    #[cfg(target_os = "android")]
    return crate::mobile::choose_current(&app, v);
    #[cfg(not(target_os = "android"))]
    {
    let d = dirs();
    prepare::choose_version(&d, v)?;
    if art::ready(&d.art_of(v)).is_none() {
        std::thread::spawn(move || {
            if backfill_version_art(&d, v, true) {
                use tauri::Emitter;
                let _ = app.emit("art-ready", ());
            }
        });
    }
    Ok(())
    }
}

/// The copy of the version's cartridge (another version's of the same engine game for what they
/// share, such as the tables; never another game's or region's: IE1's tables are not IE2's, the
/// European text is not the French one).
pub(crate) fn cartridge_file(d: &paths::Paths) -> PathBuf {
    cartridge_file_of(d, game::version())
}

pub(crate) fn cartridge_file_of(d: &paths::Paths, v: &cartridge::Version) -> PathBuf {
    let own = prepare::cartridge_source(d, v);
    if own.is_file() {
        return own;
    }
    cartridge::same_config(v).map(|v| prepare::cartridge_source(d, v)).find(|p| p.is_file()).unwrap_or(own)
}

/// Table tools on Android need the selected edition's own verified private
/// source, not a compatible sibling or a prepared game module. The desktop
/// keeps its established same-config DS fallback and 3DS linked dump lookup.
pub(crate) fn table_cartridge_of(d: &paths::Paths, v: &cartridge::Version) -> Result<PathBuf, String> {
    #[cfg(target_os = "android")]
    { let _ = d; crate::mobile::cartridge_source(v).ok_or_else(|| fail("editor.cartridgeNotLinked").into()) }
    #[cfg(not(target_os = "android"))]
    {
        if v.is_3ds() { cartridge_3ds::resolve_dump(d, v).ok_or_else(|| fail("editor.noCartridge").into()) }
        else { Ok(cartridge_file_of(d, v)) }
    }
}
