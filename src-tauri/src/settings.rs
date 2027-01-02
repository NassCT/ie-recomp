//! The launcher's own settings, in `launcher.json` next to the player's data (the game's
//! settings stay in `ie2firestorm.ini`, which the game reads). A missing file gives the default settings; of a damaged one,
//! whatever can still be read is kept, and the file itself beside (`launcher.damaged.json`); an unknown setting is ignored.

use crate::backups;
use crate::cartridge::{version_of, Version};
use crate::error::fail;
use crate::game::{ini_get, ini_of, ini_set};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub backups: backups::Settings,
    /// The mods that came with the game and were enabled once, "<id>@<version stem>" (mods.rs,
    /// `sync_builtin`; a bare "<id>" from launchers up to 0.1.31 counts for every version).
    pub builtin_mods_seen: Vec<String>,
    /// The version of IE2 played last (its game code, cartridge.rs `versions()`); none: the first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// How the launcher behaves (Settings › Launcher).
    pub launcher: Launcher,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sent_theme: Option<SentTheme>,
    /// A random id made for the bug reports (report.rs, `install_id`): the bot limits the
    /// reports per machine with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_id: Option<String>,
    /// When the last reports were sent (seconds since 1970, the last day): report.rs limits them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reports_sent: Vec<u64>,
    /// The safety copies were moved to the 250 MB default once (`migrate`); an older file
    /// lacks it (false), a new one starts with it.
    #[serde(default)]
    pub backups_250: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            backups: backups::Settings::default(),
            builtin_mods_seen: Vec::new(),
            version: None,
            launcher: Launcher::default(),
            sent_theme: None,
            install_id: None,
            reports_sent: Vec::new(),
            backups_250: true,
        }
    }
}

/// What the launcher does when the game starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OnPlay {
    /// Stays as it is.
    #[default]
    Stay,
    /// Minimises its window, and shows it again when the game closes.
    Minimize,
    /// Closes (the game goes on alone).
    Close,
}

/// The launcher's two sides (owner's decision of 2026-12-21): Solo (the games, their saves, mods,
/// editor…) or Multiplayer (IE1 online only). The last one used comes back at the next start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Solo,
    Multi,
}

/// The look of the launcher and of our menus in the games, one choice for all (`theme_to_game`).
/// One this version does not know (a file of a newer launcher) is Inazuma, and the other settings stay.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "String")]
pub enum Theme {
    #[default]
    Inazuma,
    /// Orange boards, with the DS games' lettering (game_font.rs).
    Arcade,
    /// Blue and gold slanted bands and cards, on night blue.
    VictoryDark,
    /// The same on white.
    VictoryLight,
}

impl Theme {
    /// Its name in launcher.json and in the games' `[video] theme`, or one it had before.
    fn named(name: &str) -> Option<Theme> {
        match name {
            "inazuma" | "night" | "base" => Some(Theme::Inazuma),
            "arcade" | "flame" => Some(Theme::Arcade),
            "victory_dark" => Some(Theme::VictoryDark),
            "victory_light" | "snow" | "white" => Some(Theme::VictoryLight),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Theme::Inazuma => "inazuma",
            Theme::Arcade => "arcade",
            Theme::VictoryDark => "victory_dark",
            Theme::VictoryLight => "victory_light",
        }
    }
}

impl From<String> for Theme {
    fn from(name: String) -> Self {
        Theme::named(&name).unwrap_or_default()
    }
}

/// The theme a game was last started with: its file says another one once the player changed it in Pause.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SentTheme {
    /// The version played (its game code).
    pub version: String,
    pub theme: Theme,
}

/// Before a game starts: its file gets the launcher's theme. Inazuma Eleven GO has none.
pub fn theme_to_game(data: &Path, v: &Version) -> Result<(), String> {
    if v.game == "iego" {
        return Ok(());
    }
    // One changed in Pause while the launcher was closed counts first.
    theme_from_game(data)?;
    let mut s = load(data);
    let theme = s.launcher.theme;
    let ini = ini_of(data, v);
    let text = std::fs::read_to_string(&ini).unwrap_or_default();
    let before = ini_get(&text, "video", "theme");
    if before.as_deref() != Some(theme.name()) {
        let mut new = ini_set(&text, "video", "theme", theme.name());
        // These two names once meant « our menus, in this look »: the menus stay ours under the new name.
        if matches!(before.as_deref().map(str::trim), Some("orange" | "white")) && ini_get(&text, "video", "game_menus").is_none() {
            new = ini_set(&new, "video", "game_menus", "modern");
        }
        crate::paths::write_whole(&ini, new).map_err(|e| String::from(fail("fs.writeFailed").with("path", ini.display()).detail(e)))?;
    }
    let sent = Some(SentTheme { version: v.code.to_string(), theme });
    if s.sent_theme != sent {
        s.sent_theme = sent;
        save(data, &s)?;
    }
    Ok(())
}

/// The theme chosen in the game's Pause menu becomes the launcher's: read when the game closes, and when the launcher
/// starts (it may have been closed while the game ran). A game that changed nothing leaves a later choice alone.
pub fn theme_from_game(data: &Path) -> Result<(), String> {
    let mut s = load(data);
    let Some(sent) = s.sent_theme.as_mut() else { return Ok(()) };
    let Some(v) = version_of(&sent.version) else { return Ok(()) };
    let text = std::fs::read_to_string(ini_of(data, v)).unwrap_or_default();
    match ini_get(&text, "video", "theme").and_then(|n| Theme::named(n.trim())) {
        Some(theme) if theme != sent.theme => {
            sent.theme = theme;
            s.launcher.theme = theme;
            save(data, &s)
        }
        _ => Ok(()),
    }
}

/// The launcher's own behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Launcher {
    pub on_play: OnPlay,
    /// Look for new versions at startup and every 30 minutes (else only when asked).
    pub check_updates: bool,
    /// Diagnostic mode (Settings › Advanced): the game writes its detailed logs (report.rs).
    pub diagnostic: bool,
    /// Ask before importing or playing a save made with another version of the game (the
    /// dialog's « Don't show this message again » turns it off; Settings › Advanced turns it on).
    pub warn_other_version: bool,
    /// The side shown: Solo or Multiplayer (the title bar's switch).
    pub mode: Mode,
    pub theme: Theme,
    /// Settings › Accessibility: size of the whole interface in percent (90 to 150).
    pub ui_scale: u16,
    /// Settings › Accessibility: no animations nor transitions, even when the system does not
    /// ask for it (the system's « reduce motion » is always followed).
    pub reduce_motion: bool,
    /// Settings › Accessibility: opaque panels, brighter secondary text, thicker outlines.
    pub high_contrast: bool,
}

/// The interface sizes offered (Settings › Accessibility), in percent.
pub const UI_SCALES: [u16; 6] = [80, 90, 100, 110, 125, 150];

impl Default for Launcher {
    fn default() -> Self {
        Launcher {
            on_play: OnPlay::Stay,
            check_updates: true,
            diagnostic: false,
            warn_other_version: true,
            mode: Mode::Solo,
            theme: Theme::Inazuma,
            ui_scale: 100,
            reduce_motion: false,
            high_contrast: false,
        }
    }
}

fn file(data: &Path) -> std::path::PathBuf {
    data.join("launcher.json")
}

pub fn load(data: &Path) -> Settings {
    let mut s: Settings = match read(&file(data)) {
        None => Settings::default(),
        Some(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            // The next change writes the file again: the damaged one stays beside.
            let kept = data.join(DAMAGED);
            if std::fs::read(&kept).ok().as_ref() != Some(&bytes) && std::fs::write(&kept, &bytes).is_ok() {
                TO_TELL.store(true, std::sync::atomic::Ordering::Relaxed);
                eprintln!("[settings] launcher.json is damaged ({e}): kept as {DAMAGED}");
            }
            readable_part(&bytes)
        }),
    };
    migrate(&mut s);
    s
}

/// The player was not told yet that the settings were damaged.
static TO_TELL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What to tell the player, once, about a settings file found damaged.
pub fn damaged_notice() -> Option<String> {
    TO_TELL.swap(false, std::sync::atomic::Ordering::Relaxed).then(|| fail("settings.damaged").into())
}

/// The settings file as it was when it could not be read whole.
pub const DAMAGED: &str = "launcher.damaged.json";

/// The file's content; `None`: there is none. One held for a moment by another program (an antivirus, a copy of the folder) is
/// asked for again: taken for missing, its settings would be written over.
fn read(path: &Path) -> Option<Vec<u8>> {
    for _ in 0..10 {
        match std::fs::read(path) {
            Ok(bytes) => return Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
    None
}

/// The settings of a damaged file one by one, each one that is not understood at its default value.
fn readable_part(bytes: &[u8]) -> Settings {
    fn merge(whole: &mut serde_json::Value, at: &str, from: &serde_json::Value) {
        for (name, value) in from.as_object().into_iter().flatten() {
            let here = format!("{at}/{}", name.replace('~', "~0").replace('/', "~1"));
            if value.is_object() && whole.pointer(&here).is_some_and(|v| v.is_object()) {
                merge(whole, &here, value);
                continue;
            }
            let mut tried = whole.clone();
            let Some(place) = tried.pointer_mut(at).and_then(|v| v.as_object_mut()) else { continue };
            place.insert(name.clone(), value.clone());
            if serde_json::from_value::<Settings>(tried.clone()).is_ok() {
                *whole = tried;
            }
        }
    }
    let mut whole = serde_json::to_value(Settings::default()).unwrap_or_default();
    if let Ok(damaged) = serde_json::from_slice(bytes) {
        merge(&mut whole, "", &damaged);
    }
    serde_json::from_value(whole).unwrap_or_default()
}

/// Once: a player still on the old 100 MB default moves to 250 MB; any
/// other choice stays, and so does a later choice of 100 MB.
fn migrate(s: &mut Settings) {
    // A size from an edited file that is not offered goes back to 100 %.
    if !UI_SCALES.contains(&s.launcher.ui_scale) {
        s.launcher.ui_scale = 100;
    }
    if s.backups_250 {
        return;
    }
    s.backups_250 = true;
    if s.backups.max_mb == 100 {
        s.backups.max_mb = 250;
    }
}

pub fn save(data: &Path, s: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(data).map_err(|e| fail("settings.writeFailed").detail(e))?;
    crate::paths::write_whole(&file(data), serde_json::to_string_pretty(s).unwrap()).map_err(|e| fail("settings.writeFailed").detail(e).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_default_moves_to_250_once() {
        let dir = std::env::temp_dir().join(format!("ie-settings-mig-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file(&dir), r#"{"backups":{"enabled":true,"maxMb":100,"states":false}}"#).unwrap();
        let mut s = load(&dir);
        assert_eq!(s.backups, backups::Settings { enabled: true, max_mb: 250 });
        // A later choice of 100 MB is kept.
        s.backups.max_mb = 100;
        save(&dir, &s).unwrap();
        assert_eq!(load(&dir).backups.max_mb, 100);
        // Another value is never touched.
        std::fs::write(file(&dir), r#"{"backups":{"enabled":true,"maxMb":500,"states":false}}"#).unwrap();
        assert_eq!(load(&dir).backups, backups::Settings { enabled: true, max_mb: 500 });
        std::fs::remove_dir_all(&dir).ok();
    }

    /// One value not understood (a newer launcher's, an edited file) loses that one only; a file cut short or full of zeros
    /// (a power cut) gives the defaults. The file is kept beside, whatever is saved next.
    #[test]
    fn a_damaged_file() {
        let d = std::env::temp_dir().join(format!("ie-settings-damaged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let text = r#"{"version":"BEBF","backups":{"enabled":"yes","maxMb":500},"launcher":{"onPlay":"dance","uiScale":125},"backups250":true}"#;
        std::fs::write(file(&d), text).unwrap();
        let s = load(&d);
        assert_eq!((s.version.as_deref(), s.backups.max_mb, s.backups.enabled), (Some("BEBF"), 500, true));
        assert_eq!((s.launcher.on_play, s.launcher.ui_scale), (OnPlay::Stay, 125));
        save(&d, &s).unwrap();
        assert_eq!(load(&d), s);
        assert_eq!(std::fs::read_to_string(d.join(DAMAGED)).unwrap(), text);
        for bytes in [&text.as_bytes()[..60], &[0; 200], b"", b"\"x\""] {
            std::fs::write(file(&d), bytes).unwrap();
            assert_eq!(load(&d), Settings::default());
            assert_eq!(std::fs::read(d.join(DAMAGED)).unwrap(), bytes);
        }
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn load_save() {
        let d = std::env::temp_dir().join(format!("ie-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(load(&d), Settings::default());
        // The safety copies: 250 MB by default. « states » (quick saves copied or not, until 0.1.33) is
        // ignored: they always are.
        assert_eq!(Settings::default().backups, backups::Settings { enabled: true, max_mb: 250 });
        let mut s = Settings::default();
        s.backups.max_mb = 0;
        save(&d, &s).unwrap();
        assert_eq!(load(&d), s);
        std::fs::write(file(&d), "{\"backups\":{\"enabled\":false},\"unknown\":1}").unwrap();
        assert_eq!(load(&d).backups, backups::Settings { enabled: false, ..backups::Settings::default() });
        // The launcher's behaviour: on by default, kept, an unknown value gives the default.
        assert_eq!(load(&d).launcher, Launcher { on_play: OnPlay::Stay, check_updates: true, diagnostic: false, warn_other_version: true, mode: Mode::Solo, ..Launcher::default() });
        std::fs::write(file(&d), "{\"launcher\":{\"onPlay\":\"minimize\"}}").unwrap();
        assert_eq!(load(&d).launcher, Launcher { on_play: OnPlay::Minimize, check_updates: true, diagnostic: false, warn_other_version: true, mode: Mode::Solo, ..Launcher::default() });
        std::fs::write(file(&d), "{\"launcher\":{\"diagnostic\":true}}").unwrap();
        assert!(load(&d).launcher.diagnostic);
        std::fs::write(file(&d), "{\"launcher\":{\"checkUpdates\":false}}").unwrap();
        assert!(!load(&d).launcher.check_updates);
        // The side last used comes back; an unknown one gives Solo.
        std::fs::write(file(&d), "{\"launcher\":{\"mode\":\"multi\"}}").unwrap();
        assert_eq!(load(&d).launcher.mode, Mode::Multi);
        std::fs::write(file(&d), "{\"launcher\":{\"mode\":\"other\"}}").unwrap();
        assert_eq!(load(&d).launcher.mode, Mode::Solo);
        // Accessibility: off and 100 % by default, kept, a size not offered goes back to 100 %.
        assert_eq!((Launcher::default().ui_scale, Launcher::default().reduce_motion, Launcher::default().high_contrast), (100, false, false));
        std::fs::write(file(&d), "{\"launcher\":{\"uiScale\":125,\"reduceMotion\":true,\"highContrast\":true}}").unwrap();
        let l = load(&d).launcher;
        assert_eq!((l.ui_scale, l.reduce_motion, l.high_contrast), (125, true, true));
        std::fs::write(file(&d), "{\"launcher\":{\"uiScale\":400}}").unwrap();
        assert_eq!(load(&d).launcher.ui_scale, 100);
        for (name, theme) in [("base", Theme::Inazuma), ("arcade", Theme::Arcade), ("white", Theme::VictoryLight), ("night", Theme::Inazuma), ("flame", Theme::Arcade), ("snow", Theme::VictoryLight), ("inazuma", Theme::Inazuma), ("victory_dark", Theme::VictoryDark), ("victory_light", Theme::VictoryLight)] {
            std::fs::write(file(&d), format!("{{\"launcher\":{{\"theme\":\"{name}\"}}}}")).unwrap();
            assert_eq!(load(&d).launcher.theme, theme, "{name}");
            save(&d, &load(&d)).unwrap();
            assert!(std::fs::read_to_string(file(&d)).unwrap().contains(&format!("\"{}\"", theme.name())), "written under its new name");
        }
        std::fs::write(file(&d), "{\"launcher\":{\"theme\":\"of a newer launcher\",\"uiScale\":125}}").unwrap();
        assert_eq!((load(&d).launcher.theme, load(&d).launcher.ui_scale), (Theme::Inazuma, 125));
        std::fs::write(file(&d), "not json").unwrap();
        assert_eq!(load(&d), Settings::default());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn one_theme_with_the_games() {
        let d = std::env::temp_dir().join(format!("ie-theme-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (fire, ie1, ie3) = (version_of("BEEF").unwrap(), version_of("YEEF").unwrap(), version_of("AXGP").unwrap());
        let says = |v: &Version| ini_get(&std::fs::read_to_string(ini_of(&d, v)).unwrap_or_default(), "video", "theme");
        let choose = |theme| { let mut s = load(&d); s.launcher.theme = theme; save(&d, &s).unwrap(); };
        let pause = |v: &Version, name: &str| std::fs::write(ini_of(&d, v), ini_set(&std::fs::read_to_string(ini_of(&d, v)).unwrap(), "video", "theme", name)).unwrap();

        // The launcher's goes to the game, the rest of its file stays.
        std::fs::write(ini_of(&d, fire), "[video]\nlayout = single\n").unwrap();
        choose(Theme::VictoryLight);
        theme_to_game(&d, fire).unwrap();
        assert_eq!(says(fire).as_deref(), Some("victory_light"));
        assert!(std::fs::read_to_string(ini_of(&d, fire)).unwrap().contains("layout = single"));
        // Changed in the launcher while the game runs: the game, which changed nothing, does not undo it.
        choose(Theme::Inazuma);
        theme_from_game(&d).unwrap();
        assert_eq!(load(&d).launcher.theme, Theme::Inazuma);
        // Changed in Pause: the launcher follows, once.
        pause(fire, "arcade");
        theme_from_game(&d).unwrap();
        assert_eq!(load(&d).launcher.theme, Theme::Arcade);
        choose(Theme::VictoryLight);
        theme_from_game(&d).unwrap();
        assert_eq!(load(&d).launcher.theme, Theme::VictoryLight);
        // Changed in Pause while the launcher was closed: the next game played gets it too.
        theme_to_game(&d, fire).unwrap();
        pause(fire, "inazuma");
        theme_to_game(&d, ie1).unwrap();
        assert_eq!((load(&d).launcher.theme, says(ie1).as_deref()), (Theme::Inazuma, Some("inazuma")));
        // The names of the first modern menus: they stay modern. A choice already made is kept.
        let menus = |text: &str| { std::fs::write(ini_of(&d, ie1), text).unwrap(); theme_to_game(&d, ie1).unwrap(); ini_get(&std::fs::read_to_string(ini_of(&d, ie1)).unwrap(), "video", "game_menus") };
        assert_eq!(menus("[video]\ntheme = orange\n").as_deref(), Some("modern"));
        assert_eq!(menus("[video]\ntheme = orange\ngame_menus = original\n").as_deref(), Some("original"));
        assert_eq!(menus("[video]\ntheme = night\n"), None);
        // A value nobody knows, or none, changes nothing.
        pause(ie1, "purple");
        theme_from_game(&d).unwrap();
        assert_eq!(load(&d).launcher.theme, Theme::Inazuma);
        // Inazuma Eleven 3 has the same themes, both ways.
        choose(Theme::Arcade);
        theme_to_game(&d, ie3).unwrap();
        assert_eq!(says(ie3).as_deref(), Some("arcade"));
        pause(ie3, "victory_dark");
        theme_from_game(&d).unwrap();
        assert_eq!(load(&d).launcher.theme, Theme::VictoryDark);
        // Inazuma Eleven GO has none.
        let go = version_of("AE4P").unwrap();
        theme_to_game(&d, go).unwrap();
        assert!(!ini_of(&d, go).exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
