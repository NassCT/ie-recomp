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
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub modules: Vec<InstalledModule>,
    pub engine_version: String,
    pub engine_3ds_version: String,
}

pub async fn inventory(app: &tauri::AppHandle) -> Result<Inventory, String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    let mut result: Inventory = host.0.run_mobile_plugin_async("installedModules", serde_json::json!({}))
        .await.map_err(|e| e.to_string())?;
    // Only the recognized module ids are ever used to form local file paths.
    result.modules.retain(|m| crate::cartridge::version_of(&m.game_code).is_some_and(|v| v.stem == m.module_id));
    Ok(result)
}

/// Resolve the same actual current edition for both readiness and the game menu,
/// even when React asks those commands concurrently at startup.
pub fn select_current(app: &tauri::AppHandle, inv: &Inventory) -> &'static crate::cartridge::Version {
    let ready = |v: &crate::cartridge::Version| inv.modules.iter().any(|m| m.game_code == v.code && m.compatible);
    let saved = crate::paths::mobile_storage().and_then(|d| crate::settings::load(d).version)
        .and_then(|c| crate::cartridge::version_of(&c));
    if let Some(v) = saved.or_else(|| (!ready(crate::game::version())).then(|| crate::cartridge::versions().iter().find(|v| ready(v))).flatten()) {
        crate::game::set_version(v);
    }
    let v = crate::game::version();
    if let Some(data) = crate::paths::mobile_game_storage(v) {
        let _ = app.asset_protocol_scope().allow_directory(data.join("screenshots"), false);
        let _ = app.asset_protocol_scope().allow_directory(data.join("screenshots/.deleted"), false);
    }
    v
}

pub async fn launch(app: &tauri::AppHandle, code: &str) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("launchGame", serde_json::json!({ "gameCode": code }))
        .await.map_err(|e| e.to_string())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparationStarted { pub game_code: String }

#[derive(Debug, Deserialize)]
pub struct PreparationStatus {
    pub running: bool,
    pub code: i32,
    pub percent: u8,
}

pub async fn prepare(app: &tauri::AppHandle, cartridge: String, expected: Option<&str>) -> Result<PreparationStarted, String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async("prepareGame", serde_json::json!({"cartridge": cartridge, "expected": expected}))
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
    let host = app.state::<MobileHost<tauri::Wry>>();
    let result: GameStatus = host.0.run_mobile_plugin_async("gameRunning", serde_json::json!({})).await.map_err(|e| e.to_string())?;
    Ok(result.running)
}

/// The Java activity owns a process-independent file lock. Hold the shared
/// launcher's existing operation reservation while that real game is alive.
/// No save operation can race a live game, and a killed game releases its lock.
pub fn follow_game(app: tauri::AppHandle, guard: crate::process::Starting<'static>, already_running: bool) {
    use tauri::Emitter;
    std::thread::spawn(move || {
        let mut started = already_running;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            match tauri::async_runtime::block_on(game_running(&app)) {
                Ok(true) => started = true,
                Ok(false) if started || std::time::Instant::now() >= deadline => break,
                Ok(false) => {},
                // A failed status check is not proof that the game ended.
                Err(_) => {},
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        drop(guard);
        let _ = app.emit("game-exited", ());
    });
}

/// The Android system file picker returns content:// URIs, not filesystem
/// paths. Stage only the user's selected document in app-private cache, keeping
/// its filename for the existing save/mod format checks. Remove the temporary
/// copy even when the import was refused or the player declined a warning.
pub struct DocumentTemp {
    path: std::path::PathBuf,
    temporary: bool,
}

impl DocumentTemp {
    pub fn path(&self) -> &std::path::Path { &self.path }
}

impl Drop for DocumentTemp {
    fn drop(&mut self) {
        if self.temporary {
            let _ = std::fs::remove_file(&self.path);
            if let Some(dir) = self.path.parent() { let _ = std::fs::remove_dir(dir); }
        }
    }
}

fn document_root(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    // Android Context.dataDir/cache equals the native activity's cacheDir.
    let root = app.path().data_dir().map_err(|e| e.to_string())?.join("cache/ie-recomp-documents");
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    root.canonicalize().map_err(|e| e.to_string())
}

#[derive(Deserialize)]
struct DocumentPath { path: std::path::PathBuf }

pub async fn read_document(app: &tauri::AppHandle, uri: &str, max_bytes: u64) -> Result<DocumentTemp, String> {
    if !uri.starts_with("content://") {
        return Ok(DocumentTemp { path: uri.into(), temporary: false });
    }
    let host = app.state::<MobileHost<tauri::Wry>>();
    let result: DocumentPath = host.0.run_mobile_plugin_async("readDocument", serde_json::json!({"uri": uri, "maxBytes": max_bytes})).await
        .map_err(|_| String::from(crate::error::fail("fs.readFailed").with("path", "document").detail("Android document unavailable")))?;
    let root = document_root(app)?;
    let path = result.path.canonicalize().map_err(|e| e.to_string())?;
    if path.parent().and_then(std::path::Path::parent) != Some(root.as_path()) || !path.is_file() {
        return Err("Android document is outside its cache".into());
    }
    Ok(DocumentTemp { path, temporary: true })
}

pub fn export_document(app: &tauri::AppHandle, filename: &str) -> Result<DocumentTemp, String> {
    use rand_core06::RngCore;
    if filename.is_empty() || std::path::Path::new(filename).file_name().and_then(|s| s.to_str()) != Some(filename) {
        return Err("Invalid export filename".into());
    }
    let root = document_root(app)?;
    let mut random = [0u8; 16];
    rand_core06::OsRng.try_fill_bytes(&mut random).map_err(|e| e.to_string())?;
    let dir = root.join(random.iter().map(|b| format!("{b:02x}")).collect::<String>());
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    Ok(DocumentTemp { path: dir.join(filename), temporary: true })
}

pub async fn write_document(app: &tauri::AppHandle, uri: &str, doc: &DocumentTemp, max_bytes: u64) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("writeDocument", serde_json::json!({"uri": uri, "source": doc.path(), "maxBytes": max_bytes})).await
        .map_err(|_| String::from(crate::error::fail("fs.writeFailed").with("path", "document").detail("Android document unavailable")))
}
