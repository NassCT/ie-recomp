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
            for log in &mut list { log.game = edition.stem.to_string(); }
            list
        }).await;
    }
    #[cfg(not(target_os = "android"))]
    blocking_or_default(|| report::list(&report::logs_dir(&root()))).await
}

/// A log's text: its end when it is long.
#[tauri::command]
pub(crate) async fn read_log(name: String, expected_game: Option<String>) -> Result<report::LogText, String> {
    #[cfg(target_os = "android")]
    let data = {
        let (edition, data) = edition_paths(None)?;
        if expected_game.as_deref().is_some_and(|stem| stem != edition.stem) {
            return Err(fail("settings.editionChanged").into());
        }
        data.data
    };
    #[cfg(not(target_os = "android"))]
    let data = {
        if expected_game.as_deref().is_some_and(|stem| !name.starts_with(&format!("{stem}-"))) {
            return Err(fail("logs.notALog").with("name", &name).into());
        }
        root()
    };
    blocking(move || report::read(&report::logs_dir(&data), &name, report::SHOWN_LOG_BYTES)).await
}

/// Copies a log where the player chose.
#[tauri::command]
pub(crate) async fn export_log(app: tauri::AppHandle, name: String, path: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if path.starts_with("content://") {
        let doc = crate::mobile::export_document(&app, "log.txt")?;
        let to = doc.path().to_path_buf();
        blocking(move || report::export(&report::logs_dir(&root()), &name, &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, 32 * 1024 * 1024).await;
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    blocking(move || report::export(&report::logs_dir(&root()), &name, std::path::Path::new(&path))).await
}

/// Puts a log's text on the clipboard.
#[tauri::command]
pub(crate) async fn copy_log(app: tauri::AppHandle, name: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        let log = blocking(move || report::read(&report::logs_dir(&root()), &name, 128 * 1024)).await?;
        return crate::mobile::copy_text(&app, log.text).await;
    }
    #[cfg(not(target_os = "android"))]
    { let _ = app; blocking(move || report::copy(&report::logs_dir(&root()), &name)).await }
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

/// Sends a bug report to the project's Discord bot.
#[tauri::command]
pub(crate) async fn send_report(report: report::Report) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || report::send(&report, &root(), report::REPORT_URL)).await.map_err(|e| e.to_string())?
}

/// Saves a bug report as a .zip where the player chose.
#[tauri::command]
pub(crate) async fn save_report(app: tauri::AppHandle, report: report::Report, path: String) -> Result<(), String> {
    #[cfg(target_os = "android")]
    if path.starts_with("content://") {
        let doc = crate::mobile::export_document(&app, "report.zip")?;
        let to = doc.path().to_path_buf();
        blocking(move || report::save_zip(&report, &root(), &to)).await?;
        return crate::mobile::write_document(&app, &path, &doc, 40 * 1024 * 1024).await;
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    tauri::async_runtime::spawn_blocking(move || report::save_zip(&report, &root(), std::path::Path::new(&path))).await.map_err(|e| e.to_string())?
}
