//! The Android module (preview).

use super::*;

#[tauri::command]
pub(crate) async fn android_status() -> android::Status {
    tauri::async_runtime::spawn_blocking(|| {
        let d = dirs();
        android::status(&d, prepare::Sdk::open(prepare::sdk_dir(&d)).as_ref(), OPS.android.busy())
    })
    .await
    .unwrap_or(android::Status {
        game_ready: false,
        addon: false,
        accepted: false,
        ndk_installed: false,
        ndk_size: 0,
        module: None,
        running: false,
    })
}

/// The NDK's licence, to show to the player before anything of the NDK is downloaded (the kit's
/// Android add-on is downloaded first if needed: it holds the text).
#[tauri::command]
pub(crate) async fn android_licence() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let d = dirs();
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d)).ok_or(fail("prepare.noKit"))?;
        android::licence(&d, &sdk)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The player pressed "I accept" under the licence's text.
#[tauri::command]
pub(crate) fn android_accept_licence() -> Result<(), String> {
    android::accept_licence(&dirs())
}

/// The end of the build, sent with `android-done`: the `.iemod` module path when it succeeded.
#[derive(serde::Serialize, Clone)]
pub(crate) struct AndroidDone {
    pub(crate) ok: bool,
    pub(crate) error: Option<String>,
    pub(crate) cancelled: bool,
    pub(crate) module: Option<String>,
}

/// Builds the `.iemod` game module of the version played. Sends `android-step` at each step, then `android-done`.
#[tauri::command]
pub(crate) fn android_build(app: tauri::AppHandle) -> Result<(), String> {
    OPS.check_idle("prepare.closeGame", "prepare.wait").map_err(fail)?;
    let sdk = prepare::Sdk::open(prepare::sdk_dir(&dirs())).ok_or(fail("prepare.noKit"))?;
    let job = OPS.start_android().map_err(fail)?;
    std::thread::spawn(move || {
        let _job = job;
        let emitter = app.clone();
        let report = move |s: prepare::Step| {
            let _ = emitter.emit("android-step", s);
        };
        let d = dirs();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| android::build(&d, &sdk, &report, &OPS.android.cancel)))
            .unwrap_or_else(|_| Err(fail("prepare.crashed").into()));
        let cancelled = result.as_ref().err().is_some_and(|e| prepare::is_cancelled(e));
        drop(_job);
        let (module, error) = match result {
            Ok(p) => (Some(p.display().to_string()), None),
            Err(e) => (None, Some(e)),
        };
        let _ = app.emit("android-done", AndroidDone { ok: module.is_some(), error, cancelled, module });
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn android_cancel() -> bool {
    OPS.android.request_cancel()
}

/// The mobile launcher uses the native Android document picker and a camera
/// scanner, while the PC's existing Android page makes the actual modules.
#[tauri::command]
pub(crate) fn is_mobile_launcher() -> bool { cfg!(target_os = "android") }

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct MobileTransferResult {
    pub(crate) installed: Vec<String>,
    pub(crate) errors: Vec<String>,
    pub(crate) cancelled: bool,
}

#[tauri::command]
pub(crate) async fn mobile_receive_modules(app: tauri::AppHandle, scan: bool) -> Result<MobileTransferResult, String> {
    #[cfg(target_os = "android")]
    {
        let job = OPS.start_android().map_err(fail)?;
        let mut result = crate::mobile::receive_modules(&app, scan).await?;
        // Do not trust a presentation-only result as proof of installation.
        let inv = crate::mobile::inventory(&app).await?;
        result.installed.retain(|code| inv.modules.iter().any(|m| m.compatible && &m.game_code == code));
        drop(job);
        if let Some(v) = result.installed.first().and_then(|code| cartridge::version_of(code)) {
            set_version(app, v.code.to_string())?;
        }
        return Ok(result);
    }
    #[cfg(not(target_os = "android"))]
    { let _ = (app, scan); Err(fail("android.noModule").into()) }
}

#[tauri::command]
pub(crate) async fn mobile_cancel_transfer(app: tauri::AppHandle) -> bool {
    #[cfg(target_os = "android")]
    if OPS.android.request_cancel() { return crate::mobile::cancel_transfer(&app).await.is_ok(); }
    let _ = app;
    false
}

#[tauri::command]
pub(crate) async fn mobile_link_cartridge(app: tauri::AppHandle, expected_code: Option<String>) -> Result<bool, String> {
    #[cfg(target_os = "android")]
    {
        let (v, _) = edition_paths(expected_code.as_deref())?;
        let job = OPS.start_android().map_err(fail)?;
        let linked = crate::mobile::link_cartridge(&app, v).await?;
        if linked {
            if let Some(data) = paths::mobile_game_storage(v) {
                let d = paths::Paths::single(data);
                let art = d.art_of(v);
                blocking_or_default(move || backfill_version_art(&d, v, true)).await;
                let _ = app.asset_protocol_scope().allow_directory(art, true);
            }
        }
        drop(job);
        return Ok(linked);
    }
    #[cfg(not(target_os = "android"))]
    { let _ = (app, expected_code); Ok(false) }
}

/// Read the preparation kit's bounded, authenticated notices without installing or downloading it.
#[tauri::command]
pub(crate) async fn mobile_preparation_notices(app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    #[cfg(target_os = "android")]
    { return crate::mobile::preparation_notices(&app).await; }
    #[cfg(not(target_os = "android"))]
    { let _ = app; Ok(serde_json::json!({"available": false, "files": [], "missing": [], "notes": []})) }
}

/// The ID is a hash of a listed notice, not a local filename or URL.
#[tauri::command]
pub(crate) async fn mobile_preparation_notice(app: tauri::AppHandle, id: String) -> Result<serde_json::Value, String> {
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return Err(fail("settings.preparationNoticesFailed").into());
    }
    #[cfg(target_os = "android")]
    { return crate::mobile::preparation_notice(&app, &id).await; }
    #[cfg(not(target_os = "android"))]
    { let _ = app; Err(fail("settings.preparationNoticesFailed").into()) }
}
