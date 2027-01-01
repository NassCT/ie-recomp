//! Preparing the game from the cartridge.

use super::*;

use super::preparation_tracker::{Tracker, Snapshot};

/// A desktop Step is unchanged. Android carries separately optional actual
/// native details, never encoded as the desktop percent or detail string.
#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TrackedStep {
    #[serde(flatten)]
    step: prepare::Step,
    #[cfg(target_os = "android")]
    #[serde(skip_serializing_if = "Option::is_none")]
    compile_measurement: Option<crate::mobile::CompileMeasurement>,
    #[cfg(target_os = "android")]
    #[serde(skip_serializing_if = "Option::is_none")]
    native_elapsed_ms: Option<u64>,
    #[cfg(target_os = "android")]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    battery_low: bool,
}
impl From<prepare::Step> for TrackedStep {
    fn from(step: prepare::Step) -> Self {
        Self {
            step,
            #[cfg(target_os = "android")]
            compile_measurement: None,
            #[cfg(target_os = "android")]
            native_elapsed_ms: None,
            #[cfg(target_os = "android")]
            battery_low: false,
        }
    }
}

/// Status of the actual preparation, not of unrelated OPS reservations.
#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrepStatus {
    pub(crate) job_id: Option<u64>,
    pub(crate) running: bool,
    pub(crate) cancelling: bool,
    pub(crate) unknown: bool,
    pub(crate) step: Option<TrackedStep>,
    pub(crate) detected: Option<String>,
    pub(crate) terminal: Option<Done>,
    pub(crate) elapsed_ms: Option<u64>,
    pub(crate) observed_only: bool,
    pub(crate) native_recovered: bool,
    pub(crate) native_interrupted: bool,
}

static PREPARATION: std::sync::Mutex<Tracker<TrackedStep, Done>> = std::sync::Mutex::new(Tracker::new());

fn prep_state() -> std::sync::MutexGuard<'static, Tracker<TrackedStep, Done>> {
    PREPARATION.lock().unwrap_or_else(|e| e.into_inner())
}

impl From<Snapshot<TrackedStep, Done>> for PrepStatus {
    fn from(s: Snapshot<TrackedStep, Done>) -> Self {
        Self { job_id: s.id, running: s.running, cancelling: s.cancelling, unknown: s.unknown, step: s.step,
            detected: s.detected, terminal: s.terminal, elapsed_ms: s.elapsed_ms, observed_only: s.observed_only, native_recovered: false, native_interrupted: false }
    }
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct StepEvent {
    job_id: u64,
    #[serde(flatten)]
    step: TrackedStep,
}

fn emit_step(app: &tauri::AppHandle, id: u64, s: prepare::Step) {
    emit_tracked_step(app, id, s.into());
}

fn emit_tracked_step(app: &tauri::AppHandle, id: u64, s: TrackedStep) {
    let accepted = if s.step.step == "detected" {
        prep_state().report(id, None, Some(s.step.detail.clone()))
    } else {
        prep_state().report(id, Some(s.clone()), None)
    };
    if accepted { let _ = app.emit("prepare-step", StepEvent { job_id: id, step: s }); }
}

fn finish(app: &tauri::AppHandle, job: process::Running<'_>, done: Done) {
    // Record the terminal outcome while still holding this job's guard, then
    // release it. An event delivered after the next job starts has its old ID.
    let recorded = prep_state().finish(done.job_id, done.clone());
    drop(job);
    if recorded { let _ = app.emit("prepare-done", done); }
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
pub(crate) async fn readiness(app: tauri::AppHandle) -> Result<prepare::Readiness, String> {
    #[cfg(target_os = "android")]
    {
        let inv = crate::mobile::inventory(&app).await?;
        let v = crate::mobile::select_current(&app, &inv);
        let ready = inv.modules.iter().any(|m| m.game_code == v.code && m.compatible);
        return Ok(if ready { prepare::Readiness::Ready } else { prepare::Readiness::NeedsCartridge });
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    #[cfg(not(target_os = "android"))]
    tauri::async_runtime::spawn_blocking(|| {
        let d = dirs();
        prepare::readiness(&d, prepare::Sdk::open(prepare::sdk_dir(&d)).as_ref())
    })
    .await
    .map_err(|e| e.to_string())
}

/// The preparation in progress or its retained result (events can be missed
/// during an Android activity/window recreation).
#[tauri::command]
pub(crate) async fn prepare_status(app: tauri::AppHandle) -> PrepStatus {
    #[cfg(target_os = "android")]
    {
        let sequence = {
            let tracker = prep_state();
            if tracker.active() { return tracker.snapshot().into(); }
            tracker.sequence()
        };
        let mut lease = native_preparation_lease();
        // Another operation can use OPS.prepare without being a compilation.
        // Querying the native plugin can also install finished output, so don't
        // do that while an unrelated reservation owns it.
        let status = if OPS.prepare.busy() { None } else {
            let status = crate::mobile::preparation_status(&app).await.ok();
            lease = native_preparation_lease();
            status
        };
        let observed_active = lease == Some(true) || status.as_ref().is_some_and(|s| s.running);
        let mut tracker = prep_state();
        // An older asynchronous query must not activate or replace a new job.
        if tracker.sequence() != sequence || tracker.active() { return tracker.snapshot().into(); }
        if observed_active {
            if let Ok(job) = OPS.start_prepare() {
                let Some(id) = tracker.begin(true) else { drop(job); return tracker.snapshot().into(); };
                if status.is_none() { tracker.unknown(id); }
                let snapshot = tracker.snapshot().into();
                drop(tracker);
                let app = app.clone();
                std::thread::spawn(move || finish_mobile_preparation(app, job, id, None, None, true));
                return snapshot;
            }
            // The native service is alive, but another short reservation has
            // not released yet. Keep polling rather than claiming idle.
            let mut out: PrepStatus = tracker.snapshot().into();
            out.job_id = None;
            out.running = true;
            out.unknown = true;
            out.terminal = None;
            out.step = None;
            out.detected = None;
            out.elapsed_ms = None;
            out.observed_only = true;
            return out;
        }
        let mut out: PrepStatus = tracker.snapshot().into();
        out.unknown = lease.is_none() || (status.is_none() && !OPS.prepare.busy());
        // Startup can discover that the native service already finished and
        // installed its module while the launcher was away. No edition/result
        // is guessed here; the UI only refreshes its real library.
        out.native_recovered = !out.unknown && out.terminal.is_none()
            && status.as_ref().is_some_and(|s| s.code != -2);
        out.native_interrupted = out.native_recovered && status.as_ref().is_some_and(|s| s.code == -1 || s.code == 2);
        return out;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        prep_state().snapshot().into()
    }
}

/// The result of a preparation, sent with `prepare-done`. `cancelled`: the player stopped it;
/// nothing was left half done (prepare.rs `undo`).
#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Done {
    pub(crate) job_id: u64,
    pub(crate) ok: bool,
    pub(crate) error: Option<String>,
    pub(crate) cancelled: bool,
    /// The compiler finished while its original edition was not available to
    /// the launcher. Refresh the actual library, without attributing success
    /// to a selected cartridge.
    pub(crate) recovered: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) native_elapsed_ms: Option<u64>,
}

/// Prepares the game (from the cartridge the player gave, or the copy already made). Sends
/// `prepare-step` at each step, then `prepare-done`. `any`: the cartridge was added from the game
/// menu, any version is welcome; otherwise it was given for the version shown, and once another
/// version is installed, a cartridge of the wrong version is refused.
#[tauri::command]
pub(crate) fn prepare_game(app: tauri::AppHandle, cartridge: Option<String>, any: Option<bool>, reprepare_code: Option<String>) -> Result<u64, String> {
    #[cfg(target_os = "android")]
    {
        // A launcher process can restart while the native compiler holds its
        // independent lease. Do not start a parallel cartridge preparation.
        let cartridge = cartridge.ok_or(fail("prepare.cartridgeMissing"))?;
        match native_preparation_lease() {
            Some(true) => return Err(fail("prepare.alreadyRunning").into()),
            None => return Err(fail("prepare.statusUnavailable").into()),
            Some(false) => {}
        }
        let (job, version) = crate::mobile::reserve_preparation()?;
        let requested_code = version.code; // snapshot before any await
        if let Some(code) = reprepare_code.as_deref() {
            if !crate::preparation_provenance::valid_reprepare_request(requested_code, code, any.unwrap_or(false)) {
                return Err(fail("prepare.wrongReprepareEdition").into());
            }
        }
        let id = prep_state().begin(false).ok_or(fail("prepare.alreadyRunning"))?;
        std::thread::spawn(move || {
            let expected = if reprepare_code.is_some() {
                Some(requested_code)
            } else if any.unwrap_or(false) { None } else {
                match tauri::async_runtime::block_on(crate::mobile::inventory(&app)) {
                    Ok(inv) => inv.modules.iter().any(|m| m.compatible).then_some(requested_code),
                    Err(_) => {
                        // Failure to check the library is not permission to
                        // prepare another edition than the one the player chose.
                        finish(&app, job, Done { job_id: id, ok: false,
                            error: Some(fail("prepare.statusUnavailable").into()), cancelled: false, recovered: false, native_elapsed_ms: None });
                        return;
                    }
                }
            };
            match tauri::async_runtime::block_on(crate::mobile::prepare(&app, cartridge, expected, reprepare_code.as_deref())) {
                Ok(started) => {
                    let code = started.game_code;
                    emit_step(&app, id, prepare::Step { step: "detected", progress: 0.0, detail: code.clone() });
                    finish_mobile_preparation(app, job, id, Some(code), None, false);
                }
                Err(error) => {
                    let cancelled = OPS.prepare.cancelling() || error.contains("prepare.cancelled");
                    let key = ["prepare.noGameKit", "prepare.noKit", "prepare.cartridgeMissing", "prepare.cartridgeReadFailed", "prepare.alreadyRunning", "prepare.closeGame",
                        "prepare.reprepareRequired", "prepare.reprepareConfirmAgain", "prepare.wrongReprepareEdition"]
                        .into_iter().find(|k| error.contains(k)).unwrap_or("prepare.extractFailed");
                    let key = match key { "prepare.cartridgeReadFailed" | "prepare.extractFailed" => "prepare.mobileReadFailed", _ => key };
                    let error = String::from(fail(key));
                    let done = Done { job_id: id, ok: false, error: (!cancelled).then_some(error), cancelled, recovered: key == "prepare.alreadyRunning", native_elapsed_ms: None };
                    // A rejected bridge response does not prove that the service
                    // never started. Resolve the real status/lease before release.
                    finish_mobile_preparation(app, job, id, None, Some(done), false);
                }
            }
        });
        return Ok(id);
    }
    #[cfg(not(target_os = "android"))]
    {
    if reprepare_code.is_some() { return Err(fail("prepare.wrongReprepareEdition").into()); }
    let job = OPS.start_prepare().map_err(fail)?;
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
    let id = prep_state().begin(false).ok_or(fail("prepare.alreadyRunning"))?;
    std::thread::spawn(move || {
        let emitter = app.clone();
        let report = move |s: prepare::Step| emit_step(&emitter, id, s);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if is_3ds {
                prepare_3ds::prepare(&d, sdk_3ds.as_ref(), from.as_deref(), expected, &report, &OPS.prepare.cancel)
            } else {
                prepare::prepare(&d, sdk_ds.as_ref().unwrap(), from.as_deref(), expected, &report, &OPS.prepare.cancel)
            }
        }))
        .unwrap_or_else(|_| Err(fail("prepare.crashed").into()));
        let cancelled = result.as_ref().err().is_some_and(|e| prepare::is_cancelled(e));
        finish(&app, job, Done { job_id: id, ok: result.is_ok(), error: result.err(), cancelled, recovered: false, native_elapsed_ms: None });
    });
    Ok(id)
    }
}

/// Cancel the actual preparation, never another operation reusing the OPS
/// guard. An event from an earlier job cannot cancel the current one.
#[tauri::command]
pub(crate) async fn cancel_prepare(app: tauri::AppHandle, job_id: Option<u64>) -> bool {
    let asked = {
        let mut tracker = prep_state();
        tracker.cancel(job_id) && OPS.prepare.request_cancel()
    };
    #[cfg(target_os = "android")]
    if asked { let _ = crate::mobile::cancel_preparation(&app).await; }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    asked
}

/// A missing or unreadable status RPC is not necessarily a stopped process.
#[cfg(target_os = "android")]
fn native_preparation_lease() -> Option<bool> {
    let files = paths::mobile_storage()?.parent()?;
    crate::mobile_lease::game_running(&files.join("preparation.lock")).ok()
}

#[cfg(target_os = "android")]
fn finish_mobile_preparation(
    app: tauri::AppHandle, job: process::Running<'_>, id: u64, code: Option<String>,
    initial_error: Option<Done>, mut observed_running: bool,
) {
    use super::preparation_tracker::{native_state, native_end, NativeState, NativeEnd};
    let mut retries = 0u32;
    let mut observed_lease = false;
    // The Java launch and acquisition of the compiler lease are separate.
    // After an accepted launch, allow its documented startup grace rather
    // than mistaking a previous idle record for this job's end.
    let grace = std::time::Instant::now() + std::time::Duration::from_secs(if initial_error.is_some() { 2 } else { 10 });
    let result = loop {
        if OPS.prepare.cancelling() {
            // Idempotent; if the first cancellation was lost during an
            // activity recreation, retry it while this real job still lives.
            let _ = tauri::async_runtime::block_on(crate::mobile::cancel_preparation(&app));
        }
        let status = tauri::async_runtime::block_on(crate::mobile::preparation_status(&app)).ok();
        let lease = native_preparation_lease();
        observed_lease |= lease == Some(true);
        observed_running |= lease == Some(true) || status.as_ref().is_some_and(|s| s.running);
        match native_state(status.as_ref().map(|s| s.running), lease) {
            NativeState::Running => {
                retries = 0;
                if let Some(status) = status.as_ref().filter(|s| s.running) {
                    // Never infer a native phase or denominator from the
                    // historical weighted percentage. Unknown stays unknown.
                    if let Some(label) = crate::preparation_measurement::stage_label(status.stage) {
                        let compile_measurement = status.compile_measurement.as_ref()
                            .filter(|m| m.valid(status.stage)).cloned();
                        emit_tracked_step(&app, id, TrackedStep {
                            step: prepare::Step { step: label, progress: -1.0, detail: String::new() },
                            compile_measurement,
                            native_elapsed_ms: crate::preparation_measurement::duration_ms(status.native_elapsed_ms),
                            battery_low: status.battery_low,
                        });
                    } else {
                        prep_state().unknown(id);
                    }
                } else {
                    // The OS sees an active compiler but its progress report is
                    // unavailable/stale. Preserve its last reported stage.
                    prep_state().unknown(id);
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            NativeState::Idle if !observed_running && std::time::Instant::now() < grace => {
                prep_state().unknown(id);
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            NativeState::Idle => break status.expect("idle status is present"),
            NativeState::Unknown => {
                prep_state().unknown(id);
                retries = (retries + 1).min(5);
                // Keep the reservation until a successful status and the OS
                // lease agree that the compiler is no longer active.
                std::thread::sleep(std::time::Duration::from_secs(u64::from(retries)));
            }
        }
    };

    if let Some(mut done) = initial_error {
        // A failed preflight with no actual lease must not become a successful
        // compilation because the native status file still contains yesterday's
        // completion. A duplicate-start response may have followed an existing
        // job; its completion is a library refresh, not a cartridge attribution.
        if !observed_lease && !(done.recovered && observed_running && result.code == 0) {
            done.recovered = false;
            finish(&app, job, done);
            return;
        }
    }
    let confirmed = crate::preparation_provenance::committed_edition(code.as_deref(), result.committed_code.as_deref());
    let end = native_end(result.code, observed_running || confirmed.is_some(), OPS.prepare.cancelling());
    let mut ok = end == NativeEnd::Ready && confirmed.is_some();
    if ok {
        let installed = tauri::async_runtime::block_on(crate::mobile::inventory(&app)).ok();
        // An older compatible module of the same edition is not evidence that
        // this preparation replaced it. Require the native verified commit.
        ok = installed.as_ref().is_some_and(|inv| inv.modules.iter().any(|m| m.compatible && confirmed == Some(m.game_code.as_str())));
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
    let cancelled = !ok && end == NativeEnd::Stopped;
    let key = crate::preparation_provenance::commit_error(result.commit_error.as_deref()).unwrap_or(match end {
        NativeEnd::Interrupted | NativeEnd::Ready => "prepare.mobileInterrupted",
        NativeEnd::UnknownCartridge => "prepare.mobileCartridgeUnknown",
        NativeEnd::DiskFull => "prepare.mobileDiskFull",
        NativeEnd::KitTooOld => "prepare.kitTooOld",
        NativeEnd::LocalFileRequired => "prepare.mobileLocalFileRequired",
        _ => "prepare.mobileCompileFailed",
    });
    let native_elapsed_ms = if ok { crate::preparation_measurement::duration_ms(result.native_elapsed_ms) } else { None };
    finish(&app, job, Done { job_id: id, ok, error: (!ok && !cancelled).then(|| fail(key).into()), cancelled,
        recovered: code.is_none() && result.commit_error.is_none(), native_elapsed_ms });
}
