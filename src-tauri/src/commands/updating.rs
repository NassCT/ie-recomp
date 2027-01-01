//! New versions of the launcher and of the kits.

use super::*;

/// An installed version and the latest published one.
#[derive(serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Versions {
    pub(crate) current: Option<String>,
    pub(crate) latest: Option<String>,
    pub(crate) notes: Option<String>,
    pub(crate) date: Option<String>,
    /// Every published version of the series, most recent first: their notes stay readable.
    pub(crate) history: Vec<PastVersion>,
    /// The kit comes from `IE_RECOMP_DEV_KIT` (development): no kit update is offered.
    pub(crate) dev: bool,
}

/// A published version and its notes.
#[derive(serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PastVersion {
    pub(crate) version: String,
    pub(crate) notes: Option<String>,
    pub(crate) date: Option<String>,
}

#[derive(serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateStatus {
    pub(crate) launcher: Versions,
    pub(crate) kit: Versions,
    /// Inazuma Eleven 3's kit (updates.rs, `game3ds-vX.Y.Z`): `current` is empty until the player
    /// downloads it from the game's page.
    pub(crate) kit3ds: Versions,
    pub(crate) error: Option<String>,
    /// Installed by a game catalog (catalog.rs): its name, or "" when it does not say it.
    pub(crate) managed: Option<String>,
    /// A portable copy (updates.rs, `portable`): it never updates itself nor asks GitHub.
    pub(crate) portable: bool,
    /// A Linux AppImage, which replaces itself (appimage.rs): the kits are inside, and come with the launcher.
    pub(crate) kits_inside: bool,
    /// A failed Android inventory read is not proof of a portable preview.
    pub(crate) inventory_unknown: bool,
}

/// The installed versions and the latest published ones (a single request to GitHub, no account).
/// When `local_only` is true, returns only the locally installed versions and managed/portable
/// flags without contacting GitHub (respecting `checkUpdates === false`).
#[tauri::command]
pub(crate) async fn update_status(app: tauri::AppHandle, local_only: Option<bool>) -> UpdateStatus {
    #[cfg(target_os = "android")]
    {
        let mut status = UpdateStatus::default();
        status.launcher.current = Some(env!("CARGO_PKG_VERSION").to_string());
        let Ok(inv) = crate::mobile::inventory(&app).await else {
            status.inventory_unknown = true;
            status.error = Some(fail("game.inventoryUnavailable").into());
            return status;
        };
        status.kit.current = Some(inv.engine_version);
        if !inv.engine_3ds_version.is_empty() { status.kit3ds.current = Some(inv.engine_3ds_version); }
        // The APK carries both game-free native hosts. No PC update is offered,
        // and a private preview never tries installing the official app.
        status.portable = inv.preview;
        if !inv.preview && !local_only.unwrap_or(false) {
            match tauri::async_runtime::spawn_blocking(updates::releases).await {
                Ok(Ok(releases)) => {
                    let releases = updates::android_launcher_history(&releases);
                    if let Some(r) = releases.first() {
                        status.launcher.latest = r.version().map(|v| v.to_string());
                        status.launcher.notes = r.body.clone();
                        status.launcher.date = r.published_at.clone();
                    }
                    status.launcher.history = releases.into_iter().map(|r| PastVersion {
                        version: r.version().map(|v| v.to_string()).unwrap_or_default(), notes: r.body, date: r.published_at,
                    }).collect();
                }
                Ok(Err(e)) => status.error = Some(e),
                Err(_) => status.error = Some(fail("updates.network").detail("release check interrupted").into()),
            }
        }
        return status;
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    #[cfg(not(target_os = "android"))]
    { let local = local_only.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let kits = Kits { ds: prepare::Sdk::open(prepare::sdk_dir(&dirs())).map(|s| s.version), n3ds: updates::installed_kit3ds(&dirs()),
            skipped: [updates::kit_dir(&dirs()), updates::kit3ds_dir(&dirs())].map(|k| kit_trial::skipped(&k)) };
        let dev_error = DEV_KIT_ERROR.lock().ok().and_then(|e| e.clone());
        #[cfg(target_os = "linux")]
        if appimage::here().is_some() {
            return appimage_status(&dirs(), kits, dev_error, local, updates::releases);
        }
        status_of_mode(kits, catalog::managed_by(), updates::portable(), updates::dev_kit_source().is_some(), dev_error, local, updates::releases)
    })
    .await
    .unwrap_or_default()
    }
}

/// An AppImage: only the launcher is looked for, and with its AppImage.
#[cfg(target_os = "linux")]
pub(crate) fn appimage_status(paths: &paths::Paths, kits: Kits, dev_error: Option<String>, local_only: bool, releases: impl FnOnce() -> Result<Vec<updates::Release>, String>) -> UpdateStatus {
    let mut st = status_of_mode(kits, None, false, updates::dev_kit_source().is_some(), dev_error, true, || Ok(Vec::new()));
    st.kits_inside = true;
    if local_only {
        return st;
    }
    match releases() {
        Ok(list) => {
            if let Some(r) = appimage::latest(paths, &list) {
                st.launcher.latest = r.version().map(|x| x.to_string());
                st.launcher.notes = r.body.clone();
                st.launcher.date = r.published_at.clone();
            }
            for (v, kind) in [(&mut st.launcher, updates::Kind::Launcher), (&mut st.kit, updates::Kind::Kit), (&mut st.kit3ds, updates::Kind::Kit3ds)] {
                v.history = past(&list, kind);
            }
        }
        Err(e) => st.error = Some(e),
    }
    st
}

/// The page is there. After an update that did not start: the version the player was brought back from (appimage.rs).
#[tauri::command]
pub(crate) async fn page_up() -> Option<String> {
    #[cfg(target_os = "linux")]
    return blocking_or_default(|| appimage::page_up(&dirs())).await;
    #[cfg(not(target_os = "linux"))]
    None
}

/// The page has lived ten seconds.
#[tauri::command]
pub(crate) async fn page_settled() {
    #[cfg(target_os = "linux")]
    blocking_or_default(appimage::settled).await
}

/// The kits installed: the DS games', and Inazuma Eleven 3's.
#[derive(Default)]
pub(crate) struct Kits {
    pub(crate) ds: Option<String>,
    pub(crate) n3ds: updates::InstalledKit3ds,
    /// The versions the player went back from (kit_trial.rs), DS then 3DS: not offered again.
    pub(crate) skipped: [Option<semver::Version>; 2],
}

/// `update_status` without the system: the installed DS kit, who installed the launcher, a portable
/// copy, a development kit (`IE_RECOMP_DEV_KIT`) and why it failed, and the published versions.
#[cfg(test)]
pub(crate) fn status_of(
    kit: Option<String>,
    managed: Option<&str>,
    portable: bool,
    dev: bool,
    dev_error: Option<String>,
    releases: impl FnOnce() -> Result<Vec<updates::Release>, String>,
) -> UpdateStatus {
    status_of_mode(Kits { ds: kit, ..Kits::default() }, managed, portable, dev, dev_error, false, releases)
}

pub(crate) fn status_of_mode(
    kits: Kits,
    managed: Option<&str>,
    portable: bool,
    dev: bool,
    dev_error: Option<String>,
    local_only: bool,
    releases: impl FnOnce() -> Result<Vec<updates::Release>, String>,
) -> UpdateStatus {
    let mut st = UpdateStatus::default();
    st.launcher.current = Some(env!("CARGO_PKG_VERSION").to_string());
    st.kit.current = kits.ds;
    st.kit3ds.current = kits.n3ds.version;
    st.kit3ds.dev = kits.n3ds.dev;
    // A development kit is shown as such in every case, the portable copies and the catalogs'
    // included (the AppImage is a portable copy: 0.1.31's badge never showed there).
    st.kit.dev = dev;
    if dev {
        st.error = dev_error.clone();
    }
    if let Some(by) = managed {
        st.managed = Some(by.to_string());
        return st;
    }
    // A portable copy: no request at all, the player downloads new versions by hand.
    if portable {
        st.portable = true;
        return st;
    }
    if local_only {
        return st;
    }
    match releases() {
        Ok(list) => {
            for (v, kind, skipped) in [(&mut st.kit, updates::Kind::Kit, kits.skipped[0].as_ref()), (&mut st.launcher, updates::Kind::Launcher, None)] {
                if let Some(r) = updates::latest_kit(&list, kind, skipped) {
                    v.latest = r.version().map(|x| x.to_string());
                    v.notes = r.body.clone();
                    v.date = r.published_at.clone();
                }
                v.history = past(&list, kind);
            }
            // The 3DS kit: only a version published for this computer, and never over a kit used
            // as it is (IE_3DS_KIT_DIR, bundled beside the launcher).
            let v = &mut st.kit3ds;
            if let Some(r) = updates::latest_kit(&list, updates::Kind::Kit3ds, kits.skipped[1].as_ref()).filter(|r| !kits.n3ds.fixed && r.kit3ds_asset().is_some()) {
                v.latest = r.version().map(|x| x.to_string());
                v.notes = r.body.clone();
                v.date = r.published_at.clone();
            }
            v.history = past(&list, updates::Kind::Kit3ds);
        }
        Err(e) => st.error = Some(e),
    }
    // A development kit is never replaced by a published one.
    if dev {
        st.kit.latest = None;
        st.kit.notes = None;
        st.kit.date = None;
        if dev_error.is_some() {
            st.error = dev_error;
        }
    }
    st
}

/// Every published version of a series, most recent first, with its notes.
fn past(list: &[updates::Release], kind: updates::Kind) -> Vec<PastVersion> {
    updates::history_of(list, kind)
        .into_iter()
        .map(|r| PastVersion { version: r.version().map(|x| x.to_string()).unwrap_or_default(), notes: r.body.clone(), date: r.published_at.clone() })
        .collect()
}

/// Why the development kit could not be installed at startup (shown in Settings › Updates).
pub(crate) static DEV_KIT_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// At startup, with `IE_RECOMP_DEV_KIT`: installs that kit if it changed (updates.rs). Before the
/// interface asks where the game stands, so that a new kit rebuilds the game like a kit update.
pub(crate) fn sync_dev_kit() {
    let Some(src) = updates::dev_kit_source() else { return };
    match updates::sync_dev_kit(&dirs(), &src) {
        Ok(Some(v)) => eprintln!("[dev kit] {} installed (version {v})", src.display()),
        Ok(None) => {}
        Err(e) => {
            eprintln!("[dev kit] {}: {e}", src.display());
            if let Ok(mut slot) = DEV_KIT_ERROR.lock() {
                *slot = Some(e);
            }
        }
    }
}

/// At the window's start: a game left alone by the last launcher (« close on play ») that did not really start.
#[tauri::command]
pub(crate) async fn failed_start() -> Option<kit_trial::Trouble> {
    blocking_or_default(|| kit_trial::catch_up(&dirs())).await
}

/// After a game that stops as soon as it starts (kit_trial.rs): the kit before takes its place again. Returns its version.
#[tauri::command]
pub(crate) async fn kit_go_back(game_code: String) -> Result<String, String> {
    blocking(move || {
        let _job = OPS.start_update().map_err(fail)?;
        let v = cartridge::version_of(&game_code).ok_or_else(|| fail("game.editionChanged"))?;
        kit_trial::go_back(&dirs(), v)
    })
    .await
}

#[derive(serde::Serialize, Clone)]
pub(crate) struct UpdateDone {
    pub(crate) target: &'static str,
    pub(crate) ok: bool,
    pub(crate) version: Option<String>,
    pub(crate) error: Option<String>,
}

/// Updates the kit (`kit`) or the launcher (`launcher`). Sends `update-step` then `update-done`.
/// The updated launcher restarts by itself.
#[tauri::command]
pub(crate) fn update(app: tauri::AppHandle, target: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        if target != "launcher" { return Err(fail("updates.noKitForSystem").with("version", "Android").into()); }
        let job = OPS.start_update().map_err(fail)?;
        std::thread::spawn(move || {
            let result = update_mobile_launcher(&app);
            drop(job);
            let ok = result.is_ok();
            let (version, error) = match result { Ok(v) => (Some(v), None), Err(e) => (None, Some(e)) };
            // A successful installation usually lets Android replace the old
            // process, not the desktop launcher's restart mechanism.
            let _ = app.emit("update-done", UpdateDone { target: "launcher", ok, version, error });
        });
        return Ok(());
    }
    #[cfg(not(target_os = "android"))]
    {
    let target: &'static str = match target.as_str() {
        "kit" => "kit",
        "kit3ds" => "kit3ds",
        "launcher" => "launcher",
        _ => return Err(fail("updates.unknownTarget").with("target", target).into()),
    };
    let job = OPS.start_update().map_err(fail)?;
    std::thread::spawn(move || {
        // RAII guard ensures `OPS.update` is always cleared when the thread exits, even on panic.
        let _job = job;
        let emitter = app.clone();
        let report = move |s: updates::Step| {
            let _ = emitter.emit("update-step", s);
        };
        let d = dirs();
        let mut placed = None;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if target == "kit" {
                updates::update_kit(&d, &report)
            } else if target == "kit3ds" {
                updates::update_kit_3ds(&d, &report)
            } else {
                updates::update_launcher(&d, &report).map(|(v, p)| {
                    placed = Some(p);
                    v
                })
            }
        }))
        .unwrap_or_else(|_| Err(fail("updates.network").detail("update interrupted unexpectedly").into()));
        drop(_job);
        let ok = result.is_ok();
        let (version, error) = match result {
            Ok(v) => (Some(v), None),
            Err(e) => (None, Some(e)),
        };
        let _ = app.emit("update-done", UpdateDone { target, ok, version, error });
        if ok && target == "launcher" {
            std::thread::sleep(std::time::Duration::from_millis(800));
            match placed {
                // The installer waits for the launcher to close, then restarts it.
                Some(updates::Placed::Installer) => app.exit(0),
                // macOS: the new disk image is open; the player puts the new app in place.
                Some(updates::Placed::DiskImage) => {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    app.exit(0)
                }
                #[cfg(target_os = "linux")]
                Some(updates::Placed::Watched) => app.exit(0),
                _ => app.restart(),
            }
        }
    });
    Ok(())
    }
}

#[cfg(target_os = "android")]
fn update_mobile_launcher(app: &tauri::AppHandle) -> Result<String, String> {
    let inv = tauri::async_runtime::block_on(crate::mobile::inventory(app))?;
    if inv.preview { return Err(fail("updates.portable").into()); }
    let _ = app.emit("update-step", updates::Step { step: "check", progress: -1.0 });
    let releases = updates::android_launcher_history(&updates::releases()?);
    let rel = releases.first().ok_or(fail("updates.noLauncherRelease"))?;
    let version = rel.version().ok_or(fail("updates.noLauncherRelease"))?;
    let current = updates::parse_version(env!("CARGO_PKG_VERSION")).ok_or(fail("updates.noLauncherRelease"))?;
    if version <= current { return Err(fail("updates.noLauncherForSystem").with("version", version).into()); }
    let asset = updates::android_launcher_asset(rel).ok_or_else(|| fail("updates.noLauncherForSystem").with("version", &rel.tag_name))?;
    let cache = app.path().data_dir().map_err(|e| e.to_string())?.join("cache/ie-recomp-updates");
    let apk = cache.join(&asset.name);
    updates::fetch_checked(rel, asset, &apk, &mut |p| { let _ = app.emit("update-step", updates::Step { step: "download", progress: p }); })?;
    let _ = app.emit("update-step", updates::Step { step: "install", progress: -1.0 });
    let version = version.to_string();
    let installed = tauri::async_runtime::block_on(crate::mobile::install_update(app, &apk, &version));
    // When the system installer returns, it has consumed or refused the file.
    // A replacement may kill this process; any residual APK is only cache data.
    let _ = std::fs::remove_file(&apk);
    installed.map(|()| version)
}
