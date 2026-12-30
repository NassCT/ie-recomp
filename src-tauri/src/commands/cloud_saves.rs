//! The cloud saves of the Solo side.

use super::*;

/// On Android each installed edition has its own data directory. Snapshot the
/// selected edition under the same reservation used by the game so a cloud
/// pull or conflict resolution cannot race a version switch or live save.
#[cfg(target_os = "android")]
fn reserve_mobile_cloud(group: Option<&str>) -> Result<(process::Starting<'static>, PathBuf, &'static cartridge::Version, &'static str), String> {
    let (guard, v) = crate::mobile::reserve_play().map_err(|_| account::api_err("cloud.errors.closeGame", "Close the game before syncing cloud saves"))?;
    let actual = cloud::group_for_version(v).filter(|actual| group.is_none_or(|requested| requested.is_empty() || requested == *actual))
        .ok_or_else(|| account::api_err("cloud.errors.unsupportedGame", "Cloud group does not match the selected game"))?;
    let data = paths::mobile_game_storage(v).ok_or_else(|| account::api_err("cloud.errors.unsupportedGame", "Prepare the selected game before syncing its saves"))?;
    Ok((guard, data, v, actual))
}

#[cfg(not(target_os = "android"))]
fn reserve_desktop_cloud() -> Result<process::Starting<'static>, String> {
    OPS.reserve_game().map_err(|_| account::api_err("cloud.errors.closeGame", "Close the game before syncing cloud saves"))
}

#[tauri::command]
pub(crate) async fn cloud_overview(group: Option<String>) -> Result<cloud::CloudOverview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let base = account::server_url();
        #[cfg(target_os = "android")]
        {
            let v = game::version();
            let grp = cloud::group_for_version(v).filter(|actual| group.as_deref().is_none_or(|requested| requested.is_empty() || requested == *actual));
            let data = paths::mobile_game_storage(v).or_else(|| paths::mobile_storage().map(PathBuf::from)).ok_or_else(|| account::api_err("cloud.errors.unsupportedGame", "Android storage not ready"))?;
            return cloud::cloud_overview(&data, base.as_deref(), grp);
        }
        #[cfg(not(target_os = "android"))]
        {
            let grp = cloud_group_or_current(group);
            cloud::cloud_overview(&root(), base.as_deref(), grp.as_deref())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn cloud_push(local_id: String, group: Option<String>) -> Result<cloud::PushResult, String> {
    if game_running() {
        return Err(account::api_err("cloud.errors.closeGame", "Close the game before syncing cloud saves"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let base = account::require_server_url()?;
        #[cfg(target_os = "android")]
        {
            let (_guard, data, _, grp) = reserve_mobile_cloud(group.as_deref())?;
            return cloud::push_save(&data, &base, grp, &local_id);
        }
        #[cfg(not(target_os = "android"))]
        {
            let _guard = reserve_desktop_cloud()?;
            let grp = cloud_group_or_current(group)
                .ok_or_else(|| account::api_err("cloud.errors.unsupportedGame", "Cloud saves are available for European IE1, IE2, and IE3 saves"))?;
            cloud::push_save(&root(), &base, &grp, &local_id)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn cloud_pull(remote_id: String, group: Option<String>) -> Result<cloud::PullResult, String> {
    if game_running() {
        return Err(account::api_err("cloud.errors.closeGame", "Close the game before syncing cloud saves"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let base = account::require_server_url()?;
        #[cfg(target_os = "android")]
        {
            let (_guard, data, v, grp) = reserve_mobile_cloud(group.as_deref())?;
            return cloud::pull_save_for(&data, &base, grp, &remote_id, v.is_3ds().then_some(v.stem));
        }
        #[cfg(not(target_os = "android"))]
        {
            let _guard = reserve_desktop_cloud()?;
            let grp = cloud_group_or_current(group)
                .ok_or_else(|| account::api_err("cloud.errors.unsupportedGame", "Cloud saves are available for European IE1, IE2, and IE3 saves"))?;
            cloud::pull_save_for(&root(), &base, &grp, &remote_id, current_3ds_stem_for_group(&grp))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn cloud_resolve_conflict(conflict: cloud::SyncConflict, choice: cloud::ConflictChoice) -> Result<cloud::ResolveResult, String> {
    if game_running() {
        return Err(account::api_err("cloud.errors.closeGame", "Close the game before syncing cloud saves"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let base = account::require_server_url()?;
        #[cfg(target_os = "android")]
        {
            let (_guard, data, _, _) = reserve_mobile_cloud(Some(&conflict.group))?;
            return cloud::resolve_conflict(&data, &base, &conflict, choice);
        }
        #[cfg(not(target_os = "android"))]
        {
            let _guard = reserve_desktop_cloud()?;
            cloud::resolve_conflict(&root(), &base, &conflict, choice)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn cloud_delete_remote(remote_id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let base = account::require_server_url()?;
        cloud::delete_remote_save(&root(), &base, &remote_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn cloud_sync_all(group: Option<String>) -> Result<cloud::SyncAllResult, String> {
    if game_running() {
        return Err(account::api_err("cloud.errors.closeGame", "Close the game before syncing cloud saves"));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let base = account::require_server_url()?;
        #[cfg(target_os = "android")]
        {
            let (_guard, data, v, grp) = reserve_mobile_cloud(group.as_deref())?;
            return cloud::sync_all_for(&data, &base, grp, v.is_3ds().then_some(v.stem));
        }
        #[cfg(not(target_os = "android"))]
        {
            let _guard = reserve_desktop_cloud()?;
            let grp = cloud_group_or_current(group)
                .ok_or_else(|| account::api_err("cloud.errors.unsupportedGame", "Cloud saves are available for European IE1, IE2, and IE3 saves"))?;
            cloud::sync_all_for(&root(), &base, &grp, current_3ds_stem_for_group(&grp))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
