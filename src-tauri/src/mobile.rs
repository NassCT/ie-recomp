//! Android's native host bridge. The game and compiler remain in their isolated
//! Android processes; the shared React/Tauri launcher reads the actual module store.
use serde::Deserialize;
use tauri::{Manager, Runtime, plugin::{Builder, PluginHandle, TauriPlugin}};

struct MobileHost<R: Runtime>(PluginHandle<R>);

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("mobile-host")
        .setup(|app, api| {
            let handle = api.register_android_plugin("io.github.nassct.ierecomp", "MobileHostPlugin")?;
            app.manage(MobileHost(handle));
            Ok(())
        })
        .build()
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModule {
    pub game_code: String,
    pub module_id: String,
    pub compatible: bool,
    #[serde(default)]
    pub preparation_origin: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedCartridge { pub game_code: String, pub path: std::path::PathBuf }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub modules: Vec<InstalledModule>,
    pub engine_version: String,
    pub engine_3ds_version: String,
    pub preview: bool,
    #[serde(default)]
    pub cartridges: Vec<LinkedCartridge>,
}

pub async fn preparation_notices(app: &tauri::AppHandle) -> Result<serde_json::Value, String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async("preparationNotices", serde_json::json!({})).await.map_err(|e| e.to_string())
}

pub async fn preparation_notice(app: &tauri::AppHandle, id: &str) -> Result<serde_json::Value, String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async("preparationNotice", serde_json::json!({"id": id})).await.map_err(|e| e.to_string())
}

pub async fn inventory(app: &tauri::AppHandle) -> Result<Inventory, String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    let mut result: Inventory = host.0.run_mobile_plugin_async("installedModules", serde_json::json!({}))
        .await.map_err(|e| e.to_string())?;
    // Only the recognized module ids are ever used to form local file paths.
    result.modules.retain(|m| crate::cartridge::version_of(&m.game_code).is_some_and(|v| v.stem == m.module_id));
    // Native cartridge access uses a private no-backup directory. These read-
    // only source paths are never used as destinations by PC preparation code.
    if let Ok(base) = app.path().data_dir() {
        let root = base.join("no_backup/ie-recomp-cartridges").canonicalize().ok();
        let mut sources = CARTRIDGES.lock().unwrap_or_else(|e| e.into_inner());
        sources.clear();
        if let Some(root) = root {
            for cart in &result.cartridges {
                let Some(v) = crate::cartridge::version_of(&cart.game_code) else { continue };
                let Ok(path) = cart.path.canonicalize() else { continue };
                let name = format!("{}{}", v.code, if v.is_3ds() { ".3ds" } else { ".nds" });
                if path.parent() == Some(root.as_path()) && path.file_name().and_then(|n| n.to_str()) == Some(name.as_str()) && path.is_file() {
                    sources.insert(v.code.to_string(), path);
                }
            }
        }
    }
    // A verified inventory also reflects relinks and re-prepared sources.
    // Revoke only old exact music grants; failure must not invalidate the
    // real module inventory. Any next grant retries this check as well.
    if crate::commands::revoke_changed_mobile_music(app).is_err() {
        eprintln!("[music] Could not revoke the previous private cache grant");
    }
    Ok(result)
}

/// Choosing an edition and reserving Play share a lock. A late inventory
/// response must not restore a saved edition after a selection was made.
static VERSION_SELECTED: std::sync::Mutex<bool> = std::sync::Mutex::new(false);

fn allow_game_art(app: &tauri::AppHandle, v: &crate::cartridge::Version) {
    if let Some(data) = crate::paths::mobile_game_storage(v) {
        let _ = app.asset_protocol_scope().allow_directory(data.join("screenshots"), false);
        let _ = app.asset_protocol_scope().allow_directory(data.join("screenshots/.deleted"), false);
        let _ = app.asset_protocol_scope().allow_directory(crate::paths::Paths::single(data).art_of(v), true);
    }
}

pub fn select_current(app: &tauri::AppHandle, inv: &Inventory) -> &'static crate::cartridge::Version {
    let mut initialized = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    if !*initialized {
        let ready = |v: &crate::cartridge::Version| inv.modules.iter().any(|m| m.game_code == v.code && m.compatible);
        let saved = crate::paths::mobile_storage().and_then(|d| crate::settings::load(d).version)
            .and_then(|c| crate::cartridge::version_of(&c));
        if let Some(v) = saved.or_else(|| (!ready(crate::game::version())).then(|| crate::cartridge::versions().iter().find(|v| ready(v))).flatten()) {
            crate::game::set_version(v);
        }
        *initialized = true;
    }
    let v = crate::game::version();
    allow_game_art(app, v);
    v
}

fn persist_current(app: &tauri::AppHandle, v: &crate::cartridge::Version, initialized: &mut bool) -> Result<(), String> {
    let d = crate::paths::mobile_storage().ok_or("Android storage not ready")?;
    let mut conf = crate::settings::load(d);
    conf.version = Some(v.code.to_string());
    crate::settings::save(d, &conf)?;
    crate::game::set_version(v);
    *initialized = true;
    allow_game_art(app, v);
    Ok(())
}

pub fn choose_current(app: &tauri::AppHandle, v: &crate::cartridge::Version) -> Result<(), String> {
    let mut initialized = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    crate::OPS.check_idle("game.alreadyRunning", "prepare.wait").map_err(crate::error::fail)?;
    persist_current(app, v, &mut initialized)
}

/// The preparation job itself is still reserved; no other operation can start.
pub fn choose_after_preparing(app: &tauri::AppHandle, v: &crate::cartridge::Version) -> Result<(), String> {
    let mut initialized = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    persist_current(app, v, &mut initialized)
}

pub fn reserve_play() -> Result<(crate::process::Starting<'static>, &'static crate::cartridge::Version), String> {
    reserve_play_expected(None)
}

pub fn reserve_play_expected(expected: Option<&str>) -> Result<(crate::process::Starting<'static>, &'static crate::cartridge::Version), String> {
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    let v = crate::game::version();
    crate::game::require_edition(v, expected)?;
    let guard = crate::OPS.reserve_game().map_err(crate::error::fail)?;
    Ok((guard, v))
}

/// Cartridge preparation and the edition picker reserve under the same lock,
/// just like Play: the expected cartridge cannot change during setup.
pub(crate) fn reserve_preparation() -> Result<(crate::process::Running<'static>, &'static crate::cartridge::Version), String> {
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    let guard = crate::OPS.start_prepare().map_err(crate::error::fail)?;
    Ok((guard, crate::game::version()))
}

/// Resolve an installed edition's private data while selection is locked. No
/// fallback to the launcher's global settings directory for game-specific mods.
fn data_edition_locked(expected: Option<&str>) -> Result<(&'static crate::cartridge::Version, crate::paths::Paths), String> {
    let v = crate::game::version();
    crate::game::require_edition(v, expected)?;
    let data = crate::paths::mobile_game_storage(v).ok_or(crate::error::fail("android.gameNotReady"))?;
    Ok((v, crate::paths::Paths::single(data)))
}

pub(crate) fn edition_data_snapshot(expected: Option<&str>) -> Result<(&'static crate::cartridge::Version, crate::paths::Paths), String> {
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    data_edition_locked(expected)
}

/// Keep the same edition and exclude other launcher writes. A game already
/// running in its separate Android process does not prevent changing the
/// launcher-only backup policy, but it does prohibit destructive rotation.
pub(crate) fn reserve_edition_policy(expected: Option<&str>) -> Result<(crate::process::Running<'static>, &'static crate::cartridge::Version, crate::paths::Paths, bool), String> {
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    let guard = crate::OPS.start_prepare().map_err(crate::error::fail)?;
    let global = crate::paths::mobile_storage().ok_or(crate::error::fail("android.gameNotReady"))?;
    let lease = global.parent().ok_or(crate::error::fail("android.gameNotReady"))?.join("game.lock");
    let running = crate::mobile_lease::game_running(&lease).map_err(|e| crate::error::fail("fs.readFailed").with("path", lease.display()).detail(e))?;
    let (version, paths) = data_edition_locked(expected)?;
    Ok((guard, version, paths, !running))
}

/// The same lock order and true independent Android game lease as settings.
/// Ordinary player-data mutations still require the native game to be idle.
pub(crate) fn reserve_edition_data(expected: Option<&str>) -> Result<(crate::process::Running<'static>, &'static crate::cartridge::Version, crate::paths::Paths), String> {
    let (guard, version, paths, idle) = reserve_edition_policy(expected)?;
    if !idle { return Err(crate::error::fail("game.alreadyRunning").into()); }
    Ok((guard, version, paths))
}

/// Capture a consistent edition/path pair under the same lock as the picker.
pub(crate) fn settings_snapshot(expected: Option<&str>) -> Result<crate::game_settings::mobile_sync::MobileSettings, String> {
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    let v = crate::game::version();
    if expected.is_some_and(|code| code != v.code) { return Err(crate::error::fail("settings.editionChanged").into()); }
    let data = crate::paths::mobile_game_storage(v)
        .or_else(|| crate::paths::mobile_storage().map(std::path::Path::to_path_buf))
        .ok_or(crate::error::fail("android.gameNotReady"))?;
    crate::game_settings::mobile_sync::MobileSettings::for_android(&data, v)
}

/// Music uses only privately associated cartridge sources. Capture the
/// selected edition and launcher's private settings directory together.
pub(crate) fn music_snapshot() -> Result<(&'static crate::cartridge::Version, std::path::PathBuf), String> {
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    let global = crate::paths::mobile_storage().ok_or(crate::error::fail("android.gameNotReady"))?;
    Ok((crate::game::version(), global.to_path_buf()))
}

/// Settings are saved only while the launcher and the independent Android game
/// process are idle. Hold the exclusive operation reservation through the write;
/// a late picker response or Play cannot redirect the selected edition.
pub(crate) fn reserve_settings_snapshot(expected: Option<&str>) -> Result<(crate::process::Running<'static>, crate::game_settings::mobile_sync::MobileSettings), String> {
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    let guard = crate::OPS.start_prepare().map_err(crate::error::fail)?;
    let global = crate::paths::mobile_storage().ok_or(crate::error::fail("android.gameNotReady"))?;
    let lease = global.parent().ok_or(crate::error::fail("android.gameNotReady"))?.join("game.lock");
    if crate::mobile_lease::game_running(&lease).map_err(|e| crate::error::fail("fs.readFailed").with("path", lease.display()).detail(e))? {
        return Err(crate::error::fail("game.alreadyRunning").into());
    }
    let v = crate::game::version();
    if expected.is_some_and(|code| code != v.code) { return Err(crate::error::fail("settings.editionChanged").into()); }
    let data = crate::paths::mobile_game_storage(v).unwrap_or_else(|| global.to_path_buf());
    let snapshot = crate::game_settings::mobile_sync::MobileSettings::for_android(&data, v)?;
    Ok((guard, snapshot))
}

pub async fn launch(app: &tauri::AppHandle, code: &str, diagnostic: bool) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("launchGame", serde_json::json!({ "gameCode": code, "diagnostic": diagnostic }))
        .await.map_err(|e| e.to_string())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparationStarted { pub game_code: String }

/// Malformed optional detail must not prevent the lease/status from being
/// observed. Only correctly typed, separately validated measurements survive.
fn soft_optional<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompileMeasurement {
    pub attempt: u8,
    pub completed: u32,
    pub total: u32,
    pub reused: u32,
    pub source_bytes_done: u64,
    pub source_bytes_total: u64,
    pub cache_verified: bool,
}
impl CompileMeasurement {
    pub fn valid(&self, stage: Option<u8>) -> bool {
        crate::preparation_measurement::valid_compile(stage, self.attempt, self.completed,
            self.total, self.reused, self.source_bytes_done, self.source_bytes_total)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparationStatus {
    pub running: bool,
    pub code: i32,
    #[allow(dead_code)]
    pub percent: u8, // legacy estimate, never displayed as actual progress
    #[serde(default, deserialize_with = "soft_optional")]
    pub stage: Option<u8>,
    #[serde(default, deserialize_with = "soft_optional")]
    pub compile_measurement: Option<CompileMeasurement>,
    #[serde(default, deserialize_with = "soft_optional")]
    pub native_elapsed_ms: Option<u64>,
    #[serde(default)]
    pub committed_code: Option<String>,
    #[serde(default)]
    pub commit_error: Option<String>,
}

pub async fn prepare(app: &tauri::AppHandle, cartridge: String, expected: Option<&str>, reprepare_code: Option<&str>) -> Result<PreparationStarted, String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async("prepareGame", serde_json::json!({"cartridge": cartridge, "expected": expected, "reprepareCode": reprepare_code}))
        .await.map_err(|e| e.to_string())
}

pub async fn preparation_status(app: &tauri::AppHandle) -> Result<PreparationStatus, String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async("preparationStatus", serde_json::json!({}))
        .await.map_err(|e| e.to_string())
}

pub async fn cancel_preparation(app: &tauri::AppHandle) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("cancelPreparation", serde_json::json!({}))
        .await.map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct GameStatus { running: bool }

pub async fn game_running(app: &tauri::AppHandle) -> Result<bool, String> {
    // The game process's POSIX lease remains authoritative even if the Tauri
    // activity/Java plugin is restarting. Query it without acquiring it. A
    // filesystem or ABI error is not proof of exit: ask the existing native
    // bridge and retain the operation guard if it too is unavailable.
    if let Some(files) = crate::paths::mobile_storage().and_then(std::path::Path::parent) {
        if let Ok(running) = crate::mobile_lease::game_running(&files.join("game.lock")) { return Ok(running); }
    }
    let host = app.state::<MobileHost<tauri::Wry>>();
    let result: GameStatus = host.0.run_mobile_plugin_async("gameRunning", serde_json::json!({})).await.map_err(|e| e.to_string())?;
    Ok(result.running)
}


/// Track the actual launch transaction separately from OPS.game, whose
/// reservation is also used by cloud save operations. Events are only hints;
/// readers recheck the independent lease instead of trusting an old event.
#[derive(Clone, Copy)]
struct LaunchState {
    generation: u64,
    revision: u64,
    phase: &'static str,
}

static LAUNCH_STATE: std::sync::Mutex<LaunchState> = std::sync::Mutex::new(LaunchState {
    generation: 0, revision: 0, phase: "idle",
});

fn launch_state() -> std::sync::MutexGuard<'static, LaunchState> {
    LAUNCH_STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct LaunchWatch {
    app: tauri::AppHandle,
    generation: u64,
    finished: bool,
}

impl LaunchWatch {
    pub fn start(app: &tauri::AppHandle) -> Self {
        use tauri::Emitter;
        let mut state = launch_state();
        state.generation = state.generation.wrapping_add(1);
        state.revision = state.revision.wrapping_add(1);
        state.phase = "starting";
        let watch = Self { app: app.clone(), generation: state.generation, finished: false };
        drop(state);
        let _ = app.emit("game-launch-status", ());
        watch
    }

    fn set(&self, phase: &'static str) {
        use tauri::Emitter;
        let mut state = launch_state();
        if state.generation != self.generation || state.phase == phase { return; }
        state.phase = phase;
        state.revision = state.revision.wrapping_add(1);
        drop(state);
        let _ = self.app.emit("game-launch-status", ());
    }

    fn finish(mut self, phase: &'static str) {
        self.finished = true;
        self.set(phase);
    }
}

impl Drop for LaunchWatch {
    fn drop(&mut self) {
        if !self.finished { self.set("failed"); }
    }
}

/// Also runs after WebView recreation. Unknown is never inferred to mean a
/// running game (or idle). If we lost the follower but a lease is observed
/// or unavailable, recover the reservation conservatively before returning.
pub async fn launch_status(app: &tauri::AppHandle) -> &'static str {
    let before = *launch_state();
    let observed = game_running(app).await;
    let now = *launch_state();
    if now.revision != before.revision {
        // Do not publish an older observation over a newer follower state.
        return now.phase;
    }
    if let Some(phase) = crate::process::mobile_lease_phase(now.phase, observed.as_ref().ok().copied()) {
        return phase;
    }
    // A surviving Android activity belongs to an isolated process. Only
    // reserve/follow once; a concurrent launch/reader may have won the guard.
    if let Ok(guard) = crate::OPS.reserve_game() {
        let watch = LaunchWatch::start(app);
        let active = matches!(observed, Ok(true));
        follow_game(app.clone(), guard, active, None, watch);
        return if active { "active" } else { "unknown" };
    }
    match observed { Ok(true) => "active", _ => "unknown" }
}

/// The Java activity owns a process-independent file lock. Hold the shared
/// launcher's existing operation reservation while that real game is alive.
/// No save operation can race a live game, and a killed game releases its lock.
pub fn follow_game(app: tauri::AppHandle, guard: crate::process::Starting<'static>, already_running: bool, settings: Option<crate::game_settings::mobile_sync::MobileSettings>, watch: LaunchWatch) {
    use tauri::Emitter;
    // A successful bridge response means Android accepted the activity
    // intent; it does not mean the SDL runtime has started.
    watch.set(if already_running { "active" } else if settings.is_some() { "accepted" } else { "unknown" });
    std::thread::spawn(move || {
        let mut started = already_running;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match tauri::async_runtime::block_on(game_running(&app)) {
                Ok(true) => { started = true; watch.set("active"); },
                Ok(false) if started || std::time::Instant::now() >= deadline => { watch.set("closing"); break; },
                Ok(false) => { if settings.is_some() { watch.set("accepted"); } },
                // A failed status check is not proof that the game ended.
                Err(_) => watch.set("unknown"),
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let settings_were_present = settings.is_some();
        if let Some(snapshot) = settings.filter(|_| started) {
            // The original reservation still holds. Confirm the OS lease itself
            // is idle immediately before writing any sibling settings file.
            // Never infer the played edition from the current UI selection.
            let idle = crate::paths::mobile_storage().and_then(std::path::Path::parent)
                .is_some_and(|files| matches!(crate::mobile_lease::game_running(&files.join("game.lock")), Ok(false)));
            if idle {
                if snapshot.sync_after_play().is_err() { eprintln!("[settings] Could not sync game preferences"); }
                let _ = theme_after_play(snapshot.data());
            }
        }
        drop(guard);
        // No lease observed within the existing native startup grace is an
        // unconfirmed start, not proof either of gameplay or of a crash.
        watch.finish(if started { "idle" } else if settings_were_present { "unconfirmed" } else { "idle" });
        let _ = app.emit("game-exited", ());
    });
}

/// The Android system file picker returns content:// URIs, not filesystem
/// paths. Stage only the user's selected document in app-private cache, keeping
/// its filename for the existing save/mod format checks. Remove the temporary
/// copy even when the import was refused or the player declined a warning.
pub struct DocumentTemp {
    path: std::path::PathBuf,
}

impl DocumentTemp {
    pub fn path(&self) -> &std::path::Path { &self.path }
}

impl Drop for DocumentTemp {
    fn drop(&mut self) {
        // This type only owns a freshly generated private staging file.
        let _ = std::fs::remove_file(&self.path);
        if let Some(dir) = self.path.parent() { let _ = std::fs::remove_dir(dir); }
    }
}

fn document_uri(uri: &str) -> Result<&str, String> {
    crate::saf_document::content_uri(uri).ok_or_else(|| crate::error::fail("android.documentRequired").into())
}

fn document_root(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    let data = app.path().data_dir().map_err(|e| e.to_string())?;
    crate::saf_document::cache_root(&data)
        .map_err(|e| crate::error::fail("fs.createFailed").with("path", "document cache").detail(e).into())
}

fn document_error(error: impl std::fmt::Display, writing: bool) -> String {
    if error.to_string().contains("android.documentRequired") {
        return crate::error::fail("android.documentRequired").into();
    }
    crate::error::fail(if writing { "fs.writeFailed" } else { "fs.readFailed" })
        .with("path", "document").detail("Android document unavailable").into()
}

#[derive(Deserialize)]
struct DocumentPath { path: std::path::PathBuf }

pub async fn read_document(app: &tauri::AppHandle, uri: &str, max_bytes: u64) -> Result<DocumentTemp, String> {
    // Never turn a WebView-supplied path into local app-private file access.
    let uri = document_uri(uri)?;
    if !(1..=crate::saf_document::MAX_DOCUMENT).contains(&max_bytes) {
        return Err(crate::error::fail("android.documentRequired").into());
    }
    // Validate the cache anchor before handing the stream to the native bridge.
    let root = document_root(app)?;
    let host = app.state::<MobileHost<tauri::Wry>>();
    let result: DocumentPath = host.0.run_mobile_plugin_async("readDocument", serde_json::json!({"uri": uri, "maxBytes": max_bytes})).await
        .map_err(|e| document_error(e, false))?;
    let path = crate::saf_document::staged_file(&root, &result.path, max_bytes)
        .map_err(|e| crate::error::fail("fs.readFailed").with("path", "document cache").detail(e))?;
    Ok(DocumentTemp { path })
}

/// Prove the write URI's grant before reading the selected game's data into
/// a temporary export. The native writer checks the grant again at I/O time.
pub async fn export_document(app: &tauri::AppHandle, uri: &str, filename: &str) -> Result<DocumentTemp, String> {
    use rand_core06::RngCore;
    let uri = document_uri(uri)?;
    if filename.is_empty() || std::path::Path::new(filename).file_name().and_then(|s| s.to_str()) != Some(filename) {
        return Err("Invalid export filename".into());
    }
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("checkDocument", serde_json::json!({"uri": uri, "write": true})).await
        .map_err(|e| document_error(e, true))?;
    let root = document_root(app)?;
    let mut random = [0u8; 16];
    rand_core06::OsRng.try_fill_bytes(&mut random).map_err(|e| e.to_string())?;
    let dir = root.join(random.iter().map(|b| format!("{b:02x}")).collect::<String>());
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    Ok(DocumentTemp { path: dir.join(filename) })
}

pub async fn write_document(app: &tauri::AppHandle, uri: &str, doc: &DocumentTemp, max_bytes: u64) -> Result<(), String> {
    let uri = document_uri(uri)?;
    let root = document_root(app)?;
    let source = crate::saf_document::staged_file(&root, doc.path(), max_bytes)
        .map_err(|e| crate::error::fail("fs.writeFailed").with("path", "document cache").detail(e))?;
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("writeDocument", serde_json::json!({"uri": uri, "source": source, "maxBytes": max_bytes})).await
        .map_err(|e| document_error(e, true))
}

/// Android APK installation always goes through PackageManager signature and
/// version checks, followed by the customer's system installation consent.
pub async fn install_update(app: &tauri::AppHandle, path: &std::path::Path, version: &str) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("installUpdate", serde_json::json!({"path": path, "version": version})).await
        .map_err(|e| {
            let message = e.to_string();
            if message.contains("updates.closeGame") { crate::error::fail("updates.closeGame").into() }
            else if message.contains("updates.interrupted") { crate::error::fail("updates.interrupted").detail("Installation cancelled").into() }
            else { crate::error::fail("updates.installerFailed").detail("Android package refused or permission not granted").into() }
        })
}

#[derive(Clone, Debug, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress { phase: String, game_code: String, percent: u8 }

pub async fn receive_modules(app: &tauri::AppHandle, scan: bool) -> Result<crate::commands::MobileTransferResult, String> {
    use tauri::Emitter;
    let emitter = app.clone();
    let progress = tauri::ipc::Channel::<serde_json::Value>::new(move |body| {
        if let Ok(step) = body.deserialize::<TransferProgress>() {
            let _ = emitter.emit("mobile-transfer-progress", step);
        }
        Ok(())
    });
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async(if scan { "scanPc" } else { "importModule" }, serde_json::json!({"progress": progress})).await
        .map_err(|_| String::from(crate::error::fail("android.packageFailed").detail("Android module transfer unavailable")))
}

pub async fn cancel_transfer(app: &tauri::AppHandle) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("cancelTransfer", serde_json::json!({})).await.map_err(|e| e.to_string())
}

static CARTRIDGES: std::sync::Mutex<std::collections::BTreeMap<String, std::path::PathBuf>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

pub fn cartridge_source(v: &crate::cartridge::Version) -> Option<std::path::PathBuf> {
    CARTRIDGES.lock().unwrap_or_else(|e| e.into_inner()).get(v.code).cloned().filter(|p| p.is_file())
}

#[derive(Deserialize)]
struct CartridgeLink { linked: bool }

pub async fn link_cartridge(app: &tauri::AppHandle, v: &crate::cartridge::Version) -> Result<bool, String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    let result: CartridgeLink = host.0.run_mobile_plugin_async("linkCartridge", serde_json::json!({"gameCode": v.code})).await
        .map_err(|_| String::from(crate::error::fail("prepare.cartridgeReadFailed").detail("Wrong cartridge or insufficient local storage")))?;
    if !result.linked { return Ok(false); }
    inventory(app).await?;
    Ok(cartridge_source(v).is_some())
}

/// Sync a real DS menu theme with the launcher without overwriting other game
/// settings or the global preferences when another game is selected.
pub fn theme_before_play(data: &std::path::Path, v: &crate::cartridge::Version, theme: crate::settings::Theme) -> Result<(), String> {
    let mut game = crate::settings::load(data);
    game.launcher.theme = theme;
    game.sent_theme = None;
    crate::settings::save(data, &game)?;
    crate::settings::theme_to_game(data, v)
}

fn theme_after_play(data: &std::path::Path) -> Result<(), String> {
    let old = crate::settings::load(data).sent_theme.map(|x| x.theme);
    crate::settings::theme_from_game(data)?;
    let adjusted = crate::settings::load(data).launcher.theme;
    let Some(global) = crate::paths::mobile_storage() else { return Ok(()); };
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    let mut conf = crate::settings::load(global);
    // Only overwrite if Pause changed what we sent, and the launcher did not
    // receive a newer explicit theme choice during the game.
    if let Some(old) = old.filter(|old| *old != adjusted && *old == conf.launcher.theme) {
        let _ = old;
        conf.launcher.theme = adjusted;
        crate::settings::save(global, &conf)?;
    }
    Ok(())
}

/// Android handles the known project links, clipboard and screenshot share sheet.
pub async fn open_link(app: &tauri::AppHandle, url: &str) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("openLink", serde_json::json!({"url": url})).await
        .map_err(|_| String::from(crate::error::fail("links.openFailed").detail("Android browser unavailable")))
}

/// Only an OAuth/legal URL constructed from the configured server reaches the
/// external Android browser. The native plugin checks the origin and path.
pub async fn open_account_link(app: &tauri::AppHandle, base: &str, url: &str) -> Result<(), String> {
    if !crate::account::mobile_account_link_allowed(base, url) {
        return Err(crate::account::api_err("account.errors.browserFailed", "Invalid account browser URL"));
    }
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("openAccountLink", serde_json::json!({"base": base, "url": url})).await
        .map_err(|_| crate::account::api_err("account.errors.browserFailed", "Android browser unavailable"))
}

pub async fn copy_text(app: &tauri::AppHandle, text: String) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("copyText", serde_json::json!({"text": text})).await
        .map_err(|_| String::from(crate::error::fail("logs.copyFailed").detail("Android clipboard unavailable")))
}

pub async fn share_shot(app: &tauri::AppHandle, path: &std::path::Path) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("shareShot", serde_json::json!({"path": path})).await
        .map_err(|_| String::from(crate::error::fail("shots.copyFailed").detail("Android share sheet unavailable")))
}

pub fn set_launcher_preferences(conf: crate::settings::Launcher) -> Result<(), String> {
    let _selection = VERSION_SELECTED.lock().unwrap_or_else(|e| e.into_inner());
    let d = crate::paths::mobile_storage().ok_or("Android storage not ready")?;
    let mut settings = crate::settings::load(d);
    settings.launcher = conf;
    crate::settings::save(d, &settings)
}
