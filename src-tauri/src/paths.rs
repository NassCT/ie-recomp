//! Where the launcher keeps things (decision record 0005): the player's data apart from the
//! launcher, so that a reinstall, even months later, loses none of it.
//!
//! | What                                     | Windows                   | Linux                        | macOS                                     |
//! |------------------------------------------|---------------------------|------------------------------|-------------------------------------------|
//! | settings, saves, mods, safety copies     | `%APPDATA%\IE Recomp`     | `~/.local/share/ie-recomp`    | `~/Library/Application Support/IE Recomp` |
//! | screenshots                              | `Pictures\IE Recomp`      | `~/Pictures/IE Recomp`        | `~/Pictures/IE Recomp`                    |
//! | copied cartridge, prepared game          | `%LOCALAPPDATA%\IE Recomp`| `~/.local/share/ie-recomp`    | `~/Library/Application Support/IE Recomp` |
//!
//! `IE_RECOMP_DIR` puts everything in a single folder (development and tests); with
//! `IE_RECOMP_DEV_KIT` (updates.rs), a kit built by hand, the developer tests a kit there before
//! publishing it, away from the real saves.

use std::path::PathBuf;

/// The folder name: each system's convention.
const NAME: &str = if cfg!(target_os = "linux") { "ie-recomp" } else { "IE Recomp" };

#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    /// Settings (`ie2firestorm.ini`), `saves/`, `mods/`, `savestates/`, `logs/`, `backups/`.
    pub data: PathBuf,
    /// The screenshots.
    pub shots: PathBuf,
    /// The cartridge copy (`cartridge/`) and the prepared game (`game/`).
    pub local: PathBuf,
    /// Everything in a single folder (`IE_RECOMP_DIR`): the game is at its root.
    pub single: bool,
}

impl Paths {
    /// Everything in a single folder, like the old launcher (development, tests).
    pub fn single(dir: PathBuf) -> Paths {
        Paths { shots: dir.join("screenshots"), local: dir.clone(), data: dir, single: true }
    }

    pub fn system() -> Paths {
        if let Some(dir) = std::env::var_os("IE_RECOMP_DIR") {
            return Paths::single(PathBuf::from(dir));
        }
        let home = dirs::home_dir().unwrap_or_default();
        let data = dirs::data_dir().unwrap_or_else(|| home.clone()).join(NAME);
        let local = dirs::data_local_dir().unwrap_or_else(|| home.clone()).join(NAME);
        let shots = dirs::picture_dir().map(|p| p.join("IE Recomp")).unwrap_or_else(|| data.join("screenshots"));
        Paths { data, shots, local, single: false }
    }

    pub fn saves(&self) -> PathBuf {
        self.data.join("saves")
    }

    pub fn mods(&self) -> PathBuf {
        self.data.join("mods")
    }

    /// The prepared game's folder: the executable, the .pak, the achievements.
    pub fn game(&self) -> PathBuf {
        if self.single { self.local.clone() } else { self.local.join("game") }
    }

    pub fn cartridge(&self) -> PathBuf {
        self.local.join("cartridge")
    }

    /// The safety copies (backups.rs).
    pub fn backups(&self) -> PathBuf {
        self.data.join("backups")
    }

    /// A version's illustrations, read from its own cartridge (art.rs): `art-ie2firestorm/`,
    /// `art-ie2blizzard/`.
    pub fn art_of(&self, v: &crate::cartridge::Version) -> PathBuf {
        self.local.join(format!("art-{}", v.stem))
    }

    /// Where older launchers put a version's illustrations: `art/` for Tempête de Feu,
    /// `art-ie2glace/` for Tempête de Glace (rename.rs).
    pub fn old_art_of(&self, v: &crate::cartridge::Version) -> PathBuf {
        if v.code == crate::cartridge::VERSIONS[0].code { self.local.join("art") } else { self.local.join(format!("art-{}", v.old_stem)) }
    }

    /// The track of the launcher's music being played, decoded from the cartridge (music.rs).
    pub fn music(&self) -> PathBuf {
        self.local.join("music")
    }

    /// The files downloaded by updates (updates.rs).
    pub fn downloads(&self) -> PathBuf {
        self.local.join("downloads")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_folder() {
        let p = Paths::single(PathBuf::from("/tmp/x"));
        assert_eq!(p.saves(), PathBuf::from("/tmp/x/saves"));
        assert_eq!(p.shots, PathBuf::from("/tmp/x/screenshots"));
        assert_eq!(p.game(), PathBuf::from("/tmp/x"));
        assert_eq!(p.cartridge(), PathBuf::from("/tmp/x/cartridge"));
    }

    #[test]
    fn system_folders() {
        if std::env::var_os("IE_RECOMP_DIR").is_some() {
            return;
        }
        let p = Paths::system();
        assert!(p.data.ends_with(NAME) && p.local.ends_with(NAME));
        assert!(p.game().ends_with("game") && !p.single);
    }
}
