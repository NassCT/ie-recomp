//! The Rust side of the launcher (roadmap 2.3.e-4): reads the installed game's files
//! (saves, screenshots, mods, then the cartridge) and starts the game.

pub mod account;
pub mod android;
pub mod apk;
pub mod art;
pub mod art_large;
pub mod avatar;
pub mod backups;
pub mod cartridge;
pub mod cartridge_3ds;
pub mod catalog;
pub mod cli;
pub mod cloud;
#[cfg(not(target_os = "android"))]
pub mod desktop_layout;
mod commands;
mod online_close;
pub mod editor;
pub mod randomizer;
pub mod randomizer_3ds;
pub mod editor_3ds;
pub mod editor_3ds_tables;
pub mod error;
pub mod game;
pub mod game_font;
pub mod host_env;
mod discord;
mod game_settings;
pub mod migrate;
mod migration_copy;
pub mod mods;
#[cfg(target_os = "android")]
mod mobile;
#[cfg(any(target_os = "android", all(test, unix)))]
mod mobile_lease;
#[cfg(any(target_os = "android", all(test, target_os = "linux")))]
mod mobile_storage;
#[cfg(any(target_os = "android", test))]
mod preparation_provenance;
#[cfg(any(target_os = "android", test))]
mod preparation_measurement;
pub mod music;
#[cfg(any(target_os = "android", test))]
mod music_asset;
#[cfg(any(target_os = "android", test))]
mod saf_document;
#[cfg(any(target_os = "android", all(test, target_os = "linux")))]
mod mobile_gallery;
pub mod native_mods;
pub mod name_pictures;
pub mod nds;
pub mod crash_report;
pub mod kit_trial;
mod disk_space;
mod object_cache;
pub mod dump_check;
pub mod one_at_a_time;
#[cfg(target_os = "linux")]
pub mod appimage;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub mod linux_compiler;
pub mod online_autosave;
pub mod online_tunnel;
pub mod paths;
pub mod phone_send;
#[cfg(target_os = "linux")]
mod player;
mod patience;
pub mod prepare;
pub mod prepare_3ds;
mod ready_engine;
#[cfg(any(windows, test))]
mod toolchain_parts;
pub mod process;
pub mod rename;
pub mod report;
pub mod save_edit;
pub mod save_repair;
pub mod saves;
pub mod saves_3ds;
pub mod settings;
pub mod shared_team;
mod shared_team_ie3;
pub mod shots;
pub mod states;
pub mod table_rows;
mod train;
pub mod updates;
#[cfg(target_os = "linux")]
mod webview_guard;
pub mod window;
pub mod world;

pub(crate) use commands::*;
use std::path::PathBuf;
use error::fail;
use tauri::{Emitter, Manager};

/// For the `save_info` example and the tests.
pub fn list_saves_in(dir: &std::path::Path) -> Vec<saves::SaveFile> {
    saves::list(dir)
}

/// The player's folders (paths.rs, decision 0005).
fn dirs() -> paths::Paths {
    paths::Paths::system()
}

/// The player's data folder: settings, saves, mods.
fn root() -> PathBuf {
    dirs().data
}

/// Exclusive launcher operations: running game, preparation, Android export, and updates (process.rs).
static OPS: process::Ops = process::Ops::new();

/// The game is running (started by this launcher).
fn game_running() -> bool {
    OPS.game.running()
}

/// Offloads a blocking filesystem, ZIP, or ROM operation onto Tauri's blocking thread pool.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Offloads a blocking query onto Tauri's blocking thread pool, falling back to `T::default()`.
async fn blocking_or_default<T: Default + Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    tauri::async_runtime::spawn_blocking(f).await.unwrap_or_default()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    if !appimage::watched(&dirs()) {
        return;
    }
    #[cfg(not(target_os = "android"))]
    desktop_layout::prepare_requested();
    // Held until the launcher closes.
    #[cfg(not(target_os = "android"))]
    let Some(_only_window) = one_at_a_time::first_window(&dirs(), std::time::Duration::from_secs(5)) else { return };
    // The icon clicked again while it is open, or minimised: this window, not a second one. Answered from the start, before
    // a slow PC has the window ready.
    #[cfg(not(target_os = "android"))]
    static OPENED: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();
    #[cfg(not(target_os = "android"))]
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_millis(250));
        if one_at_a_time::called(&dirs()) {
            if let Some(w) = OPENED.get().and_then(|app| app.get_webview_window("main")) {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }
    });
    let builder = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(mobile::init());
    #[cfg(not(target_os = "android"))]
    let builder = builder.on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    if online_close_should_hold() {
                        api.prevent_close();
                        let _ = window.emit("online-close-requested", ());
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                }
            }
        });
    builder
        .setup(|app| {
            #[cfg(target_os = "android")]
            {
                // Android already owns the single native WebView activity.
                // Keep its settings within private app storage; never start
                // desktop helper processes or migrate the user's installed games.
                // PathPlugin.getDataDir returns Context.dataDir, not Context.filesDir.
                let storage = app.path().data_dir()?.join("files").join("mobile-ui");
                std::fs::create_dir_all(&storage)?;
                paths::set_mobile_storage(storage);
                // Gallery assets are granted one checked file at a time,
                // after the edition and its private folder have been verified.
                return Ok(());
            }
            #[cfg(not(target_os = "android"))]
            {
            // The window (tauri.conf.json, "create": false): the development launcher's web view
            // keeps its data apart from the installed one's (paths.rs), and a catalog's in its
            // data folder (catalog.rs).
            let config = &app.config().app.windows[0];
            let mut window = tauri::WebviewWindowBuilder::from_config(app.handle(), config)?;
            // Its size: a share of the screen (window.rs); Tauri centres it on the work area.
            if let Some((w, h)) = window::initial_size(app.handle(), config) {
                window = window.inner_size(w, h);
            }
            // The very first start: the page then opens in the PC's language (src/i18n/index.ts).
            if paths::first_start(&root()) {
                window = window.initialization_script("window.__ieFirstStart = true;");
            }
            if paths::dev_mode() || catalog::managed() {
                window = window.data_directory(dirs().webview());
            } else if let Some(line) = dirs::data_local_dir().and_then(|l| paths::remove_old_webview(&l)) {
                paths::startup_log(&dirs(), &line);
            }
            let _window = window.build()?;
            // Linux: a web process that ends on its own reloads the page (webview_guard.rs).
            #[cfg(target_os = "linux")]
            let _ = _window.with_webview(|w| webview_guard::watch(&w.inner()));
            let _ = OPENED.set(app.handle().clone());
            let d = dirs();
            updates::cleanup_old_exe(&d);
            updates::finish_kit_swap(&d);
            // A portable copy says so in the log at startup (it never updates itself).
            #[cfg(target_os = "linux")]
            let replaces_itself = appimage::here().is_some();
            #[cfg(not(target_os = "linux"))]
            let replaces_itself = false;
            let _ = !replaces_itself && updates::portable();
            // Sync any dev kit and load kit version metadata before renaming old files or picking
            // the active version, so stems renamed by the kit are recognised at startup.
            sync_dev_kit();
            let _ = prepare::Sdk::open(prepare::sdk_dir(&d));
            // The files of older versions get their version's name (rename.rs), before anything
            // reads them.
            rename::at_startup(&d);
            // The version shown: the one played last (before anything reads the player's files).
            game::set_version(prepare::pick_version(&d));
            let join = app.handle().clone();
            discord::start(move || {
                let _ = join.emit("discord-join", ());
            });
            // The interface may show the game's screenshots (and only them) through the asset: protocol.
            let _ = app.asset_protocol_scope().allow_directory(dirs().shots, false);
            let _ = app.asset_protocol_scope().allow_directory(dirs().shots.join(".deleted"), false);
            // And the illustrations read from the cartridge (art.rs). A cartridge prepared by an
            // older launcher, without them: they are read now, in the background.
            for v in cartridge::versions() {
                let _ = app.asset_protocol_scope().allow_directory(d.art_of(v), true);
                // The WebView may have requested an icon during startup before
                // its verified grouped artwork copy became active. Both known
                // legacy artwork paths remain read-only valid sources.
                if !d.single {
                    for old in [d.legacy_art_of(v), d.old_art_of(v)] {
                        if std::fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) {
                            let _ = app.asset_protocol_scope().allow_directory(old, true);
                        }
                    }
                }
            }
            // And the quick saves' pictures (`.state.png`, in `savestates/` and its `mods-*/`).
            let _ = app.asset_protocol_scope().allow_directory(dirs().data.join("savestates"), true);
            // And the track of music being played, decoded from the cartridge (music.rs).
            let _ = app.asset_protocol_scope().allow_directory(dirs().music(), false);
            // And the home page's pictures chosen by the player (`background`).
            let _ = app.asset_protocol_scope().allow_directory(dirs().backgrounds(), false);
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let d = dirs();
                sync_builtin_mods(&d);
                let current = game::version();
                // The stills of the version shown, and the icon of every version whose
                // cartridge was given (the game menu shows them all).
                let meta_cache = d.cartridge_meta();
                let mut written = false;
                for v in cartridge::versions() {
                    if v.is_3ds() {
                        if let Some(dump) = cartridge_3ds::resolve_dump(&d, v) {
                            let _ = cartridge::identify_cached(&meta_cache, &dump);
                        }
                    } else {
                        let rom = prepare::cartridge_copy(&d, v);
                        if rom.is_file() {
                            let _ = cartridge::identify_cached(&meta_cache, &rom);
                        }
                    }
                    written |= backfill_version_art(&d, v, v.code == current.code);
                }
                if written {
                    use tauri::Emitter;
                    let _ = handle.emit("art-ready", ());
                }
            });
            Ok(())
            }
        })
        .invoke_handler(tauri::generate_handler![version, list_saves, current_save, play, game_launch_status, list_shots, delete_shot, list_deleted_shots, restore_shot, copy_shot, open_folder, open_link, list_mods, set_mod_enabled, move_mod, list_deleted_mods, restore_mod, import_save, duplicate_save, rename_save, export_save, delete_save, list_deleted_saves, restore_save, list_damaged_saves, repair_save, list_states, states_lost_by_update, delete_state, install_mod, uninstall_mod, backup_settings, set_backup_settings, mobile_storage_snapshot, launcher_settings, set_launcher_settings, settings_damaged, rebuild_game, list_backups, restore_backup, inventory_install, import_install, folders, audit_runtime_layout, readiness, kit3ds_status, prepare_status, prepare_game, cancel_prepare, update_status, update, page_up, page_settled, failed_start, kit_go_back, crash_report, browse_files, download_path, damaged_copy, damaged_copy_told, game_settings, set_game_settings, art_dir, art_large, background, music_list, music_track, music_native, player_load, player_set, player_seek, player_status, discord_text, editor_data, world_data, world_map, world_faces, world_kits, world_scene, world_scene_sound, randomizer_generate, randomizer_spoiler, editor_3ds_data, editor_3ds_save, editor_save, save_edit_read, save_edit_write, shared_teams, export_shared_team, add_shared_team, remove_shared_team, set_translation, versions, set_version, list_logs, read_log, export_log, copy_log, report_info, load_picture, send_report, save_report, android_status, android_licence, android_accept_licence, android_build, android_cancel, phone_offer_open, phone_offer_live, phone_offer_close, is_mobile_launcher, mobile_receive_modules, mobile_cancel_transfer, mobile_link_cartridge, mobile_preparation_notices, mobile_preparation_notice, account_status, mobile_account_consent, set_mobile_account_consent, account_sign_in, account_cancel_sign_in, account_resend_verification, account_logout, account_set_age, account_consents, account_accept_consent, account_sanctions, account_appeal_sanction, account_open_legal, account_devices, account_remove_device, account_delete, account_cancel_deletion, account_totp_setup, account_totp_enable, cloud_overview, cloud_push, cloud_pull, cloud_resolve_conflict, cloud_delete_remote, cloud_sync_all, online_set_game, online_status, online_live_matches, online_leaderboard, online_my_matches, online_friends, online_send_friend_request, online_accept_friend_request, online_remove_friend, online_my_club, online_create_club, online_join_club, online_leave_club, online_find_clubs, online_set_club_role, online_kick_club_member, online_blocks, online_unblock, online_characters, online_choose_character, online_delete_character, online_restore_character, online_my_trades, online_my_coop_milestones, online_character_me, online_create_character, online_set_look, online_set_avatar, avatar_catalog, avatar_preview, look_faces, online_preferences, online_set_preferences, online_queue_join, online_queue_status, online_queue_leave, online_request_ticket, online_play, online_save_progress, online_close_approved, online_submit_report, game_font, export_mod])
        .run(tauri::generate_context!())
        .expect("could not start the launcher");
}
