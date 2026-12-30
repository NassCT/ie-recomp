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

pub async fn launch(app: &tauri::AppHandle, code: &str) -> Result<(), String> {
    let host = app.state::<MobileHost<tauri::Wry>>();
    host.0.run_mobile_plugin_async::<()>("launchGame", serde_json::json!({ "gameCode": code }))
        .await.map_err(|e| e.to_string())
}
