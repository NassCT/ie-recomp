//! The launcher's own settings, in `launcher.json` next to the player's data (the game's
//! settings stay in `ie2firestorm.ini`, which the game reads). A damaged or missing file gives the
//! default settings; an unknown setting is ignored.

use crate::backups;
use crate::error::fail;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub backups: backups::Settings,
    /// The mods that came with the game and were enabled once (mods.rs, `sync_builtin`).
    pub builtin_mods_seen: Vec<String>,
    /// The version of IE2 played last (its game code, cartridge.rs `VERSIONS`); none: the first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

fn file(data: &Path) -> std::path::PathBuf {
    data.join("launcher.json")
}

pub fn load(data: &Path) -> Settings {
    std::fs::read_to_string(file(data)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(data: &Path, s: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(data).map_err(|e| e.to_string())?;
    let tmp = file(data).with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(s).unwrap()).map_err(|e| fail("settings.writeFailed").detail(e))?;
    std::fs::rename(&tmp, file(data)).map_err(|e| fail("settings.writeFailed").detail(e).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_save() {
        let d = std::env::temp_dir().join(format!("ie-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(load(&d), Settings::default());
        let mut s = Settings::default();
        s.backups.max_mb = 0;
        s.backups.states = true;
        save(&d, &s).unwrap();
        assert_eq!(load(&d), s);
        std::fs::write(file(&d), "{\"backups\":{\"enabled\":false},\"unknown\":1}").unwrap();
        assert_eq!(load(&d).backups, backups::Settings { enabled: false, ..backups::Settings::default() });
        std::fs::write(file(&d), "not json").unwrap();
        assert_eq!(load(&d), Settings::default());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
