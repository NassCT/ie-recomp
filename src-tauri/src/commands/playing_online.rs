//! « Play online »: checks, queue, ticket, the game, then the save sent back.

use super::*;

/// Where online play keeps a character's save: `<data>/online/<code>-<character>.sav`, apart from
/// the solo saves (never listed, imported or synced as a solo save; the server holds the reference
/// copy). One file per character: a new character never starts from another one's save.
pub(crate) fn online_save_path(data: &std::path::Path, code: &str, character_id: &str) -> PathBuf {
    let id: String = character_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect();
    data.join("online").join(format!("{code}-{id}.sav"))
}

/// The engine's developer inputs that would play, speed up or change the game: whatever started
/// the launcher does not hand them to an online game. A local test server (plain HTTP) keeps them.
const DEV_INPUTS: &[&str] = &[
    "NTR_INPUT", "NTR_BOT_TO", "NTR_BOT_FROM", "NTR_REPLAY", "NTR_FAST", "NTR_FAST_FORWARD", "NTR_REWIND", "NTR_STALL", "NTR_POKE",
    "NTR_BENCHMARK", "NTR_BUTTON_PLAY", "NTR_RESET_PARAMETER", "NTR_GAME_FILES", "NTR_MODS", "NTR_STATE_SAVE", "NTR_STATE_LOAD",
];

fn without_dev_inputs(cmd: &mut std::process::Command) {
    for name in DEV_INPUTS {
        cmd.env_remove(name);
    }
}

/// What « Play online » did: the game started, or the server is full and the player waits.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OnlinePlayState {
    /// `started` or `queued`.
    pub(crate) status: String,
    pub(crate) scope: Option<OnlineSaveScope>,
    pub(crate) position: Option<usize>,
    pub(crate) queue_len: Option<usize>,
    pub(crate) online_players: Option<usize>,
    pub(crate) max_players: Option<usize>,
    pub(crate) estimated_wait_secs: Option<u64>,
}

/// A process-local, monotone launch identity. The character ID is already
/// unique on the server; neither account IDs nor bearer/ticket secrets belong
/// in status events or on disk.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OnlineSaveScope {
    pub(crate) game: &'static str,
    pub(crate) character_id: String,
    pub(crate) session_id: u32,
}

static ONLINE_SESSION_ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn next_online_scope(game: &'static str, character_id: &str) -> Result<OnlineSaveScope, String> {
    use std::sync::atomic::Ordering;
    #[allow(deprecated)] // its new name, try_update, is not in the older compilers yet
    let previous = ONLINE_SESSION_ID.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_add(1))
        .map_err(|_| account::api_err("account.errors.badResponse", "Online session counter exhausted"))?;
    Ok(OnlineSaveScope { game, character_id: character_id.to_string(), session_id: previous + 1 })
}

/// Result of sending the online save back after a session.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OnlineSaveResult {
    pub(crate) ok: bool,
    /// Nothing changed or nothing to send (a new game quit before its first save).
    pub(crate) unchanged: bool,
    pub(crate) version: Option<i32>,
    pub(crate) error: Option<String>,
    /// The server asked to wait (`429`): the launcher tries again after this many seconds.
    pub(crate) retry_in_secs: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OnlineSaveSnapshot {
    pub(crate) scope: OnlineSaveScope,
    /// Monotone within the launch, so an IPC read cannot replace a newer event.
    pub(crate) revision: u32,
    #[serde(flatten)]
    pub(crate) progress: online_autosave::Progress,
    /// Also retained in memory in case the game finishes before the launch
    /// receipt reaches the UI. Never reconstruct success from a missed event.
    pub(crate) final_result: Option<OnlineSaveResult>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct OnlineSaveSynced {
    scope: OnlineSaveScope,
    revision: u32,
    #[serde(flatten)]
    result: OnlineSaveResult,
}

/// Only the current or last launch's scoped snapshot, never persisted.
static ONLINE_SAVE: std::sync::Mutex<Option<OnlineSaveSnapshot>> = std::sync::Mutex::new(None);
/// A session still owns its local save, including its final upload after the game exits. A new
/// session must not replace the local save with the server's older copy in between.
pub(crate) static ONLINE_SAVE_RETRYING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ONLINE_CLOSE_GATE: crate::online_close::OnlineCloseGate = crate::online_close::OnlineCloseGate::new();

/// The tunnel and final save upload need a running launcher. The native window handler also
/// sees an OS close request, not just the custom title bar button.
pub(crate) fn online_close_should_hold() -> bool {
    ONLINE_CLOSE_GATE.should_hold(ONLINE_SAVE_RETRYING.load(std::sync::atomic::Ordering::SeqCst))
}

/// The save of the session goes out with the account that plays: it cannot change before the end.
pub(crate) fn account_free() -> Result<(), String> {
    if ONLINE_SAVE_RETRYING.load(std::sync::atomic::Ordering::SeqCst) {
        return Err(account::api_err("online.errors.savePending", "The last online save is still waiting for the server"));
    }
    Ok(())
}

/// The player confirmed the warning: allow just the next close request, without modifying prefs.
#[tauri::command]
pub(crate) fn online_close_approved(window: tauri::Window) -> Result<(), String> {
    if cfg!(target_os = "android") || window.label() != "main" { return Ok(()); }
    ONLINE_CLOSE_GATE.approve_once();
    window.close().map_err(|e| {
        ONLINE_CLOSE_GATE.cancel_approval();
        e.to_string()
    })
}


fn record_online_save(
    saved: &mut Option<OnlineSaveSnapshot>,
    scope: &OnlineSaveScope,
    progress: &online_autosave::Progress,
    final_result: Option<OnlineSaveResult>,
) -> Option<OnlineSaveSnapshot> {
    let revision = match saved.as_ref() {
        Some(old) if old.scope.session_id > scope.session_id => return None,
        Some(old) if old.scope.session_id == scope.session_id => {
            if old.scope != *scope { return None; }
            old.revision.checked_add(1)?
        }
        _ => 1,
    };
    let snapshot = OnlineSaveSnapshot { scope: scope.clone(), revision, progress: progress.clone(), final_result };
    *saved = Some(snapshot.clone());
    Some(snapshot)
}

fn publish_online_save(app: &tauri::AppHandle, scope: &OnlineSaveScope, p: &online_autosave::Progress, result: Option<OnlineSaveResult>) {
    let snapshot = record_online_save(&mut ONLINE_SAVE.lock().unwrap_or_else(|e| e.into_inner()), scope, p, result);
    if let Some(snapshot) = snapshot {
        let _ = app.emit("online-save-progress", &snapshot);
        if let Some(result) = snapshot.final_result {
            let _ = app.emit("online-save-synced", OnlineSaveSynced { scope: snapshot.scope, revision: snapshot.revision, result });
        }
    }
}

/// A character's online progress; null if the latest launch belongs to another
/// game or another character. The UI also verifies the launch and revision.
fn online_save_for(saved: &Option<OnlineSaveSnapshot>, game: &str, character_id: &str) -> Option<OnlineSaveSnapshot> {
    saved.as_ref().filter(|s| s.scope.game == game && s.scope.character_id == character_id).cloned()
}

#[tauri::command]
pub(crate) fn online_save_progress(game: String, character_id: String) -> Option<OnlineSaveSnapshot> {
    online_save_for(&ONLINE_SAVE.lock().unwrap_or_else(|e| e.into_inner()), &game, &character_id)
}

/// The final upload after an online session; temporary network/server failures are retried
/// (respecting Retry-After, at most six retries) on its own thread.
pub(crate) fn online_save_final(
    app: tauri::AppHandle,
    auto: std::sync::Arc<std::sync::Mutex<online_autosave::Autosave>>,
    root: PathBuf,
    base: String,
    scope: account::OnlineScope,
    session_scope: OnlineSaveScope,
) {
    use online_autosave::Final;
    let mut upload = |b: i32, d: &[u8]| account::online_save_upload_in(&root, &base, &scope, b, d);
    let mut tries = 0;
    loop {
        let (result, progress) = {
            let mut a = auto.lock().unwrap_or_else(|e| e.into_inner());
            let r = a.finish(account::now_ms(), &mut upload);
            tries += 1;
            if matches!(r, Final::RetryAfter(..)) && tries > 6 {
                a.give_up();
            }
            (r, a.progress().clone())
        };
        let synced = match result {
            Final::Done { uploaded, version } => OnlineSaveResult { ok: true, unchanged: !uploaded, version: Some(version), error: None, retry_in_secs: None },
            Final::Failed(e) => OnlineSaveResult { ok: false, unchanged: false, version: None, error: Some(e), retry_in_secs: None },
            Final::RetryAfter(secs, e) => OnlineSaveResult {
                ok: false, unchanged: false, version: None, error: Some(e),
                retry_in_secs: (tries <= 6).then_some(secs),
            },
        };
        let retry = synced.retry_in_secs;
        publish_online_save(&app, &session_scope, &progress, Some(synced));
        if let Some(secs) = retry {
            std::thread::sleep(std::time::Duration::from_secs(secs));
            continue;
        }
        break;
    }
    ONLINE_SAVE_RETRYING.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// « Play online » (IE1 roadmap 5.2, IE2 roadmap 5.8: the game is the launched cartridge's, and an
/// IE2 session also gets `NTR_ONLINE_IE2=1`), one step for the player: checks the cartridge and the
/// character, fetches the server's online save, asks for the one-time session ticket (which also
/// takes the place in the waiting queue: `queued` is returned with the position and the window
/// asks again a few seconds later), starts the local tunnel to the server and starts the game
/// with `NTR_SAVE`, `NTR_ONLINE_SERVER`, `NTR_ONLINE_TICKET` and `NTR_ONLINE_CHARACTER_ID`
/// (engine `docs/online/IE1-PROTOCOL.md`), plus `NTR_ONLINE_TICKET_URL` and `NTR_ONLINE_TICKET_KEY`
/// for the game to reconnect by itself after a drop (engine `docs/online/IE1-RECONNECT.md`), and the
/// player's preferences (`NTR_ONLINE_SHOW_NAMES`... engine `docs/online/IE1-PREFERENCES.md`). When the game closes, the tunnel stops and a changed
/// save is sent to the server (`online-save-synced`). A restart from the pause menu asks for a
/// fresh ticket, the first one being spent.
#[tauri::command]
pub(crate) async fn online_play(app: tauri::AppHandle, cartridge: Option<String>, character_id: Option<String>) -> Result<OnlinePlayState, String> {
    blocking(move || {
        if cfg!(target_os = "android") { return Err(account::api_err("account.errors.notConfigured", "Online play is not offered on Android")); }
        let base = account::require_server_url()?;
        // Reserve before looking at the selected version or its save. Any
        // queued or failed request drops the reservation automatically.
        let reserved = OPS.reserve_game().map_err(fail)?;
        let d = dirs();
        let root = d.data.clone();
        let v = game::version();
        if let Some(expected) = cartridge.as_deref().filter(|c| !c.eq_ignore_ascii_case(v.code)) {
            return Err(account::api_err_with("online.errors.wrongCartridge", &[("character", expected.to_string()), ("current", v.code.to_string())], "The cartridge changed before joining"));
        }
        // The game played online is the launched cartridge's (IE1 or IE2, roadmap 5.8).
        let Some(online_game) = account::online_game_of(v.code).filter(|_| !v.is_3ds()) else {
            return Err(account::api_err(
                "online.errors.unsupportedCartridge",
                "Online mode supports European Inazuma Eleven cartridges (YEEF, YEEP, YEEI, YEES)",
            ));
        };
        let ie2 = online_game == account::ONLINE_GAME_IE2;
        if ONLINE_SAVE_RETRYING.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(account::api_err("online.errors.savePending", "The last online save is still waiting for the server"));
        }
        let mut scope = account::online_scope_of(online_game);
        let character = account::online_character_me_in(&root, &base, &scope)?
            .ok_or_else(|| account::api_err("online.errors.noCharacter", "Create your online character first"))?;
        // A delayed UI retry must not start a different character's adventure.
        if character_id.as_deref().is_some_and(|id| id != character.id) {
            return Err(account::api_err("online.errors.noCharacter", "The selected character changed before joining"));
        }
        // The whole session is about this character, whatever is chosen in the launcher meanwhile.
        scope.character = Some(character.id.clone());
        // Feu and Glace are one game: an IE2 character plays on either (the launcher warns first).
        if !character.cartridge.eq_ignore_ascii_case(v.code) && !ie2 {
            return Err(account::api_err_with(
                "online.errors.wrongCartridge",
                &[("character", character.cartridge.clone()), ("current", v.code.to_string())],
                "Your online character belongs to another cartridge",
            ));
        }
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d));
        let exe = prepare::exe_of(&d, sdk.as_ref(), v);
        if !exe.is_file() {
            return Err(fail("game.notFound").with("path", exe.display()).into());
        }
        if prepare::program_open(&exe) {
            return Err(fail("game.alreadyRunning").into());
        }
        // The server's copy is the reference: preserve any different local file before replacing it.
        let save_path = online_save_path(&root, v.code, &character.id);
        if let Some(dir) = save_path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| fail("fs.createFailed").with("path", dir.display()).detail(e))?;
        }
        let held = account::online_save_download_in(&root, &base, &scope)?;
        // Played since and never received (network down, launcher stopped): sent first. The
        // server decides as during a session; what it does not take, its own copy replaces.
        let unfinished = online_autosave::unfinished(&save_path);
        let (version, bytes) = held.as_ref().map_or((0, &[][..]), |copy| (copy.version, copy.data.as_slice()));
        let mut sent = None;
        for data in unfinished.iter().filter_map(|p| online_autosave::unsent_save(p, version, bytes)) {
            match account::online_save_upload_in(&root, &base, &scope, version, &data) {
                Ok(version) => { sent = Some(account::OnlineSaveCopy { version, data }); break; }
                Err(e) => match online_autosave::classify(&e) {
                    online_autosave::UploadError::Conflict | online_autosave::UploadError::Refused(_) => {}
                    _ => return Err(e),
                },
            }
        }
        let (base_version, before) = match sent.or(held) {
            Some(copy) => {
                let local = match std::fs::read(&save_path) {
                    Ok(data) => Some(data),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    Err(e) => return Err(fail("fs.readFailed").with("path", save_path.display()).detail(e).into()),
                };
                if local.as_deref() != Some(copy.data.as_slice()) {
                    if let Some(data) = local {
                        // Never overwrite the local file if its recovery copy could not be made.
                        online_autosave::preserve_previous(&save_path, &data)
                            .map_err(|e| fail("fs.writeFailed").with("path", save_path.display()).detail(e))?;
                    }
                    crate::paths::write_whole(&save_path, &copy.data)
                        .map_err(|e| fail("fs.writeFailed").with("path", save_path.display()).detail(e))?;
                    crate::saves::sav_replaced(&save_path);
                }
                for path in &unfinished { online_autosave::clear_unsent(path); }
                (copy.version, Some(copy.data))
            }
            // A local file may be left from a first upload interrupted by a network failure.
            // Until the server accepts it, it is not the server's copy.
            None => (0, None),
        };
        // The game's « saved » signal and the launcher's status (engine docs/online/IE1-ONLINE-SAVE.md):
        // a status left by an earlier session must not be shown as current.
        let signal = online_autosave::signal_path(&save_path);
        online_autosave::clear_files(&signal);
        // The ticket last: it is valid 60 s and spent by the game's first connection.
        let cartridge_code = v.code.to_string();
        let first = account::online_request_ticket_in(&root, &base, &scope, Some(&cartridge_code))?;
        if first.status != "admitted" {
            return Ok(OnlinePlayState {
                status: "queued".into(),
                scope: None,
                position: first.position,
                queue_len: first.queue_len,
                online_players: first.online_players,
                max_players: first.max_players,
                estimated_wait_secs: first.estimated_wait_secs,
            });
        }
        let ticket = first
            .ticket
            .filter(|t| !t.is_empty())
            .ok_or_else(|| account::api_err("account.errors.badResponse", "Ticket response without ticket"))?;
        let ws_path = first.ws_path.unwrap_or_else(|| "/v1/online/ws".into());
        let upstream = online_tunnel::upstream_of(&base).map_err(|e| account::api_err_with("online.errors.tunnelFailed", &[("detail", e.to_string())], "Could not open the local online connection"))?;
        // The game's reconnection (engine docs/online/IE1-RECONNECT.md): after a drop it asks the
        // tunnel for a new ticket with this per-launch key; the launcher gets it with the account.
        let refresher = {
            let (root, base, code, scope) = (root.clone(), base.clone(), cartridge_code.clone(), scope.clone());
            online_tunnel::TicketRefresher::new(move || account::online_ticket_refresh_in(&root, &base, &scope, Some(&code)))
        };
        // Friends, blocks and reports asked from the game (engine docs/online/IE1-SOCIAL.md).
        let refresher = {
            let (root, base, scope) = (root.clone(), base.clone(), scope.clone());
            refresher.with_social(move |ask| account::online_game_social(&root, &base, &scope, ask))
        };
        let ticket_key = refresher.key().to_string();
        let tunnel = online_tunnel::start(upstream, &ws_path, Some(refresher)).map_err(|e| account::api_err_with("online.errors.tunnelFailed", &[("detail", e.to_string())], "Could not open the local online connection"))?;
        let server_ws = tunnel.ws_url(&ws_path);
        let ticket_url = tunnel.ticket_refresh_url();
        let social_url = tunnel.social_url();
        // The player's preferences for the game (names, chat, friend notices): the defaults if the
        // server cannot be read now; playing is never blocked for them.
        let prefs_env = account::online_preferences(&root, &base).unwrap_or_default().engine_env();
        let mut app_settings = settings::load(&d.data);
        // Unlike solo, the online game needs the launcher's tunnel, token refresh and autosave.
        // Closing the launcher on start would disconnect it. Honour the setting by minimising
        // only for online play, without altering the player's stored solo preference.
        if app_settings.launcher.on_play == settings::OnPlay::Close {
            app_settings.launcher.on_play = settings::OnPlay::Minimize;
        }
        let mut pending_ticket = Some(ticket);
        let (env_scope, env_root, env_base, env_save, env_signal, character_id, env_code) =
            (scope.clone(), root.clone(), base.clone(), save_path.clone(), signal.clone(), character.id.clone(), cartridge_code.clone());
        let (mut spawn, exe_shown, log) = ds_spawner(&d, v, sdk.as_ref(), &app_settings, exe, move |cmd| {
            let ticket = match pending_ticket.take() {
                Some(t) => t,
                // A restart from the pause menu: the first ticket is spent, ask for another.
                None => {
                    let next = account::online_request_ticket_in(&env_root, &env_base, &env_scope, Some(&env_code)).map_err(std::io::Error::other)?;
                    next.ticket.filter(|_| next.status == "admitted").ok_or_else(|| std::io::Error::other("server full: waiting queue"))?
                }
            };
            if !env_base.starts_with("http://") {
                without_dev_inputs(cmd);
            }
            cmd.env("NTR_SAVE", &env_save)
                .env("NTR_ONLINE_SAVE_SIGNAL", &env_signal)
                .env("NTR_ONLINE_SERVER", &server_ws)
                .env("NTR_ONLINE_TICKET", ticket)
                .env("NTR_ONLINE_CHARACTER_ID", &character_id)
                .env("NTR_ONLINE_TICKET_URL", &ticket_url)
                .env("NTR_ONLINE_TICKET_KEY", &ticket_key)
                .env("NTR_ONLINE_SOCIAL_URL", &social_url)
                .env_remove("NTR_ONLINE_RECONNECT_MATCH_ID");
            // IE2 online (engine docs/online/IE2-HOOKS.md): the engine turns its IE2 hooks on.
            if ie2 {
                cmd.env("NTR_ONLINE_IE2", "1");
            } else {
                cmd.env_remove("NTR_ONLINE_IE2");
            }
            for (name, value) in &prefs_env {
                cmd.env(name, value);
            }
            Ok(())
        });
        let session_scope = next_online_scope(online_game, &character.id)?;
        let child = spawn().map_err(|e| fail("game.launchFailed").with("path", exe_shown.display()).detail(e))?;
        let on_play = app_settings.launcher.on_play;
        // Hold the save across the gap between process exit and final-upload scheduling.
        ONLINE_SAVE_RETRYING.store(true, std::sync::atomic::Ordering::SeqCst);
        // While the game runs, each save it writes goes to the server (at most every 3 minutes).
        let auto = std::sync::Arc::new(std::sync::Mutex::new(online_autosave::Autosave::new(save_path, signal, base_version, before)));
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        publish_online_save(&app, &session_scope, auto.lock().unwrap_or_else(|e| e.into_inner()).progress(), None);
        let watcher = {
            let (auto, stop, app, root, base, scope, session_scope) = (auto.clone(), stop.clone(), app.clone(), root.clone(), base.clone(), scope.clone(), session_scope.clone());
            std::thread::spawn(move || {
                let mut upload = |b: i32, d: &[u8]| account::online_save_upload_in(&root, &base, &scope, b, d);
                while !stop.load(std::sync::atomic::Ordering::SeqCst) {
                    let changed = {
                        let mut a = auto.lock().unwrap_or_else(|e| e.into_inner());
                        a.tick(account::now_ms(), &mut upload).then(|| a.progress().clone())
                    };
                    if let Some(p) = changed {
                        publish_online_save(&app, &session_scope, &p, None);
                    }
                    let mut waited = std::time::Duration::ZERO;
                    while waited < online_autosave::POLL_INTERVAL && !stop.load(std::sync::atomic::Ordering::SeqCst) {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        waited += std::time::Duration::from_millis(200);
                    }
                }
            })
        };
        let final_scope = session_scope.clone();
        let on_exit: OnGameExit = Box::new(move |app| {
            tunnel.stop();
            stop.store(true, std::sync::atomic::Ordering::SeqCst);
            let _ = watcher.join();
            // The last save at once, only if it changed since the last one sent.
            let app = app.clone();
            std::thread::spawn(move || online_save_final(app, auto, root, base, scope, final_scope));
        });
        finish_play(app, on_play, reserved, child, spawn, log, Some(on_exit));
        Ok(OnlinePlayState {
            status: "started".into(),
            scope: Some(session_scope),
            position: None,
            queue_len: None,
            online_players: first.online_players,
            max_players: first.max_players,
            estimated_wait_secs: None,
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_online_game_gets_no_developer_input() {
        let mut cmd = std::process::Command::new("game");
        cmd.env("NTR_INPUT", "0-9:A").env("NTR_FAST", "1").env("NTR_SAVE", "x.sav");
        super::without_dev_inputs(&mut cmd);
        let set: Vec<_> = cmd.get_envs().filter(|(_, v)| v.is_some()).map(|(k, _)| k.to_owned()).collect();
        assert_eq!(set, ["NTR_SAVE"]);
        // Removed even when the launcher itself was started with it.
        assert!(cmd.get_envs().any(|(k, v)| k == "NTR_POKE" && v.is_none()));
    }
}


#[cfg(test)]
mod online_save_scope_tests {
    use super::*;
    #[test]
    fn only_the_current_exact_launch_can_publish_or_query_progress() {
        let a = OnlineSaveScope { game: "ie1", character_id: "fixture-a".into(), session_id: 1 };
        let b = OnlineSaveScope { game: "ie2", character_id: "fixture-b".into(), session_id: 2 };
        let b_next = OnlineSaveScope { session_id: 3, ..b.clone() };
        let progress_a = online_autosave::Progress { state: "error".into(), error: Some("fixture failure".into()), ..Default::default() };
        let progress_b = online_autosave::Progress { state: "idle".into(), ..Default::default() };
        let failure = OnlineSaveResult { ok: false, unchanged: false, version: None, error: Some("fixture failure".into()), retry_in_secs: None };
        let mut saved = None;
        assert_eq!(record_online_save(&mut saved, &a, &progress_a, Some(failure.clone())).unwrap().revision, 1);
        assert!(online_save_for(&saved, b.game, &b.character_id).is_none());
        assert_eq!(record_online_save(&mut saved, &b, &progress_b, None).unwrap().revision, 1);
        let wrong_same_session = OnlineSaveScope { character_id: "fixture-other".into(), ..b.clone() };
        assert!(record_online_save(&mut saved, &wrong_same_session, &progress_a, None).is_none());
        assert!(record_online_save(&mut saved, &a, &progress_a, Some(failure.clone())).is_none());
        assert!(online_save_for(&saved, a.game, &a.character_id).is_none());
        assert!(online_save_for(&saved, "ie1", &b.character_id).is_none());
        assert!(online_save_for(&saved, b.game, &b.character_id).unwrap().progress.error.is_none());
        assert_eq!(record_online_save(&mut saved, &b, &progress_b, None).unwrap().revision, 2);
        assert_eq!(record_online_save(&mut saved, &b_next, &progress_b, None).unwrap().revision, 1);
        assert!(record_online_save(&mut saved, &b, &progress_a, Some(failure)).is_none());
        let shown = online_save_for(&saved, b.game, &b.character_id).unwrap();
        assert_eq!(shown.scope, b_next);
        assert!(shown.final_result.is_none());
        assert!(shown.progress.error.is_none());
    }
}
