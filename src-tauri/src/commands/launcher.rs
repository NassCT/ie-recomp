//! The launcher itself: its settings, its folders, the game's settings file, the Discord text.

use super::*;

/// The game's settings kept by the launcher ("section.key" → value).
#[tauri::command]
pub(crate) fn game_settings(expected_code: Option<String>) -> Result<std::collections::BTreeMap<String, String>, String> {
    #[cfg(target_os = "android")]
    return crate::mobile::settings_snapshot(expected_code.as_deref())?.read();
    #[cfg(not(target_os = "android"))]
    {
        let current = game::version();
        if expected_code.as_deref().is_some_and(|code| code != current.code) { return Err(fail("settings.editionChanged").into()); }
        Ok(with_train(game_settings::read_for(&root(), current), current))
    }
}

/// Changes some of the game's settings; returns them all. A queued write may
/// never silently target a different edition selected while the UI was waiting.
#[tauri::command]
pub(crate) fn set_game_settings(changes: std::collections::BTreeMap<String, String>, expected_code: Option<String>) -> Result<std::collections::BTreeMap<String, String>, String> {
    #[cfg(target_os = "android")]
    {
        let (_guard, snapshot) = crate::mobile::reserve_settings_snapshot(expected_code.as_deref())?;
        return snapshot.write(&changes);
    }
    #[cfg(not(target_os = "android"))]
    {
        static SETTINGS_WRITES: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _lock = SETTINGS_WRITES.lock().unwrap_or_else(|e| e.into_inner());
        let current = game::version();
        if expected_code.as_deref().is_some_and(|code| code != current.code) { return Err(fail("settings.editionChanged").into()); }
        Ok(with_train(game_settings::write_for(&root(), current, &changes)?, current))
    }
}

/// What the page says of the other game of the train (train.rs), beside the settings and never written.
#[cfg(not(target_os = "android"))]
fn with_train(mut settings: std::collections::BTreeMap<String, String>, v: &cartridge::Version) -> std::collections::BTreeMap<String, String> {
    settings.insert("train.other".into(), crate::train::other_game(&dirs(), v).into());
    settings
}

/// The launcher's Discord presence text, in the player's language (discord.rs), the name of the
/// version shown ("Tempête de Glace") and the labels of its two buttons (server, get the game).
#[tauri::command]
pub(crate) fn discord_text(text: String, game: Option<String>, buttons: Option<[String; 2]>) {
    let mut game = game.unwrap_or_default();
    // The randomizer's seed beside the version played, so friends can play the same run.
    if let Some(seed) = (!game.is_empty()).then(|| randomizer::enabled_seed(&root(), game::version())).flatten() {
        game = discord_with_seed(&game, &seed);
    }
    discord::set_text(discord::Text { details: text, game, buttons: buttons.unwrap_or_default() });
}

/// "Inazuma Eleven 2 - Tempête de Feu · Randomizer hello" (Discord cuts a state at 128 bytes).
pub(crate) fn discord_with_seed(game: &str, seed: &str) -> String {
    let mut out = format!("{game} · Randomizer {seed}");
    while out.len() > 128 {
        out.pop();
    }
    out
}

#[tauri::command]
pub(crate) fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// How the launcher behaves (Settings › Launcher).
#[tauri::command]
pub(crate) fn launcher_settings() -> settings::Launcher {
    #[cfg(target_os = "android")]
    if let Some(d) = paths::mobile_storage() { return settings::load(d).launcher; }
    let d = dirs();
    // The game's Pause menu may have changed the theme while the launcher was closed.
    if let Err(e) = settings::theme_from_game(&d.data) {
        eprintln!("[settings] {e}");
    }
    settings::load(&d.data).launcher
}

/// A settings file found damaged at startup: the error to show, once.
#[tauri::command]
pub(crate) fn settings_damaged() -> Option<String> {
    settings::damaged_notice()
}

#[tauri::command]
pub(crate) fn set_launcher_settings(conf: settings::Launcher) -> Result<(), String> {
    #[cfg(target_os = "android")]
    return crate::mobile::set_launcher_preferences(conf);
    #[cfg(not(target_os = "android"))]
    {
    let d = dirs();
    let mut s = settings::load(&d.data);
    s.launcher = conf;
    settings::save(&d.data, &s)
    }
}

/// Prepares the game again (Settings › Launcher): its data are read again from the cartridge
/// copy when there is one, and its code rebuilt. Only marks it; the interface then shows the
/// preparation, which starts on its own (`readiness` answers `needsBuild`).
#[tauri::command]
pub(crate) async fn rebuild_game() -> Result<(), String> {
    #[cfg(target_os = "android")]
    // Android preparation requires picking the player's source cartridge again.
    return Err(fail("prepare.cartridgeMissing").into());
    #[cfg(not(target_os = "android"))]
    blocking(|| {
        OPS.check_idle("prepare.closeGame", "prepare.alreadyRunning").map_err(fail)?;
        let d = dirs();
        let v = game::version();
        // Asked for when something is wrong: nothing compiled before is trusted.
        crate::object_cache::forget(&d.local);
        if v.is_3ds() {
            prepare_3ds::Sdk3ds::open(prepare_3ds::sdk_dir(&d)).ok_or(fail("prepare.noGameKit"))?;
            let _ = std::fs::remove_file(prepare_3ds::stamp_file(&d, v));
            return Ok(());
        }
        prepare::Sdk::open(prepare::sdk_dir(&d)).ok_or(fail("prepare.noKit"))?;
        // The data pack is made again from the copy; without the copy, it is kept.
        if prepare::cartridge_copy(&d, v).is_file() {
            let _ = std::fs::remove_file(prepare::pak(&d, v));
        }
        prepare::forget_build(&d);
        Ok(())
    })
    .await
}

/// The player's folders, for Settings > Folders.
#[derive(serde::Serialize)]
pub(crate) struct Folders {
    pub(crate) data: String,
    pub(crate) shots: String,
    pub(crate) game: String,
    pub(crate) artwork: Option<String>,
    pub(crate) cartridge: Option<String>,
    /// Only for an explicitly overridden desktop data directory.
    #[serde(rename = "layoutStatus", skip_serializing_if = "Option::is_none")]
    pub(crate) layout_status: Option<&'static str>,
}

#[tauri::command]
pub(crate) fn folders() -> Folders {
    let d = dirs();
    #[cfg(not(target_os = "android"))]
    let layout_status = crate::desktop_layout::override_status().map(|status| status.as_str());
    #[cfg(target_os = "android")]
    let layout_status = None;
    Folders {
        data: d.data.display().to_string(),
        shots: d.shots.display().to_string(),
        game: d.game().display().to_string(),
        artwork: (!cfg!(target_os = "android")).then(|| d.art_of(game::version()).display().to_string()),
        cartridge: (!cfg!(target_os = "android")).then(|| d.cartridge().display().to_string()),
        layout_status,
    }
}

/// A bounded, read-only audit of executable entries at the desktop roots.
/// No preparation, layout activation, cleanup or traversal of player saves.
#[tauri::command]
pub(crate) async fn audit_runtime_layout() -> Option<serde_json::Value> {
    #[cfg(not(target_os = "android"))]
    {
        blocking_or_default(|| {
            static AUDIT: std::sync::Mutex<()> = std::sync::Mutex::new(());
            let _guard = AUDIT.try_lock().ok()?;
            serde_json::to_value(crate::desktop_layout::audit_runtime(&dirs())).ok()
        }).await
    }
    #[cfg(target_os = "android")]
    { None } // Android uses the existing private module/storage inventory.
}

/// Read-only inventory of an old installation before the player confirms its import.
#[tauri::command]
pub(crate) async fn inventory_install(path: String) -> Result<migrate::Inventory, String> {
    #[cfg(target_os = "android")]
    { let _ = path; return Err(fail("migrate.notAnInstall").into()); }
    #[cfg(not(target_os = "android"))]
    blocking(move || {
        OPS.check_idle("prepare.closeGame", "prepare.alreadyRunning").map_err(fail)?;
        migrate::inventory(&dirs(), std::path::Path::new(&path))
    }).await
}

/// Copy the reviewed inventory, rechecking all fingerprints and refusing any replacement.
#[tauri::command]
pub(crate) async fn import_install(path: String, token: String) -> Result<migrate::Report, String> {
    #[cfg(target_os = "android")]
    { let _ = (path, token); return Err(fail("migrate.notAnInstall").into()); }
    #[cfg(not(target_os = "android"))]
    blocking(move || {
        let _guard = OPS.start_prepare().map_err(fail)?;
        // A cloud save still being put in place: finished first, the import could take its name.
        crate::cloud::recover_pending_bundle(&dirs().saves())?;
        migrate::import_reviewed(&dirs(), std::path::Path::new(&path), &token)
    }).await
}

/// Opens one of the player's folders in the file explorer: `shots`, `saves`, `mods`, `backups`,
/// `logs`, `data`, `game`, `artwork` or `cartridge` (actual prepared/runtime files and source data).
#[tauri::command]
pub(crate) fn open_folder(name: String) -> Result<(), String> {
    match name.as_str() {
        "shots" => shots::open_folder(&dirs().shots),
        "saves" | "mods" | "backups" | "logs" => shots::open_folder(&root().join(name)),
        "data" => shots::open_folder(&dirs().data),
        "game" => shots::open_folder(&dirs().game()),
        #[cfg(not(target_os = "android"))]
        "artwork" => shots::open_folder(&dirs().art_of(game::version())),
        #[cfg(not(target_os = "android"))]
        "cartridge" => shots::open_folder(&dirs().cartridge()),
        "android" => {
            let dir = android::output_dir(&dirs());
            let _ = std::fs::create_dir_all(&dir);
            shots::open_folder(&dir)
        }
        _ => Err(fail("folders.unknown").with("name", name).into()),
    }
}

/// The project's website, in the launcher's language when the site has it (English at the root).
fn site_page(lang: Option<&str>) -> &'static str {
    match lang {
        Some("fr") => "https://ierecomp.com/fr/",
        Some("it") => "https://ierecomp.com/it/",
        Some("ja") => "https://ierecomp.com/ja/",
        Some("es") => "https://ierecomp.com/es/",
        Some("de") => "https://ierecomp.com/de/",
        _ => "https://ierecomp.com/",
    }
}

/// Opens one of the project's pages in the browser: `site` (the website), `discord` (the
/// community server) or `releases` (the published versions, for the portable copies). Only known
/// names, so the interface cannot open any address.
#[tauri::command]
pub(crate) async fn open_link(app: tauri::AppHandle, name: String, lang: Option<String>) -> Result<(), String> {
    let url = match name.as_str() {
        "site" => site_page(lang.as_deref()),
        "discord" => discord::INVITE,
        "releases" => updates::RELEASES_PAGE,
        _ => return Err(fail("links.unknown").with("name", name).into()),
    };
    #[cfg(target_os = "android")]
    return crate::mobile::open_link(&app, url).await;
    #[cfg(not(target_os = "android"))]
    { let _ = app;
    let mut cmd = if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
    } else {
        std::process::Command::new("xdg-open")
    };
    cmd.arg(url);
    process::spawn_reaped(&mut cmd).map_err(|e| fail("links.openFailed").detail(e).into())
    }
}
