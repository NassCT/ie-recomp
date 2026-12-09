//! The game's settings that the launcher keeps (roadmap 2.3.e): a fixed list of keys of
//! `ie2firestorm.ini`, each with the values the game accepts and its default (the game's own,
//! `runtime/src/config.cpp` of the engine). A missing or unknown value reads as the default; a
//! value outside the list is refused. The game reads them when it starts.
//!
//! Only the settings that are the launcher's own business are here: the language (of the
//! launcher and of the pause menu) and Discord (the launcher's presence and the game's). Display,
//! sound, keys and the port's features are set in the game's pause menu, where they apply
//! right away: each setting has one place.

use crate::error::fail;
use crate::game::{ini, ini_get, ini_set};
use std::collections::BTreeMap;
use std::path::Path;

struct Setting {
    section: &'static str,
    key: &'static str,
    /// The words it accepts.
    values: &'static [&'static str],
    default: &'static str,
}

const BOOL: &[&str] = &["true", "false"];

const SETTINGS: &[Setting] = &[
    Setting { section: "ui", key: "language", values: &["en", "fr"], default: "fr" },
    Setting { section: "ui", key: "discord_presence", values: BOOL, default: "true" },
];

fn find(id: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| format!("{}.{}", s.section, s.key) == id)
}

fn accepts(s: &Setting, value: &str) -> bool {
    s.values.contains(&value)
}

/// Every setting, `"section.key" → value`, from the game's text (`ie2firestorm.ini`).
pub fn read_text(text: &str) -> BTreeMap<String, String> {
    SETTINGS
        .iter()
        .map(|s| {
            let v = ini_get(text, s.section, s.key).map(|v| v.to_lowercase()).filter(|v| accepts(s, v));
            (format!("{}.{}", s.section, s.key), v.unwrap_or_else(|| s.default.to_string()))
        })
        .collect()
}

/// The text with these settings changed; refuses an unknown setting or a value it does not accept.
pub fn write_text(text: &str, changes: &BTreeMap<String, String>) -> Result<String, String> {
    let mut out = text.to_string();
    for (id, value) in changes {
        let s = find(id).ok_or_else(|| String::from(fail("settings.unknown").with("id", id)))?;
        let value = value.trim().to_lowercase();
        if !accepts(s, &value) {
            return Err(fail("settings.badValue").with("id", id).with("value", &value).into());
        }
        out = ini_set(&out, s.section, s.key, &value);
    }
    Ok(out)
}

pub fn read(root: &Path) -> BTreeMap<String, String> {
    read_text(&std::fs::read_to_string(ini(root)).unwrap_or_default())
}

pub fn write(root: &Path, changes: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
    let path = ini(root);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let out = write_text(&text, changes)?;
    std::fs::create_dir_all(root).map_err(|e| String::from(fail("fs.writeFailed").with("path", root.display()).detail(e)))?;
    std::fs::write(&path, &out).map_err(|e| String::from(fail("fs.writeFailed").with("path", path.display()).detail(e)))?;
    Ok(read_text(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(id: &str, v: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(id.to_string(), v.to_string())])
    }

    #[test]
    fn defaults_and_bad_values() {
        let got = read_text("[ui]\nlanguage = pt\ndiscord_presence = FALSE\n");
        assert_eq!(got["ui.language"], "fr");
        assert_eq!(got["ui.discord_presence"], "false");
        assert_eq!(read_text("")["ui.discord_presence"], "true");
        assert_eq!(got.len(), 2);
    }

    #[test]
    fn write_keeps_the_rest() {
        let text = "; mine\n[ui]\n; comment\nlanguage = fr\n\n[mods]\nenabled = a\n";
        let out = write_text(text, &one("ui.language", "EN")).unwrap();
        assert_eq!(out, "; mine\n[ui]\n; comment\nlanguage = en\n\n[mods]\nenabled = a\n");
        assert!(write_text(text, &one("ui.language", "pt")).is_err());
        assert!(write_text(text, &one("mods.enabled", "x")).is_err());
        // The pause menu's settings are not the launcher's.
        assert!(write_text(text, &one("audio.volume", "40")).is_err());
        let out = write_text("", &one("ui.discord_presence", "false")).unwrap();
        assert_eq!(read_text(&out)["ui.discord_presence"], "false");
    }
}
