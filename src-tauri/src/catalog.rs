//! The launcher installed by a game catalog (roadmap 2.7.b and 6.1): Quiver Launcher and
//! RecompLauncher install the portable archive (`IE-Recomp-X.Y.Z-Windows-x64.zip`,
//! `IE-Recomp-X.Y.Z-Linux-x64.tar.xz` or `.AppImage`), read `recomplauncher.json` beside the
//! program, run `--prepare` once (cli.rs), then `--play`.
//!
//! Both start the program with `RECOMPLAUNCHER=1` and `RECOMPLAUNCHER_DATA` (the game's
//! `recompdata` folder), and `recomplauncher.json` passes `--data {data}` too. When either is
//! there, the launcher is **managed**:
//!
//! - everything it writes goes in that folder (settings, saves, mods, screenshots, logs, the
//!   cartridge copy, the built game, the web view's data): paths.rs, `Paths::catalog`;
//! - it never updates itself or downloads a kit: the catalog installs every release, and the kit
//!   is the one in the archive (`sdk/` beside the program, or at the root of the AppImage);
//! - Settings › Updates says who keeps it up to date.
//!
//! Quiver's "open the game's own launcher" removes `RECOMPLAUNCHER` and `--play` but keeps the
//! data folder: the window then opens on the same files.

use std::path::PathBuf;
use std::sync::OnceLock;

/// The data folder given on the command line (`--data`), which wins over `RECOMPLAUNCHER_DATA`.
static DATA_ARG: OnceLock<PathBuf> = OnceLock::new();

/// Remembers the data folder given on the command line (cli.rs, before anything reads a path).
pub fn set_data_arg(dir: PathBuf) {
    let _ = DATA_ARG.set(dir);
}

fn env_set(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

/// The catalog's data folder: `--data`, else `RECOMPLAUNCHER_DATA`.
pub fn data_dir() -> Option<PathBuf> {
    DATA_ARG.get().cloned().or_else(|| env_set("RECOMPLAUNCHER_DATA").map(PathBuf::from))
}

/// The launcher was started by a game catalog: no update of its own, nothing downloaded,
/// everything written in the catalog's data folder.
pub fn managed() -> bool {
    env_set("RECOMPLAUNCHER").is_some_and(|v| v != "0") || data_dir().is_some()
}

/// The catalog's name for Settings › Updates, when it says it: RecompLauncher gives its version
/// (`RECOMPLAUNCHER_VERSION`); Quiver Launcher gives none, so the interface names both.
pub fn managed_by() -> Option<&'static str> {
    if !managed() {
        return None;
    }
    Some(if from_recomplauncher() { "RecompLauncher" } else { "" })
}

/// Started by RecompLauncher, which runs the setup step (`--prepare`) itself: it says its
/// version. Quiver Launcher does not, and never runs that step.
pub fn from_recomplauncher() -> bool {
    env_set("RECOMPLAUNCHER_VERSION").is_some()
}

/// The kit in the archive: `sdk/` beside the program (the zip, the tarball), or at the root of
/// the AppImage when the program is `usr/bin/<name>` inside it.
pub fn bundled_kit() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let mut places = vec![dir.join("sdk")];
    if let Some(appdir) = env_set("APPDIR") {
        places.push(PathBuf::from(appdir).join("sdk"));
    }
    if dir.ends_with("usr/bin") {
        if let Some(root) = dir.parent().and_then(|p| p.parent()) {
            places.push(root.join("sdk"));
        }
    }
    places.into_iter().find(|p| p.join("version.txt").is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test process is not started by a catalog (unless the developer runs the tests from
    /// one): nothing is managed, and the folders are the usual ones.
    #[test]
    fn not_managed_by_default() {
        if std::env::var_os("RECOMPLAUNCHER").is_some() || std::env::var_os("RECOMPLAUNCHER_DATA").is_some() {
            return;
        }
        assert!(DATA_ARG.get().is_none() || data_dir().is_some());
        if DATA_ARG.get().is_none() {
            assert!(!managed());
            assert_eq!(managed_by(), None);
        }
    }
}
