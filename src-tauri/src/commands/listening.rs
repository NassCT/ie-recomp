//! The game's music in the launcher.

use super::*;

/// The folder of the illustrations read from the version's cartridge, once they are there.
#[tauri::command]
pub(crate) fn art_dir() -> Option<String> {
    art::ready(&dirs().art_of(game::version())).map(|p| p.display().to_string())
}

/// An illustration of `dir` (a version's folder, as `art_dir` gave it) redrawn large, and how to frame it (art_large.rs).
/// The version played may have changed since: `dir` says whose picture it is.
#[tauri::command]
pub(crate) async fn art_large(dir: String, id: String) -> Option<art_large::Large> {
    blocking_or_default(move || {
        let d = dirs();
        let v = cartridge::versions().iter().find(|v| d.art_of(v).display().to_string() == dir)?;
        art_large::get(&d.art_of(v), &id, v.game)
    })
    .await
}

/// The picture chosen for the version's home page, if there is one: `backgrounds/<stem>.png`,
/// `.jpg` or `.webp` in the data folder (local only, nothing ships with the launcher).
#[tauri::command]
pub(crate) fn background() -> Option<String> {
    let dir = dirs().backgrounds();
    let stem = game::version().stem;
    ["png", "jpg", "webp"].iter().map(|ext| dir.join(format!("{stem}.{ext}"))).find(|p| p.is_file()).map(|p| p.display().to_string())
}

/// The cartridge copy (DS) or linked dump (3DS) of a game (`ie2`, `ie1`, `ie3`) for the launcher's
/// music: `active` when it belongs to that game and its cartridge is present, else the first
/// version of that game present.
#[cfg(any(not(target_os = "android"), test))]
pub(crate) fn game_cartridge_for(d: &paths::Paths, active: &cartridge::Version, game: &str) -> Option<PathBuf> {
    if active.game == game {
        let own = if active.is_3ds() {
            cartridge_3ds::resolve_dump(d, active)
        } else {
            Some(prepare::cartridge_source(d, active)).filter(|p| p.is_file())
        };
        if own.is_some() {
            return own;
        }
    }
    cartridge::versions().iter().filter(|v| v.game == game).find_map(|v| {
        if v.is_3ds() {
            cartridge_3ds::resolve_dump(d, v)
        } else {
            Some(prepare::cartridge_source(d, v)).filter(|p| p.is_file())
        }
    })
}

#[cfg(not(target_os = "android"))]
pub(crate) fn game_cartridge(d: &paths::Paths, game: &str) -> Option<PathBuf> {
    game_cartridge_for(d, game::version(), game)
}

#[cfg(target_os = "android")]
fn linked_music_source(active: &'static cartridge::Version, family: &str) -> Option<(&'static cartridge::Version, PathBuf)> {
    let source = |v: &'static cartridge::Version| {
        let path = crate::mobile::cartridge_source(v)?;
        // This verifies metadata, not content, and refuses links to other files.
        crate::music_asset::source_stamp(&path).ok()?;
        Some((v, path))
    };
    if active.game == family {
        if let Some(own) = source(active) { return Some(own); }
    }
    cartridge::versions().iter().filter(|v| v.game == family).find_map(source)
}

#[cfg(target_os = "android")]
static MUSIC_CACHE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Tauri's forbidden patterns take precedence over allowed ones. Keep track
/// only of exact files granted for each source incarnation, so replacing a
/// linked cartridge revokes old grants without having to touch its cache.
#[cfg(target_os = "android")]
struct MusicGrants {
    active: std::collections::BTreeMap<&'static str, (String, Vec<PathBuf>)>,
    // Tauri cannot remove a forbidden pattern. If a previously unlinked
    // incarnation appears again, use a fresh private cache path instead.
    revoked: std::collections::BTreeMap<(&'static str, String), u64>,
}
#[cfg(target_os = "android")]
static MUSIC_GRANTS: std::sync::Mutex<MusicGrants> = std::sync::Mutex::new(MusicGrants {
    active: std::collections::BTreeMap::new(), revoked: std::collections::BTreeMap::new(),
});

#[cfg(target_os = "android")]
fn reconcile_music_grants(app: &tauri::AppHandle, grants: &mut MusicGrants, stem: &'static str, current: Option<&str>) -> Result<(), String> {
    if let Some((stamp, old)) = grants.active.get(stem) {
        if current == Some(stamp.as_str()) { return Ok(()); }
        for file in old {
            app.asset_protocol_scope().forbid_file(file)
                .map_err(|e| String::from(fail("player.audioOpenFailed").detail(e)))?;
        }
        let epoch = grants.revoked.entry((stem, stamp.clone())).or_default();
        *epoch = epoch.saturating_add(1);
        grants.active.remove(stem);
    }
    Ok(())
}

#[cfg(target_os = "android")]
pub(crate) fn revoke_changed_mobile_music(app: &tauri::AppHandle) -> Result<(), String> {
    let mut grants = MUSIC_GRANTS.lock().unwrap_or_else(|e| e.into_inner());
    // Only check metadata for previously exposed files, not cartridge content.
    let stems: Vec<_> = grants.active.keys().copied().collect();
    for stem in stems {
        let stamp = cartridge::versions().iter().find(|v| v.stem == stem)
            .and_then(crate::mobile::cartridge_source)
            .and_then(|path| crate::music_asset::source_stamp(&path).ok());
        reconcile_music_grants(app, &mut grants, stem, stamp.as_deref())?;
    }
    Ok(())
}

/// The tracks of the launcher's music found on the cartridges, IE2's then IE1's then IE3's (music.rs).
#[tauri::command]
pub(crate) async fn music_list() -> Result<Vec<music::Entry>, String> {
    #[cfg(target_os = "android")]
    {
        let (active, global) = crate::mobile::music_snapshot()?;
        return blocking(move || {
            let lang = account::launcher_language(&global);
            Ok(music::list_with_lang(&|g| linked_music_source(active, g).map(|(_, p)| p), Some(lang)))
        }).await;
    }
    #[cfg(not(target_os = "android"))]
    {
        let d = dirs();
        tauri::async_runtime::spawn_blocking(move || {
            let lang = account::launcher_language(&d.data);
            music::list_with_lang(&|g| game_cartridge(&d, g), Some(lang))
        })
        .await
        .map_err(|e| e.to_string())
    }
}

/// A track of the launcher's music, decoded from its game's cartridge (music.rs); `None` without one.
#[tauri::command]
pub(crate) async fn music_track(app: tauri::AppHandle, id: String) -> Result<Option<String>, String> {
    #[cfg(target_os = "android")]
    {
        let (active, global) = crate::mobile::music_snapshot()?;
        return blocking(move || {
            let Some((family, name)) = music::parse_id(&id) else { return Ok(None); };
            if music::track_id(family.id, name) != id { return Ok(None); }
            let Some((source, cartridge)) = linked_music_source(active, family.id) else { return Ok(None); };
            let _cache = MUSIC_CACHE.lock().unwrap_or_else(|e| e.into_inner());
            let denied = |e: std::io::Error| String::from(fail("player.audioOpenFailed").detail(e));
            let files = global.parent().ok_or_else(|| fail("android.gameNotReady"))?;
            let stamp = crate::music_asset::source_stamp(&cartridge).map_err(denied)?;
            let epoch = {
                let mut grants = MUSIC_GRANTS.lock().unwrap_or_else(|e| e.into_inner());
                reconcile_music_grants(&app, &mut grants, source.stem, Some(&stamp))?;
                grants.revoked.get(&(source.stem, stamp.clone())).copied().unwrap_or(0)
            };
            let cache_key = if epoch == 0 { stamp.clone() } else { format!("{stamp}-r{epoch:x}") };
            let cache = crate::music_asset::prepare(files, source.stem, &cache_key).map_err(denied)?;
            let lang = account::launcher_language(&global);
            let Some(path) = music::track_with_lang(
                &|g| (g == family.id).then(|| cartridge.clone()), &cache, &id, Some(lang),
            )? else { return Ok(None); };
            // The grant and relink revocation are serialized separately
            // from decoding. Never grant a stale source after relink.
            let mut grants = MUSIC_GRANTS.lock().unwrap_or_else(|e| e.into_inner());
            if crate::mobile::cartridge_source(source).as_ref() != Some(&cartridge)
                || crate::music_asset::source_stamp(&cartridge).map_err(denied)? != stamp
                || grants.revoked.get(&(source.stem, stamp.clone())).copied().unwrap_or(0) != epoch
            {
                return Err(fail("player.audioOpenFailed").detail("The linked cartridge changed").into());
            }
            reconcile_music_grants(&app, &mut grants, source.stem, Some(&stamp))?;
            let path = crate::music_asset::exact_file(&cache, std::path::Path::new(&path), &id, source.code).map_err(denied)?;
            let scope = app.asset_protocol_scope();
            scope.allow_file(&path)
                .map_err(|e| String::from(fail("player.audioOpenFailed").detail(e)))?;
            if !scope.is_allowed(&path) {
                return Err(fail("player.audioOpenFailed").detail("The private music file is not allowed").into());
            }
            let (_, files) = grants.active.entry(source.stem).or_insert_with(|| (stamp, Vec::new()));
            if !files.contains(&path) { files.push(path.clone()); }
            Ok(Some(path.display().to_string()))
        }).await;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        let d = dirs();
        tauri::async_runtime::spawn_blocking(move || {
            let lang = account::launcher_language(&d.data);
            music::track_with_lang(&|g| game_cartridge(&d, g), &d.music(), &id, Some(lang))
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

/// Whether the launcher plays its music itself (player.rs: Linux) rather than the interface.
#[tauri::command]
pub(crate) fn music_native() -> bool {
    cfg!(target_os = "linux")
}

/// Linux (player.rs): loads the track `id` (decoded from its cartridge, music.rs), paused, at
/// `volume`. `false` without that track.
#[cfg(target_os = "linux")]
#[tauri::command]
pub(crate) async fn player_load(id: String, volume: f32) -> Result<bool, String> {
    let d = dirs();
    tauri::async_runtime::spawn_blocking(move || {
        if player::loaded().as_deref() == Some(id.as_str()) && !player::status().ended {
            return Ok(true);
        }
        let lang = account::launcher_language(&d.data);
        let Some(path) = music::track_with_lang(&|g| game_cartridge(&d, g), &d.music(), &id, Some(lang))? else { return Ok(false) };
        player::load(&id, std::path::Path::new(&path), volume).map(|_| true)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Linux (player.rs): plays or pauses, the volume, the position; where the track is.
#[cfg(target_os = "linux")]
#[tauri::command]
pub(crate) async fn player_set(playing: Option<bool>, volume: Option<f32>) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        if let Some(v) = volume {
            player::set_volume(v);
        }
        if let Some(on) = playing {
            player::set_playing(on);
        }
    })
    .await;
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub(crate) async fn player_seek(seconds: f64) {
    let _ = tauri::async_runtime::spawn_blocking(move || player::seek(seconds)).await;
}

#[cfg(target_os = "linux")]
#[tauri::command]
pub(crate) async fn player_status() -> player::Status {
    tauri::async_runtime::spawn_blocking(player::status)
        .await
        .unwrap_or(player::Status { time: 0.0, ended: false })
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub(crate) fn player_load() -> Result<bool, String> {
    Err(fail("player.audioOpenFailed").detail("not available on this system").into())
}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub(crate) fn player_set() {}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub(crate) fn player_seek() {}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
pub(crate) fn player_status() {}
