//! The gallery. Desktop has one shared screenshot folder; Android has one
//! private folder per installed edition and must never retarget stale ids.

use super::*;

#[cfg(target_os = "android")]
fn gallery_edition(expected: Option<&str>) -> Result<&str, String> {
    expected.ok_or_else(|| fail("game.editionChanged").into())
}

#[cfg(target_os = "android")]
fn gallery_dir(v: &cartridge::Version) -> Result<PathBuf, String> {
    let files = paths::mobile_storage().and_then(std::path::Path::parent).ok_or(fail("android.gameNotReady"))?;
    crate::mobile_gallery::private_shots(files, v.stem).map_err(|_| fail("shots.changed").into())
}

#[cfg(target_os = "android")]
fn gallery_picture(dir: &std::path::Path, id: &str, modified: Option<u64>) -> Result<(PathBuf, u64), String> {
    let stamp = modified.ok_or(fail("shots.changed"))?;
    let path = crate::mobile_gallery::picture(dir, id, stamp).map_err(|_| fail("shots.changed"))?;
    Ok((path, stamp))
}

#[cfg(target_os = "android")]
fn gallery_move_error(code: &'static str, id: &str, error: std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::Unsupported {
        return fail("shots.atomicUnavailable").into();
    }
    fail(code).with("id", id).detail(error).into()
}

#[cfg(target_os = "android")]
fn mobile_list(app: &tauri::AppHandle, v: &cartridge::Version, deleted: bool) -> Result<Vec<shots::ShotFile>, String> {
    let root = gallery_dir(v)?;
    let dir = if deleted { crate::mobile_gallery::deleted(&root, false).map_err(|_| fail("shots.changed"))? } else { root };
    let mut list = Vec::new();
    for mut item in shots::list(&dir) {
        let Ok(path) = crate::mobile_gallery::picture(&dir, &item.id, item.modified) else { continue; };
        // Do not open the whole private gallery directory to the WebView.
        app.asset_protocol_scope().allow_file(&path).map_err(|_| fail("shots.changed"))?;
        item.path = path.display().to_string();
        list.push(item);
    }
    Ok(list)
}

/// Sets a screenshot aside (screenshots/.deleted/).
#[tauri::command]
pub(crate) async fn delete_shot(id: String, expected_code: Option<String>, expected_modified: Option<u64>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    return blocking(move || {
        let expected = gallery_edition(expected_code.as_deref())?;
        let (_guard, v, _) = reserve_edition_paths(Some(expected))?;
        let dir = gallery_dir(v)?;
        let (_, stamp) = gallery_picture(&dir, &id, expected_modified)?;
        crate::mobile_gallery::set_aside(&dir, &id, stamp)
            .map_err(|e| gallery_move_error("shots.deleteFailed", &id, e))
    }).await;
    #[cfg(not(target_os = "android"))]
    { let _ = (expected_code, expected_modified); blocking(move || shots::delete(&dirs().shots, &id)).await }
}

/// The screenshots set aside in `.deleted/`, most recent first.
#[tauri::command]
pub(crate) async fn list_deleted_shots(app: tauri::AppHandle, expected_code: Option<String>) -> Result<Vec<shots::ShotFile>, String> {
    #[cfg(target_os = "android")]
    {
        let expected = gallery_edition(expected_code.as_deref())?;
        let (v, _) = edition_paths(Some(expected))?;
        return blocking(move || mobile_list(&app, v, true)).await;
    }
    #[cfg(not(target_os = "android"))]
    { let _ = (app, expected_code); Ok(blocking_or_default(|| shots::list_deleted(&dirs().shots)).await) }
}

/// Puts a set-aside screenshot back; returns its name.
#[tauri::command]
pub(crate) async fn restore_shot(id: String, expected_code: Option<String>, expected_modified: Option<u64>) -> Result<String, String> {
    #[cfg(target_os = "android")]
    return blocking(move || {
        let expected = gallery_edition(expected_code.as_deref())?;
        let (_guard, v, _) = reserve_edition_paths(Some(expected))?;
        let dir = gallery_dir(v)?;
        let bin = crate::mobile_gallery::deleted(&dir, false).map_err(|_| fail("shots.changed"))?;
        let (_, stamp) = gallery_picture(&bin, &id, expected_modified)?;
        crate::mobile_gallery::put_back(&dir, &id, stamp)
            .map_err(|e| gallery_move_error("shots.restoreFailed", &id, e))
    }).await;
    #[cfg(not(target_os = "android"))]
    { let _ = (expected_code, expected_modified); blocking(move || shots::restore(&dirs().shots, &id)).await }
}

/// Copies a screenshot to the clipboard on PC, or opens Android's share sheet
/// for the exact captured edition and file.
#[tauri::command]
pub(crate) async fn copy_shot(app: tauri::AppHandle, id: String, expected_code: Option<String>, expected_modified: Option<u64>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        let expected = gallery_edition(expected_code.as_deref())?;
        let (v, _) = edition_paths(Some(expected))?;
        let dir = gallery_dir(v)?;
        let (path, stamp) = gallery_picture(&dir, &id, expected_modified)?;
        return crate::mobile::share_shot(&app, &path, v.stem, stamp).await;
    }
    #[cfg(not(target_os = "android"))]
    { let _ = (app, expected_code, expected_modified); blocking(move || shots::copy(&dirs().shots, &id)).await }
}

/// The screenshots in the game's `screenshots/` folder, most recent first.
#[tauri::command]
pub(crate) async fn list_shots(app: tauri::AppHandle, expected_code: Option<String>) -> Result<Vec<shots::ShotFile>, String> {
    #[cfg(target_os = "android")]
    {
        let expected = gallery_edition(expected_code.as_deref())?;
        let (v, _) = edition_paths(Some(expected))?;
        return blocking(move || mobile_list(&app, v, false)).await;
    }
    #[cfg(not(target_os = "android"))]
    { let _ = (app, expected_code); Ok(blocking_or_default(|| shots::list(&dirs().shots)).await) }
}
