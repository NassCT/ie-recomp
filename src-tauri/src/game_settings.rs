//! The game's settings that the launcher shows in Settings (roadmap 2.3.e): a fixed list of
//! keys of `ie2firestorm.ini`, each with the values the game accepts and its default (the game's own,
//! `runtime/src/config.cpp` of the engine). A missing or unknown value reads as the default; a
//! value outside the list is refused. The game reads them when it starts.

use crate::error::fail;
use crate::game::{ini, ini_get, ini_set};
use std::collections::BTreeMap;
use std::path::Path;

/// What a setting accepts.
enum Kind {
    /// One of these words.
    Choice(&'static [&'static str]),
    /// A whole number in this range.
    Range(i64, i64),
}

struct Setting {
    section: &'static str,
    key: &'static str,
    kind: Kind,
    default: &'static str,
}

const BOOL: Kind = Kind::Choice(&["true", "false"]);

const SETTINGS: &[Setting] = &[
    Setting { section: "video", key: "fullscreen", kind: BOOL, default: "false" },
    Setting { section: "video", key: "wide_layout", kind: BOOL, default: "true" },
    Setting { section: "video", key: "wide_side", kind: Kind::Choice(&["left", "right"]), default: "left" },
    Setting { section: "video", key: "window_scale", kind: Kind::Range(1, 4), default: "2" },
    Setting { section: "video", key: "resolution_3d", kind: Kind::Range(1, 10), default: "2" },
    Setting { section: "video", key: "interpolate_3d", kind: BOOL, default: "false" },
    Setting { section: "video", key: "smooth_textures", kind: BOOL, default: "false" },
    Setting { section: "video", key: "filter", kind: Kind::Choice(&["nearest", "linear", "sharp", "lcd"]), default: "nearest" },
    Setting { section: "video", key: "post_aa", kind: Kind::Choice(&["off", "fxaa", "smaa"]), default: "off" },
    Setting { section: "video", key: "upscaler", kind: Kind::Choice(&["off", "fsr1"]), default: "off" },
    Setting { section: "video", key: "api", kind: Kind::Choice(&["auto", "d3d11", "opengl", "vulkan", "d3d12"]), default: "auto" },
    Setting { section: "video", key: "integer_scale", kind: BOOL, default: "false" },
    Setting { section: "audio", key: "volume", kind: Kind::Range(0, 100), default: "100" },
    Setting { section: "game", key: "fast_forward_speed", kind: Kind::Range(2, 10), default: "4" },
    Setting { section: "game", key: "rewind", kind: BOOL, default: "true" },
    Setting { section: "game", key: "rewind_seconds", kind: Kind::Range(5, 120), default: "30" },
    Setting { section: "ui", key: "language", kind: Kind::Choice(&["en", "fr", "pt"]), default: "fr" },
    Setting { section: "ui", key: "achievement_popups", kind: BOOL, default: "true" },
    Setting { section: "ui", key: "discord_presence", kind: BOOL, default: "true" },
    Setting { section: "ui", key: "video_advanced", kind: BOOL, default: "false" },
];

fn find(id: &str) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| format!("{}.{}", s.section, s.key) == id)
}

fn accepts(s: &Setting, value: &str) -> bool {
    match s.kind {
        Kind::Choice(list) => list.contains(&value),
        Kind::Range(lo, hi) => value.parse::<i64>().is_ok_and(|n| (lo..=hi).contains(&n)),
    }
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

/// The defaults of these settings (to put a page back as it was).
pub fn defaults(ids: &[String]) -> BTreeMap<String, String> {
    ids.iter().filter_map(|id| find(id).map(|s| (id.clone(), s.default.to_string()))).collect()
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
        let got = read_text("[video]\nresolution_3d = 3\nfilter = blurry\n[audio]\nvolume = 250\n");
        assert_eq!(got["video.resolution_3d"], "3");
        assert_eq!(got["video.filter"], "nearest");
        assert_eq!(got["audio.volume"], "100");
        assert_eq!(got["ui.language"], "fr");
    }

    #[test]
    fn write_keeps_the_rest() {
        let text = "; mine\n[video]\n; comment\nfilter = nearest\n\n[mods]\nenabled = a\n";
        let out = write_text(text, &one("video.filter", "LCD")).unwrap();
        assert_eq!(out, "; mine\n[video]\n; comment\nfilter = lcd\n\n[mods]\nenabled = a\n");
        assert!(write_text(text, &one("audio.volume", "101")).is_err());
        assert!(write_text(text, &one("mods.enabled", "x")).is_err());
        let out = write_text("", &one("audio.volume", "40")).unwrap();
        assert_eq!(read_text(&out)["audio.volume"], "40");
    }
}
