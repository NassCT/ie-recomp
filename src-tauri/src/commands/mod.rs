//! What the interface can ask of the launcher (Tauri commands), by subject. Each command only checks,
//! hands the work to its module (saves.rs, prepare.rs, account…) off the main thread, and answers.

use crate::*;

// Desktop edition selection and solo launch capture are one transaction.
#[cfg(not(target_os = "android"))]
static PLAY_SELECTION: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Captures a page's edition and data paths as one snapshot; Android resolves
/// them under the same lock as its picker. Delayed requests cannot retarget.
fn edition_paths(expected: Option<&str>) -> Result<(&'static cartridge::Version, paths::Paths), String> {
    #[cfg(target_os = "android")]
    return mobile::edition_data_snapshot(expected);
    #[cfg(not(target_os = "android"))]
    {
        let v = game::version();
        game::require_edition(v, expected)?;
        Ok((v, dirs()))
    }
}

/// The write reservation spans the operation; on Android it also checks the
/// independent native game lease before any player data can be modified.
fn reserve_edition_paths(expected: Option<&str>) -> Result<(process::Running<'static>, &'static cartridge::Version, paths::Paths), String> {
    #[cfg(target_os = "android")]
    return mobile::reserve_edition_data(expected);
    #[cfg(not(target_os = "android"))]
    {
        // The player saves, not prepares: say what to wait for.
        let guard = OPS.start_prepare().map_err(|code| fail(if code == "prepare.alreadyRunning" { "prepare.wait" } else { code }))?;
        let (v, d) = edition_paths(expected)?;
        if v.is_3ds() && prepare_3ds::game_open(&d) { return Err(fail("game.alreadyRunning").into()); }
        Ok((guard, v, d))
    }
}

mod android_module;
mod cloud_saves;
mod editing;
mod launcher;
mod library;
mod listening;
mod mod_files;
mod online_side;
mod pad_files;
mod playing;
mod playing_online;
mod preparing;
mod preparation_tracker;
mod reporting;
mod save_files;
mod screenshots;
mod signing_in;
mod updating;

pub(crate) use android_module::*;
pub(crate) use cloud_saves::*;
pub(crate) use editing::*;
pub(crate) use launcher::*;
pub(crate) use library::*;
pub(crate) use listening::*;
pub(crate) use mod_files::*;
pub(crate) use online_side::*;
pub(crate) use pad_files::*;
pub(crate) use playing::*;
pub(crate) use playing_online::*;
pub(crate) use preparing::*;
pub(crate) use reporting::*;
pub(crate) use save_files::*;
pub(crate) use screenshots::*;
pub(crate) use signing_in::*;
pub(crate) use updating::*;

#[cfg(test)]
mod tests;
