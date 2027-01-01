//! The game's logs and the bug reports.

use super::*;

/// The game's logs (`logs/game/`), most recent first.
#[tauri::command]
pub(crate) async fn list_logs() -> Vec<report::LogFile> {
    #[cfg(target_os = "android")]
    {
        let Ok((edition, data)) = edition_paths(None) else { return Vec::new() };
        return blocking_or_default(move || {
            let mut list = report::list(&report::logs_dir(&data.data));
            // Native filenames have no stem; bind metadata to the captured directory.
            list.retain(|log| report::selected_log_name(&log.name, edition.stem, true));
            for log in &mut list { log.game = edition.stem.to_string(); }
            list
        }).await;
    }
    #[cfg(not(target_os = "android"))]
    blocking_or_default(|| report::list(&report::logs_dir(&root()))).await
}

/// Capture a validated source before any background work. On Android a
/// native filename may exist in several edition folders simultaneously.
fn log_data(name: &str, expected_game: Option<&str>) -> Result<PathBuf, String> {
    #[cfg(target_os = "android")]
    {
        let (edition, data) = edition_paths(None)?;
        if expected_game != Some(edition.stem) {
            return Err(fail("game.editionChanged").into());
        }
        if !report::selected_log_name(name, edition.stem, true) {
            return Err(fail("logs.notALog").with("name", name).into());
        }
        Ok(data.data)
    }
    #[cfg(not(target_os = "android"))]
    {
        if expected_game.is_some_and(|stem| !report::selected_log_name(name, stem, false)) {
            return Err(fail("logs.notALog").with("name", name).into());
        }
        Ok(root())
    }
}

/// A log's text: its end when it is long.
#[tauri::command]
pub(crate) async fn read_log(name: String, expected_game: Option<String>) -> Result<report::LogText, String> {
    let data = log_data(&name, expected_game.as_deref())?;
    blocking(move || report::read(&report::logs_dir(&data), &name, report::SHOWN_LOG_BYTES)).await
}

/// Android picks the destination within the command, after capturing the
/// source directory. Use the same native dialog plugin as the PC frontend.
#[cfg(target_os = "android")]
fn mobile_save_target(app: &tauri::AppHandle, default_name: Option<String>, filter_title: Option<String>, extensions: &[&str]) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog().file().set_file_name(default_name.unwrap_or_default())
        .add_filter(filter_title.unwrap_or_default(), extensions)
        .blocking_save_file().map(|path| path.to_string())
}

/// Copies a log where the player chose. The stem captured before the picker
/// must match on Android; the captured directory cannot retarget the source.
#[tauri::command]
pub(crate) async fn export_log(app: tauri::AppHandle, name: String, path: Option<String>, expected_game: Option<String>, default_name: Option<String>, filter_title: Option<String>) -> Result<bool, String> {
    let data = log_data(&name, expected_game.as_deref())?;
    #[cfg(target_os = "android")]
    let path = match path {
        Some(path) => Some(path),
        None => {
            let dialog = app.clone();
            // blocking_save_file must not occupy the async IPC executor while
            // Android's Activity waits for the player's SAF selection.
            tauri::async_runtime::spawn_blocking(move || mobile_save_target(&dialog, default_name, filter_title, &["log", "txt"]))
                .await.map_err(|e| e.to_string())?
        }
    };
    #[cfg(not(target_os = "android"))]
    let _ = (default_name, filter_title);
    let Some(path) = path else { return Ok(false); };
    #[cfg(target_os = "android")]
    {
        let doc = crate::mobile::export_document(&app, &path, "log.txt").await?;
        let to = doc.path().to_path_buf();
        blocking(move || report::export(&report::logs_dir(&data), &name, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, 32 * 1024 * 1024).await.map(|_| true);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        blocking(move || report::export(&report::logs_dir(&data), &name, std::path::Path::new(&path))).await.map(|_| true)
    }
}

/// Puts a log's text on the clipboard.
#[tauri::command]
pub(crate) async fn copy_log(app: tauri::AppHandle, name: String, expected_game: Option<String>) -> Result<(), String> {
    let data = log_data(&name, expected_game.as_deref())?;
    #[cfg(target_os = "android")]
    {
        let log = blocking(move || report::read(&report::logs_dir(&data), &name, 128 * 1024)).await?;
        return crate::mobile::copy_text(&app, log.text).await;
    }
    #[cfg(not(target_os = "android"))]
    { let _ = app; blocking(move || report::copy(&report::logs_dir(&data), &name)).await }
}

/// What the bug report form fills in by itself.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReportInfo {
    pub(crate) launcher_version: &'static str,
    pub(crate) platform: String,
    /// Reports can be sent (the build has the bot's address); otherwise only saved.
    pub(crate) can_send: bool,
}

#[tauri::command]
pub(crate) fn report_info() -> ReportInfo {
    ReportInfo { launcher_version: env!("CARGO_PKG_VERSION"), platform: report::platform(), can_send: report::REPORT_URL.is_some_and(|u| !u.is_empty()) }
}

/// Folders from which bug-report pictures may be read: the launcher's own `shots` and `data`
/// folders plus standard OS Pictures / Desktop / Downloads folders (never `/` or `$HOME` itself).
pub(crate) fn picture_roots(d: &paths::Paths) -> Vec<PathBuf> {
    let home = dirs::home_dir().and_then(|h| std::fs::canonicalize(h).ok());
    let mut roots = vec![d.shots.clone(), d.data.clone()];
    for dir in [dirs::picture_dir(), dirs::desktop_dir(), dirs::download_dir()].into_iter().flatten() {
        if dir.parent().is_none() {
            continue;
        }
        if let (Some(h), Ok(c)) = (&home, std::fs::canonicalize(&dir)) {
            if &c == h {
                continue;
            }
        }
        if !roots.contains(&dir) {
            roots.push(dir);
        }
    }
    roots
}

/// A picture chosen or dropped on the bug report form, read for it (PNG, JPEG, WebP; 8 MB at most;
/// canonical path restricted to launcher screenshots/data and standard user picture folders).
#[tauri::command]
pub(crate) async fn load_picture(app: tauri::AppHandle, path: String) -> Result<report::Shot, String> {
    #[cfg(target_os = "android")]
    if path.starts_with("content://") {
        let doc = crate::mobile::read_document(&app, &path, report::MAX_SHOT_BYTES as u64).await?;
        return blocking(move || {
            let parent = doc.path().parent().ok_or(fail("report.pathNotAllowed").with("path", "document"))?;
            report::load_picture_in(doc.path(), &[parent.to_path_buf()])
        }).await;
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    blocking(move || {
        let d = dirs();
        report::load_picture_in(std::path::Path::new(&path), &picture_roots(&d))
    }).await
}

/// Bind a report to the form's captured game code, never the active game
/// at the end of a picker. A report without a log can also describe an
/// unprepared game; only that case may use the global launcher directory.
fn report_data(r: &report::Report) -> Result<PathBuf, String> {
    #[cfg(target_os = "android")]
    {
        let edition = r.game_code.as_deref().and_then(cartridge::version_of).ok_or(fail("game.editionChanged"))?;
        if !report::attachment_matches(r, edition.stem, true) {
            return Err(fail("game.editionChanged").into());
        }
        if let Some(data) = paths::mobile_game_storage(edition) { return Ok(data); }
        if r.log.is_some() { return Err(fail("logs.notALog").with("name", r.log.as_deref().unwrap_or("")).into()); }
        paths::mobile_storage().map(std::path::Path::to_path_buf).ok_or_else(|| fail("android.gameNotReady").into())
    }
    #[cfg(not(target_os = "android"))]
    {
        if !report::attachment_matches(r, "", false) {
            return Err(fail("logs.notALog").with("name", r.log.as_deref().unwrap_or("")).into());
        }
        Ok(root())
    }
}

/// One click after a failed start or preparation: a .zip of the logs and the machine in the Downloads folder (crash_report.rs),
/// which is then opened. Returns the file's name.
#[tauri::command]
pub(crate) async fn crash_report(game_code: String, error: Option<String>) -> Result<String, String> {
    blocking(move || {
        let v = cartridge::version_of(&game_code).ok_or_else(|| fail("game.editionChanged"))?;
        let d = dirs();
        let to = dirs::download_dir().filter(|p| p.is_dir()).unwrap_or_else(|| d.data.clone());
        let made = crash_report::make(&d, v, error.as_deref(), &to)?;
        if let Err(e) = shots::open_folder(&to) {
            eprintln!("[report] {e}");
        }
        Ok(made.file_name().unwrap_or_default().to_string_lossy().into_owned())
    })
    .await
}

/// Is this 3DS copy damaged or modified, and the player not told yet? Or good, after a damaged one? Reads the whole copy the first time (dump_check.rs).
#[tauri::command]
pub(crate) async fn damaged_copy(game_code: String) -> Result<dump_check::Act, String> {
    blocking(move || Ok(cartridge::version_of(&game_code).map_or(dump_check::Act::Nothing, |v| dump_check::look(&dirs(), v)))).await
}

/// The player closed that message.
#[tauri::command]
pub(crate) async fn damaged_copy_told(game_code: String) -> Result<(), String> {
    blocking(move || {
        if let Some(v) = cartridge::version_of(&game_code) {
            dump_check::told(&dirs(), v);
        }
        Ok(())
    })
    .await
}

/// Sends a bug report to the project's Discord bot.
#[tauri::command]
pub(crate) async fn send_report(report: report::Report) -> Result<(), String> {
    let data = report_data(&report)?;
    tauri::async_runtime::spawn_blocking(move || report::send(&report, &data, report::REPORT_URL)).await.map_err(|e| e.to_string())?
}

/// Saves a bug report as a .zip where the player chose.
#[tauri::command]
pub(crate) async fn save_report(app: tauri::AppHandle, report: report::Report, path: Option<String>, default_name: Option<String>, filter_title: Option<String>) -> Result<bool, String> {
    let data = report_data(&report)?;
    #[cfg(target_os = "android")]
    let path = match path {
        Some(path) => Some(path),
        None => {
            let dialog = app.clone();
            tauri::async_runtime::spawn_blocking(move || mobile_save_target(&dialog, default_name, filter_title, &["zip"]))
                .await.map_err(|e| e.to_string())?
        }
    };
    #[cfg(not(target_os = "android"))]
    let _ = (default_name, filter_title);
    let Some(path) = path else { return Ok(false); };
    #[cfg(target_os = "android")]
    {
        let doc = crate::mobile::export_document(&app, &path, "report.zip").await?;
        let to = doc.path().to_path_buf();
        blocking(move || report::save_zip(&report, &data, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, 40 * 1024 * 1024).await.map(|_| true);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        tauri::async_runtime::spawn_blocking(move || report::save_zip(&report, &data, std::path::Path::new(&path))).await.map_err(|e| e.to_string())?.map(|_| true)
    }
}
