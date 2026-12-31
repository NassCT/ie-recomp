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

/// The modules on offer to a phone, with their QR code (phone_send.rs): one offer at a time.
#[cfg(not(target_os = "android"))]
static PHONE_OFFER: std::sync::Mutex<Option<(u64, phone_send::Offer)>> = std::sync::Mutex::new(None);
#[cfg(not(target_os = "android"))]
static PHONE_OFFER_IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The code to show, as a picture (it is a secret: never logged), the minutes it lasts and the
/// modules it gives.
#[cfg_attr(target_os = "android", allow(dead_code))]
#[derive(serde::Serialize)]
pub(crate) struct PhoneOffer {
    /// Which offer this is, for the two commands below and the events: a window knows only its own.
    pub(crate) id: u64,
    pub(crate) svg: String,
    pub(crate) minutes: u64,
    pub(crate) modules: Vec<phone_send::Item>,
}

#[cfg_attr(target_os = "android", allow(dead_code))]
/// What the phone does, sent with `phone-offer`: "connected", "progress", "sent" or "installed".
#[derive(serde::Serialize, Clone)]
pub(crate) struct PhoneOfferEvent {
    pub(crate) id: u64,
    pub(crate) kind: &'static str,
    pub(crate) file: String,
    pub(crate) percent: u64,
}

/// Opens the offer and gives its QR code. A new offer replaces the one before.
#[tauri::command]
pub(crate) async fn phone_offer_open(app: tauri::AppHandle) -> Result<PhoneOffer, String> {
    #[cfg(target_os = "android")]
    {
        let _ = app;
        Err("PC only".into())
    }
    // Taken now: of two offers opened in a row, the last asked stays, whichever is ready first.
    #[cfg(not(target_os = "android"))]
    let id = PHONE_OFFER_IDS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    #[cfg(not(target_os = "android"))]
    tauri::async_runtime::spawn_blocking(move || {
        let d = dirs();
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d));
        let modules = phone_send::modules(&android::output_dir(&d), sdk.as_ref().map(|k| k.version.as_str()));
        let last = std::sync::Mutex::new((String::new(), 0u64));
        let on_event = std::sync::Arc::new(move |event: phone_send::Event| {
            use phone_send::Event;
            let (kind, file, percent) = match event {
                Event::Connected => ("connected", String::new(), 0),
                Event::Progress { file, sent, size } => ("progress", file, sent.saturating_mul(100) / size.max(1)),
                Event::Sent { file } => ("sent", file, 100),
                Event::Installed { file } => ("installed", file, 100),
            };
            if kind == "progress" {
                // one message per percent, not one per block
                let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
                if last.0 == file && last.1 == percent {
                    return;
                }
                *last = (file.clone(), percent);
            }
            let _ = app.emit("phone-offer", PhoneOfferEvent { id, kind, file, percent });
        });
        let offer = phone_send::Offer::open(modules.clone(), on_event)?;
        let svg = offer.svg()?;
        let mut open = PHONE_OFFER.lock().unwrap_or_else(|e| e.into_inner());
        if !open.as_ref().is_some_and(|(newer, _)| *newer > id) {
            *open = Some((id, offer));
        }
        Ok(PhoneOffer { id, svg, minutes: phone_send::LIFETIME.as_secs() / 60, modules })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The code still works; one whose time is up is closed here.
#[tauri::command]
pub(crate) fn phone_offer_live(id: u64) -> bool {
    #[cfg(target_os = "android")]
    {
        let _ = id;
        false
    }
    #[cfg(not(target_os = "android"))]
    {
        let mut offer = PHONE_OFFER.lock().unwrap_or_else(|e| e.into_inner());
        if offer.as_ref().is_some_and(|(_, o)| o.over()) {
            *offer = None;
        }
        offer.as_ref().is_some_and(|(open, _)| *open == id)
    }
}

/// Closes the door: the code no longer works, a transfer under way stops.
#[tauri::command]
pub(crate) fn phone_offer_close(id: u64) {
    #[cfg(target_os = "android")]
    let _ = id;
    #[cfg(not(target_os = "android"))]
    {
        let mut offer = PHONE_OFFER.lock().unwrap_or_else(|e| e.into_inner());
        if offer.as_ref().is_some_and(|(open, _)| *open == id) {
            *offer = None;
        }
    }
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
