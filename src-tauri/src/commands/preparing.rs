//! Preparing the game from the cartridge.

use super::*;

/// Where the preparation stands: the interface reads it when it opens or comes back, so it
/// shows the work in progress whatever started it (no step is lost, no second start).
#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrepStatus {
    pub(crate) running: bool,
    pub(crate) cancelling: bool,
    /// The last step sent (`prepare-step`).
    pub(crate) step: Option<prepare::Step>,
    /// The game code the cartridge given was recognised as.
    pub(crate) detected: Option<String>,
}

/// The last step and the version recognised, kept for `prepare_status`.
pub(crate) static PREP_SEEN: std::sync::Mutex<(Option<prepare::Step>, Option<String>)> = std::sync::Mutex::new((None, None));

pub(crate) fn prep_seen() -> std::sync::MutexGuard<'static, (Option<prepare::Step>, Option<String>)> {
    PREP_SEEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The 3DS kit (Inazuma Eleven 3): installed, published, and whether the preparation page may
/// offer its download (updates.rs, `kit3ds_status`).
#[tauri::command]
pub(crate) async fn kit3ds_status() -> updates::Kit3dsStatus {
    // Android never offers desktop 3DS kits. The local mobile compiler kit is
    // a separate format, and is not published yet.
    #[cfg(target_os = "android")]
    return updates::Kit3dsStatus::default();
    #[cfg(not(target_os = "android"))]
    tauri::async_runtime::spawn_blocking(|| updates::kit3ds_status(&dirs())).await.unwrap_or_default()
}

/// Where the game stands: `noSdk`, `needsCartridge`, `needsBuild` or `ready`.
#[tauri::command]
pub(crate) async fn readiness(app: tauri::AppHandle) -> prepare::Readiness {
    #[cfg(target_os = "android")]
    {
        let ready = crate::mobile::inventory(&app).await.ok().is_some_and(|inv| {
            let v = crate::mobile::select_current(&app, &inv);
            inv.modules.iter().any(|m| m.game_code == v.code && m.compatible)
        });
        return if ready { prepare::Readiness::Ready } else { prepare::Readiness::NeedsCartridge };
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    #[cfg(not(target_os = "android"))]
    tauri::async_runtime::spawn_blocking(|| {
        let d = dirs();
        prepare::readiness(&d, prepare::Sdk::open(prepare::sdk_dir(&d)).as_ref())
    })
    .await
    .unwrap_or(prepare::Readiness::NoSdk)
}

/// The preparation in progress, if any.
#[tauri::command]
pub(crate) async fn prepare_status(app: tauri::AppHandle) -> PrepStatus {
    #[cfg(target_os = "android")]
    if !OPS.prepare.busy() {
        if let Ok(status) = crate::mobile::preparation_status(&app).await {
            if status.running {
                if let Ok(job) = OPS.start_prepare() {
                    *prep_seen() = (None, None);
                    let app = app.clone();
                    std::thread::spawn(move || finish_mobile_preparation(app, job, None));
                }
            }
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    let (step, detected) = prep_seen().clone();
    let running = OPS.prepare.busy();
    PrepStatus { running, cancelling: OPS.prepare.cancelling(), step: step.filter(|_| running), detected: detected.filter(|_| running) }
}

/// The result of a preparation, sent with `prepare-done`. `cancelled`: the player stopped it;
/// nothing was left half done (prepare.rs `undo`).
#[derive(serde::Serialize, Clone)]
pub(crate) struct Done {
    pub(crate) ok: bool,
    pub(crate) error: Option<String>,
    pub(crate) cancelled: bool,
}

/// Prepares the game (from the cartridge the player gave, or the copy already made). Sends
/// `prepare-step` at each step, then `prepare-done`. `any`: the cartridge was added from the game
/// menu, any version is welcome; otherwise it was given for the version shown, and once another
/// version is installed, a cartridge of the wrong version is refused.
#[tauri::command]
pub(crate) fn prepare_game(app: tauri::AppHandle, cartridge: Option<String>, any: Option<bool>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        // The mobile service owns compilation; never spawn the desktop toolchain.
        let cartridge = cartridge.ok_or(fail("prepare.cartridgeMissing"))?;
        let job = OPS.start_prepare().map_err(fail)?;
        *prep_seen() = (None, None);
        std::thread::spawn(move || {
            let expected = if any.unwrap_or(false) { None } else {
                tauri::async_runtime::block_on(crate::mobile::inventory(&app)).ok()
                    .filter(|inv| inv.modules.iter().any(|m| m.compatible)).map(|_| game::version().code)
            };
            match tauri::async_runtime::block_on(crate::mobile::prepare(&app, cartridge, expected)) {
                Ok(started) => {
                    let code = started.game_code;
                    prep_seen().1 = Some(code.clone());
                    let _ = app.emit("prepare-step", prepare::Step { step: "detected", progress: 0.0, detail: code.clone() });
                    finish_mobile_preparation(app, job, Some(code));
                }
                Err(error) => {
                    let cancelled = OPS.prepare.cancelling() || error.contains("prepare.cancelled");
                    let key = ["prepare.noGameKit", "prepare.noKit", "prepare.cartridgeMissing", "prepare.cartridgeReadFailed", "prepare.alreadyRunning", "prepare.closeGame"]
                        .into_iter().find(|k| error.contains(k)).unwrap_or("prepare.extractFailed");
                    drop(job);
                    let _ = app.emit("prepare-done", Done { ok: false, error: (!cancelled).then(|| fail(key).into()), cancelled });
                }
            }
        });
        return Ok(());
    }
    #[cfg(not(target_os = "android"))]
    {
    OPS.check_idle("prepare.closeGame", "prepare.alreadyRunning").map_err(fail)?;
    let d = dirs();
    let from = cartridge.map(PathBuf::from);
    let expected = if any.unwrap_or(false) { None } else { prepare::expected_version(&d) };
    let is_3ds = match &from {
        Some(p) => {
            cartridge::identify_cached(&d.cartridge_meta(), p)
                .map(|m| m.format == "3ds")
                .unwrap_or_else(|_| cartridge::is_3ds_file(p))
                || expected.is_some_and(|v| v.is_3ds())
        }
        None => game::version().is_3ds(),
    };
    let sdk_ds = if is_3ds { None } else { Some(prepare::Sdk::open(prepare::sdk_dir(&d)).ok_or(fail("prepare.noKit"))?) };
    let sdk_3ds = if is_3ds {
        let s = prepare_3ds::Sdk3ds::open(prepare_3ds::sdk_dir(&d));
        if from.is_none() && s.is_none() {
            return Err(fail("prepare.noGameKit").into());
        }
        s
    } else {
        None
    };
    let job = OPS.start_prepare().map_err(fail)?;
    *prep_seen() = (None, None);
    std::thread::spawn(move || {
        // Held to the end of the thread, even if the preparation panics: it is then over.
        let _job = job;
        let emitter = app.clone();
        let report = move |s: prepare::Step| {
            {
                let mut seen = prep_seen();
                if s.step == "detected" {
                    seen.1 = Some(s.detail.clone());
                } else {
                    seen.0 = Some(s.clone());
                }
            }
            let _ = emitter.emit("prepare-step", s);
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if is_3ds {
                prepare_3ds::prepare(&d, sdk_3ds.as_ref(), from.as_deref(), expected, &report, &OPS.prepare.cancel)
            } else {
                prepare::prepare(&d, sdk_ds.as_ref().unwrap(), from.as_deref(), expected, &report, &OPS.prepare.cancel)
            }
        }))
        .unwrap_or_else(|_| Err(fail("prepare.crashed").into()));
        let cancelled = result.as_ref().err().is_some_and(|e| prepare::is_cancelled(e));
        drop(_job);
        let _ = app.emit("prepare-done", Done { ok: result.is_ok(), error: result.err(), cancelled });
    });
    Ok(())
    }
}

/// Stops the preparation: at once for a running program, else at the next step. What was being
/// added is taken away again (prepare.rs `undo`); `prepare-done` then says `cancelled`.
#[tauri::command]
pub(crate) async fn cancel_prepare(app: tauri::AppHandle) -> bool {
    let asked = OPS.prepare.request_cancel();
    #[cfg(target_os = "android")]
    if asked { let _ = crate::mobile::cancel_preparation(&app).await; }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    asked
}

#[cfg(target_os = "android")]
fn finish_mobile_preparation(app: tauri::AppHandle, job: process::Running<'_>, code: Option<String>) {
    let result = loop {
        match tauri::async_runtime::block_on(crate::mobile::preparation_status(&app)) {
            Ok(s) if s.running => {
                let percent = f64::from(s.percent.min(100));
                // The native service reports overall progress. Convert to the existing
                // shared UI phases; never invent compiler file counts.
                let (step, progress) = if percent < 4.0 { ("read", percent / 4.0) }
                    else if percent < 8.0 { ("recompile", (percent - 4.0) / 4.0) }
                    else if percent < 95.0 { ("compile", (percent - 8.0) / 87.0) }
                    else { ("link", (percent - 95.0) / 5.0) };
                let step = prepare::Step { step, progress, detail: String::new() };
                prep_seen().0 = Some(step.clone());
                let _ = app.emit("prepare-step", step);
            }
            Ok(s) => break Some(s.code),
            Err(_) => break None,
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    };
    let mut ok = result == Some(0);
    if ok {
        let installed = tauri::async_runtime::block_on(crate::mobile::inventory(&app)).ok();
        ok = installed.as_ref().is_some_and(|inv| inv.modules.iter().any(|m| m.compatible && code.as_ref().is_none_or(|c| c == &m.game_code)));
        if ok {
            if let Some(v) = code.as_deref().and_then(cartridge::version_of) {
                let _ = crate::mobile::choose_after_preparing(&app, v);
                if let Some(data) = paths::mobile_game_storage(v) {
                    let d = paths::Paths::single(data);
                    backfill_version_art(&d, v, true);
                    let _ = app.asset_protocol_scope().allow_directory(d.art_of(v), true);
                }
            }
        }
    }
    let cancelled = !ok && (result == Some(2) || OPS.prepare.cancelling());
    let key = match result { Some(3) => "prepare.noGameKit", Some(4) => "prepare.diskFull", Some(5) => "prepare.kitTooOld", Some(6) => "prepare.cartridgeReadFailed", _ => "prepare.compileFailed" };
    drop(job);
    let _ = app.emit("prepare-done", Done { ok, error: (!ok && !cancelled).then(|| fail(key).into()), cancelled });
}
