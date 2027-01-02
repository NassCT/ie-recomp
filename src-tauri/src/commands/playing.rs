//! Starting the game, on this computer.

use super::*;

/// The save the game will use (`[game] save` in `ie2firestorm.ini`).
#[tauri::command]
pub(crate) fn current_save(expected_code: Option<String>) -> Option<String> {
    let (v, d) = edition_paths(expected_code.as_deref()).ok()?;
    if v.is_3ds() {
        // The one in the edition's own folder (saves_3ds.rs).
        return saves_3ds::holds_game(&d.saves().join(v.stem), v).then(|| v.stem.to_string());
    }
    game::current_save_of(&d.data, v)
}

/// Only pass `NTR_RESTART_EXIT_CODE` when the launcher stays alive (`OnPlay::Stay` or
/// `OnPlay::Minimize`) so it can restart the game; never when `OnPlay::Close`.
pub(crate) fn configure_restart_env(cmd: &mut std::process::Command, on_play: settings::OnPlay) {
    if on_play == settings::OnPlay::Close {
        cmd.env_remove(process::RESTART_ENV);
    } else {
        cmd.env(process::RESTART_ENV, process::RESTART_CODE.to_string());
    }
}

/// Prevents console-subsystem game binaries from opening a stray console window on Windows
/// (closing that console kills the game with `0xC000013A`). Explicit stdout/stderr handles
/// redirected to the session log file stay wired, and SDL creates the game window normally.
#[cfg(windows)]
pub(crate) fn hide_console(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}

#[cfg(not(windows))]
pub(crate) fn hide_console(_cmd: &mut std::process::Command) {}

/// Starts the game with the chosen save; none: a new game in a new save file (`game::new_save`,
/// a free name: the existing saves are never touched). Returns the save used. Sends
/// `game-exited` to the interface when it closes. A save made by another cartridge (another
/// region or the other half of IE2) is refused with `saves.otherVersion` unless `force`: the
/// player chose « Play anyway ».
#[tauri::command]
pub(crate) async fn play(app: tauri::AppHandle, save: Option<String>, force: Option<bool>, expected_code: Option<String>) -> Result<String, String> {
    #[cfg(target_os = "android")]
    return mobile_play(app, save, force, expected_code).await;
    #[cfg(not(target_os = "android"))]
    blocking(move || {
        if let Some(s) = &save {
            if !saves::valid_name(s) {
                return Err(fail("saves.notASave").with("id", s).into());
            }
        }
        let (reserved, v, d) = {
            let _selection = PLAY_SELECTION.lock().unwrap_or_else(|e| e.into_inner());
            let v = game::version();
            game::require_edition(v, expected_code.as_deref())?;
            let reserved = OPS.reserve_game().map_err(fail)?;
            reserved.mark_launch();
            (reserved, v, dirs())
        };
        let root = d.data.clone();
        // A version never chosen through the menu (the one picked at start) gets its game's controls.
        if let Err(e) = game_settings::seed_shared(&root, v) {
            eprintln!("[settings] {e}");
        }
        if v.is_3ds() {
            return play_3ds(app, d, v, save, force.unwrap_or(false), reserved);
        }
        let mut app_settings = settings::load(&d.data);
        // Asked in the window first (« Play anyway »), unless the player turned the warning off.
        let force = force.unwrap_or(false) || !app_settings.launcher.warn_other_version;
        if let (Some(s), false) = (&save, force) {
            if let Some(code) = saves::other_version(&d.saves(), s, v.code) {
                let of = cartridge::version_of_save(&code);
                return Err(fail("saves.otherVersion")
                    .with("game", of.map_or("Inazuma Eleven", |o| o.title))
                    .with("region", of.map_or("", |o| o.region))
                    .with("code", &code)
                    .with("version", of.map_or(code.as_str(), |o| o.code))
                    .with("current", v.code)
                    .into());
            }
        }
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d));
        let exe = prepare::exe_of(&d, sdk.as_ref(), v);
        if !exe.is_file() {
            return Err(fail("game.notFound").with("path", exe.display()).into());
        }
        // Started by a window closed since, or by a game catalog: two games at once would write over each other's save.
        if prepare::program_open(&exe) {
            return Err(fail("game.alreadyRunning").into());
        }
        cloud::recover_pending_bundle(&d.saves())?;
        sync_builtin_mods_with(&d, &mut app_settings); // a kit update may bring new ones
        // A safety copy before playing (decision 0005); a failure does not prevent playing.
        let conf = app_settings.backups;
        if let (true, Some(save)) = (conf.enabled, &save) {
            let dir = d.backups();
            if let Err(e) = backups::backup_save(&dir, &d.saves(), save) {
                eprintln!("[backups] {e}");
            }
            let _ = backups::backup_states(&dir, &d.data.join("savestates"));
            backups::recycle(&dir, &conf);
        }
        let chosen = match &save {
            Some(s) => game::choose_save_of(&root, s, v).map(|()| s.clone()),
            None => game::new_save_of(&root, v),
        };
        // A save played with a randomizer mod keeps its seed (a badge in the saves).
        if let (Ok(name), Some(seed)) = (&chosen, randomizer::enabled_seed(&root, v)) {
            if let Err(e) = saves::write_randomizer(&d.saves().join(name), &seed) {
                eprintln!("[randomizer] {e}");
            }
        }
        let (mut spawn, exe_shown, log) = ds_spawner(&d, v, sdk.as_ref(), &app_settings, exe, |_| Ok(()));
        let on_play = app_settings.launcher.on_play;
        let started = chosen.and_then(|name| spawn().map(|c| (c, name)).map_err(|e| fail("game.launchFailed").with("path", exe_shown.display()).detail(e).into()));
        let (child, name) = started?;
        finish_play(app, on_play, reserved, child, spawn, log, None);
        Ok(name)
    })
    .await
}

/// Builds the DS game's process (its data pack, folders, settings file for old kits, diagnostic
/// mode, log), for solo play and online play alike. `extra` adds what one launch needs on top
/// (online: the save path, the tunnel address and a fresh ticket); it runs again on each restart
/// asked from the pause menu.
pub(crate) fn ds_spawner(
    d: &paths::Paths,
    v: &'static cartridge::Version,
    sdk: Option<&prepare::Sdk>,
    app_settings: &settings::Settings,
    exe: PathBuf,
    mut extra: impl FnMut(&mut std::process::Command) -> std::io::Result<()> + Send + 'static,
) -> (impl FnMut() -> std::io::Result<std::process::Child> + Send + 'static, PathBuf, Option<PathBuf>) {
    // The launcher and our menus in the game share one theme.
    if let Err(e) = settings::theme_to_game(&d.data, v) {
        eprintln!("[settings] {e}");
    }
    // The version's data pack says which version the game plays (ie2firestorm.pak, ie2blizzard.pak).
    let pak = prepare::pak(d, v);
    // A game built from a kit older than the version's file names (ie2firestorm.ini) still
    // reads ie2.ini: it is given the version's settings file instead.
    let old_kit = sdk.is_some_and(|s| !s.version_files);
    // The game's output goes to a log for the bug reports (report.rs); with the diagnostic mode
    // (Settings › Advanced), the game writes its detailed logs too.
    let diagnostic = app_settings.launcher.diagnostic;
    let on_play = app_settings.launcher.on_play;
    let header = report::header(env!("CARGO_PKG_VERSION"), sdk.map(|s| s.version.as_str()), v, diagnostic);
    let exe_shown = exe.clone();
    let log = report::create(&report::logs_dir(&d.data), v.stem, &header).map_err(|e| eprintln!("[logs] {e}")).ok();
    let log_file = log.as_ref().map(|(_, path)| path.clone());
    // Builds and starts the game's process; used again when the game asks to be restarted
    // from its pause menu (process::RESTART_ENV), so the session goes on with the same log.
    let game_dir = d.game();
    let (data_dir, shots_dir) = (d.data.clone(), d.shots.clone());
    let spawn = move || {
        let mut cmd = std::process::Command::new(&exe);
        // The player's environment, not the AppImage's (host_env.rs).
        host_env::apply(&mut cmd);
        cmd.arg(&pak).current_dir(&game_dir).env("NTR_DATA_DIR", &data_dir).env("NTR_SHOTS_DIR", &shots_dir);
        configure_restart_env(&mut cmd, on_play);
        if old_kit {
            cmd.env("NTR_CONFIG", game::ini(&data_dir));
        }
        if diagnostic {
            cmd.envs(report::DIAGNOSTIC_ENV.iter().copied());
        }
        if let Some((file, _)) = &log {
            if let (Ok(out), Ok(err)) = (file.try_clone(), file.try_clone()) {
                cmd.stdout(out).stderr(err);
            }
        }
        extra(&mut cmd)?;
        hide_console(&mut cmd);
        cmd.spawn()
    };
    (spawn, exe_shown, log_file)
}

/// Starts a 3DS game (Inazuma Eleven 3): resolves the dump path, backs up `<data>/saves/<stem>/`,
/// and runs `clockwork --play <dump>` with the launcher's environment and restart handling.
/// An edition's save made by another IE3 cartridge (its origin marker, `saves.rs`) is refused with
/// `saves.otherVersion` unless `force`, as on DS; otherwise this cartridge claims the save. The save
/// chosen takes the edition's own folder; none: a new game, the save there goes beside (saves_3ds.rs).
pub(crate) fn play_3ds(app: tauri::AppHandle, d: paths::Paths, v: &'static cartridge::Version, save: Option<String>, force: bool, reserved: process::Starting<'_>) -> Result<String, String> {
    let app_settings = settings::load(&d.data);
    // Asked in the window first (« Play anyway »), unless the player turned the warning off.
    if let (Some(id), true) = (&save, !force && app_settings.launcher.warn_other_version) {
        if let Some(code) = saves::other_version_3ds(&d.saves(), v, id) {
            let of = cartridge::version_of(&code);
            return Err(fail("saves.otherVersion")
                .with("game", of.map_or("Inazuma Eleven 3", |o| o.title))
                .with("region", of.map_or("", |o| o.region))
                .with("code", &code)
                .with("version", of.map_or(code.as_str(), |o| o.code))
                .with("current", v.code)
                .into());
        }
    }
    let exe = prepare_3ds::clockwork_exe(&d);
    if !exe.is_file() {
        return Err(fail("game.notFound").with("path", exe.display()).into());
    }
    let module = prepare_3ds::module_path(&d, v);
    if !module.is_file() {
        return Err(fail("game.notFound").with("path", module.display()).into());
    }
    let dump = cartridge_3ds::resolve_dump(&d, v).ok_or_else(|| fail("prepare.cartridgeMissing"))?;
    cloud::recover_pending_bundle(&d.saves())?;
    // Started outside this window, a game may be using the folders to move.
    let moves = save.as_deref().map_or_else(|| saves_3ds::holds_game(&d.saves().join(v.stem), v), |id| id != v.stem);
    if moves && prepare_3ds::game_open(&d) {
        return Err(fail("game.alreadyRunning").into());
    }
    let renames = match &save {
        Some(id) => saves_3ds::activate(&d.saves(), v, id)?,
        None => saves_3ds::make_room(&d.saves(), v)?,
    };
    if let Err(e) = cloud::relink(&d.data, &renames) {
        // A cloud save would be taken for another save's.
        saves_3ds::undo(&d.saves(), v, &renames);
        return Err(e);
    }
    if save.is_none() {
        saves_3ds::clear_never_saved(&d.saves(), v);
        cloud::forget_local(&d.data, v.stem)?;
    }
    if let Err(e) = saves::claim_ie3_origin(&d.saves(), v) {
        eprintln!("[saves] {e}");
    }
    let conf = app_settings.backups;
    if conf.enabled {
        let dir = d.backups();
        if let Err(e) = backups::backup_dir(&dir, &d.saves(), v.stem) {
            eprintln!("[backups] {e}");
        }
        // The quick saves too, as on DS (Settings › Saves, « copies of the quick saves »).
        let _ = backups::backup_states(&dir, &d.data.join("savestates"));
        backups::recycle(&dir, &conf);
    }
    // The save keeps the seed of the randomizer mod it is played with, as on DS.
    if let Some(seed) = randomizer::enabled_seed(&d.data, v) {
        if let Err(e) = saves::write_randomizer(&d.saves().join(v.stem), &seed) {
            eprintln!("[randomizer] {e}");
        }
    }
    let sdk3 = prepare_3ds::Sdk3ds::open(prepare_3ds::sdk_dir(&d));
    let diagnostic = app_settings.launcher.diagnostic;
    let on_play = app_settings.launcher.on_play;
    let header = report::header(env!("CARGO_PKG_VERSION"), sdk3.as_ref().map(|s| s.version.as_str()), v, diagnostic);
    let exe_shown = exe.clone();
    let log = report::create(&report::logs_dir(&d.data), v.stem, &header).map_err(|e| eprintln!("[logs] {e}")).ok();
    let log_file = log.as_ref().map(|(_, path)| path.clone());
    let game_dir = d.game();
    let mod_dir = prepare_3ds::module_dir(&d, v);
    let (data_dir, shots_dir) = (d.data.clone(), d.shots.clone());
    let config_path = game::ini_of(&data_dir, v);
    // The launcher and our menus in the game share one theme, as on DS.
    if let Err(e) = settings::theme_to_game(&d.data, v) {
        eprintln!("[settings] {e}");
    }
    let spawn = move || {
        let mut cmd = prepare_3ds::launch_command(&exe, &dump, &data_dir, &shots_dir, &config_path, &mod_dir, &game_dir, diagnostic);
        configure_restart_env(&mut cmd, on_play);
        if let Some((file, _)) = &log {
            if let (Ok(out), Ok(err)) = (file.try_clone(), file.try_clone()) {
                cmd.stdout(out).stderr(err);
            }
        }
        hide_console(&mut cmd);
        cmd.spawn()
    };
    let child = match spawn() {
        Ok(child) => child,
        Err(e) => {
            // Not played: the saves keep the names the window shows.
            saves_3ds::undo(&d.saves(), v, &renames);
            let back: saves_3ds::Renames = renames.into_iter().map(|(from, to)| (to, from)).collect();
            if let Err(e) = cloud::relink(&d.data, &back) {
                eprintln!("[cloud] {e}");
            }
            return Err(fail("game.launchFailed").with("path", exe_shown.display()).detail(e).into());
        }
    };
    finish_play(app, on_play, reserved, child, spawn, log_file, None);
    Ok(v.stem.to_string())
}

/// What runs once the game has closed (launched from the launcher).
pub(crate) type OnGameExit = Box<dyn FnOnce(&tauri::AppHandle) + Send>;

pub(crate) fn finish_play(
    app: tauri::AppHandle,
    on_play: settings::OnPlay,
    reserved: process::Starting<'_>,
    child: std::process::Child,
    spawn: impl FnMut() -> std::io::Result<std::process::Child> + Send + 'static,
    log: Option<PathBuf>,
    on_exit: Option<OnGameExit>,
) {
    // Capture while the launch reservation still owns this edition.
    let (data, played) = (root(), game::version());
    let started = std::time::Instant::now();
    OPS.game.started_followed(reserved, child);
    discord::set_game_running(true); // the game shows its own presence
    let window = app.get_webview_window("main");
    match (on_play, &window) {
        (settings::OnPlay::Minimize, Some(w)) => {
            #[cfg(not(target_os = "android"))]
            let _ = w.minimize();
        }
        (settings::OnPlay::Close, _) => {
            if on_exit.is_none() {
                kit_trial::leaves(&dirs(), played, log.as_deref());
            }
            // The game goes on alone; the answer reaches the interface first.
            let quit = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(400));
                quit.exit(0);
            });
        }
        _ => {}
    }
    std::thread::spawn(move || {
        let code = OPS.game.follow(spawn);
        if let Some(log) = &log {
            report::note_unexpected_end(log, code);
        }
        discord::set_game_running(false);
        // Online, a game may also leave because of the server.
        let trouble = if on_exit.is_none() { kit_trial::ended(&dirs(), played, started.elapsed(), code) } else { None };
        if let Some(done) = on_exit {
            done(&app);
        }
        // Controls and button icons changed in the pause menu go to the game's other versions.
        if let Err(e) = game_settings::sync_shared(&data, played) {
            eprintln!("[settings] {e}");
        }
        if let Err(e) = settings::theme_from_game(&data) {
            eprintln!("[settings] {e}");
        }
        if let Some(w) = &window {
            #[cfg(not(target_os = "android"))]
            if on_play == settings::OnPlay::Minimize {
                let _ = w.unminimize();
            }
            // A controller only acts in the window in front (src/lib/nav.ts).
            let _ = w.set_focus();
        }
        let _ = app.emit("game-exited", code);
        if let Some(t) = trouble {
            let _ = app.emit("game-failed-start", t);
        }
    });
}

/// Android has a native activity, not a desktop child process. Its separate
/// settings/data roots need their own launch transaction.
#[cfg(target_os = "android")]
async fn mobile_play(app: tauri::AppHandle, save: Option<String>, force: Option<bool>, expected_code: Option<String>) -> Result<String, String> {
    let (guard, v) = crate::mobile::reserve_play_expected(expected_code.as_deref())?;
    let launch = crate::mobile::LaunchWatch::start(&app);
    let data = paths::mobile_game_storage(v).ok_or(fail("android.gameNotReady"))?;
    let mut game_prefs = crate::game_settings::mobile_sync::MobileSettings::for_android(&data, v)?;
    if crate::mobile::game_running(&app).await? { return Err(fail("game.alreadyRunning").into()); }
    let d = paths::Paths::single(data.clone());
    cloud::recover_pending_bundle(&d.saves())?;
    let global = paths::mobile_storage().map(settings::load).unwrap_or_default();
    let warning = !force.unwrap_or(false) && global.launcher.warn_other_version;
    if let Some(id) = &save {
        if !v.is_3ds() && !saves::valid_name(id) { return Err(fail("saves.notASave").with("id", id).into()); }
        if warning {
            let other = if v.is_3ds() { saves::other_version_3ds(&d.saves(), v, id) }
                        else { saves::other_version(&d.saves(), id, v.code) };
            if let Some(code) = other {
                let of = cartridge::version_of(&code).or_else(|| cartridge::version_of_save(&code));
                return Err(fail("saves.otherVersion").with("game", of.map_or("Inazuma Eleven", |o| o.title))
                    .with("region", of.map_or("", |o| o.region)).with("code", &code)
                    .with("version", of.map_or(code.as_str(), |o| o.code)).with("current", v.code).into());
            }
        }
    }
    if game_prefs.seed().is_err() { eprintln!("[settings] Could not seed game preferences"); }
    let conf = settings::load(&data).backups;
    let mut renames = saves_3ds::Renames::new();
    let chosen = if v.is_3ds() {
        // Exactly the desktop save-folder transaction: never start a fresh
        // game over the active save. A cancelled Android picker restores it.
        renames = if let Some(id) = &save { saves_3ds::activate(&d.saves(), v, id)? }
            else { saves_3ds::make_room(&d.saves(), v)? };
        if let Err(e) = cloud::relink(&data, &renames) {
            saves_3ds::undo(&d.saves(), v, &renames);
            return Err(e);
        }
        if save.is_none() {
            saves_3ds::clear_never_saved(&d.saves(), v);
            if let Err(e) = cloud::forget_local(&data, v.stem) {
                saves_3ds::undo(&d.saves(), v, &renames);
                let reverse: Vec<_> = renames.iter().map(|(from,to)| (to.clone(), from.clone())).collect();
                let _ = cloud::relink(&data, &reverse);
                return Err(e);
            }
        }
        if conf.enabled {
            let _ = backups::backup_dir(&d.backups(), &d.saves(), v.stem);
            let _ = backups::backup_states(&d.backups(), &data.join("savestates"));
            backups::recycle(&d.backups(), &conf);
        }
        v.stem.to_string()
    } else if let Some(name) = save.as_deref() {
        if conf.enabled {
            let _ = backups::backup_save(&d.backups(), &d.saves(), name);
            let _ = backups::backup_states(&d.backups(), &data.join("savestates"));
            backups::recycle(&d.backups(), &conf);
        }
        game::choose_save_of(&data, name, v)?;
        name.to_string()
    } else {
        game::new_save_of(&data, v)?
    };
    // One launcher theme, including the actual game's modern menus;
    // the user's accessibility preferences remain local and unaltered.
    let _ = crate::mobile::theme_before_play(&data, v, global.launcher.theme);
    if game_prefs.remember_before_play().is_err() { eprintln!("[settings] Could not read game preferences"); }
    if let Err(e) = crate::mobile::launch(&app, v.code, global.launcher.diagnostic).await {
        if v.is_3ds() && !renames.is_empty() {
            saves_3ds::undo(&d.saves(), v, &renames);
            let reverse: Vec<_> = renames.iter().map(|(from,to)| (to.clone(), from.clone())).collect();
            let _ = cloud::relink(&data, &reverse);
        }
        return Err(e);
    }
    if v.is_3ds() { let _ = saves::claim_ie3_origin(&d.saves(), v); }
    if let Some(seed) = randomizer::enabled_seed(&data, v) {
        let _ = saves::write_randomizer(&d.saves().join(&chosen), &seed);
    }
    crate::mobile::follow_game(app, guard, false, Some(game_prefs), launch);
    return Ok(chosen);
}

/// This status describes a real child process or Android activity lease, not
/// an optimistic UI flag or a promise that gameplay has finished loading.
#[tauri::command]
pub(crate) async fn game_launch_status(app: tauri::AppHandle) -> &'static str {
    #[cfg(target_os = "android")]
    return crate::mobile::launch_status(&app).await;
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        OPS.game.launch_status()
    }
}
