//! Android stores each edition in its own existing files/data/<stem> directory.
//! A settings snapshot captures the edition and its sibling paths before any
//! asynchronous game launch. Only explicit, recognized preferences can travel
//! between edition INIs; game data, saves, mods and launcher identities never do.

use super::*;
use crate::cartridge::Version;
use std::fs;
use std::path::PathBuf;

const MAX_INI_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug)]
struct EditionFile {
    version: Version,
    ini: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) struct MobileSettings {
    current: EditionFile,
    peers: Vec<EditionFile>,
    fallback: Option<PathBuf>,
    before_play: Option<BTreeMap<String, String>>,
}

fn write_err(path: &Path, e: impl std::fmt::Display) -> String {
    fail("fs.writeFailed").with("path", path.display()).detail(e).into()
}

fn read_err(path: &Path, e: impl std::fmt::Display) -> String {
    fail("fs.readFailed").with("path", path.display()).detail(e).into()
}

fn safe_stem(stem: &str) -> bool {
    !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn directory(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

/// Restrict every write/read to a regular INI in a captured edition directory.
/// No linked file or directory is an import/write target in the mobile sandbox.
fn read_ini(path: &Path) -> Result<Option<String>, String> {
    if !path.parent().is_some_and(directory) { return Err(read_err(path, "Invalid edition directory")); }
    match path.symlink_metadata() {
        Ok(m) if m.is_file() && !m.file_type().is_symlink() && m.len() <= MAX_INI_BYTES => {
            fs::read_to_string(path).map(Some).map_err(|e| read_err(path, e))
        }
        Ok(_) => Err(read_err(path, "Invalid edition settings file")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(read_err(path, e)),
    }
}

fn write_ini(path: &Path, text: &str) -> Result<(), String> {
    // Recheck the parent and destination immediately before the existing atomic
    // write helper. The caller holds the launcher's exclusive operation guard.
    read_ini(path)?;
    if text.len() as u64 > MAX_INI_BYTES { return Err(write_err(path, "Settings file too large")); }
    crate::paths::write_whole(path, text).map_err(|e| write_err(path, e))
}

/// Hidden trials and non-preference data must not acquire a new synchronization
/// path merely because the engines serialize or reset them on exit.
fn mobile_shared(id: &str) -> bool {
    shared(id) && !id.starts_with("photo.")
        && !matches!(id, "game.button_play" | "game.station" | "ui.match_stats" | "ui.speedrun_timer" | "ui.speedrun_corner"
            | "video.fullscreen" | "video.window_scale" | "video.integer_scale" | "video.wide_side" | "video.pip")
}

fn explicit(text: &str, is_3ds: bool) -> BTreeMap<String, String> {
    let mut changes = shared_of_for_platform(text, is_3ds, true);
    changes.retain(|id, _| mobile_shared(id));
    changes
}

fn same_game(a: &Version, b: &Version) -> bool {
    a.game == b.game && a.is_3ds() == b.is_3ds()
}

/// Source settings must already be explicitly present. When crossing games,
/// use the same common-settings contract that desktop uses, including its
/// console-specific directional binding conversion.
fn for_peer(source: &Version, dest: &Version, changes: &BTreeMap<String, String>, now: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut chosen: BTreeMap<String, String> = changes.iter().filter(|(id, _)| mobile_shared(id)
        && (same_game(source, dest) || (for_all_games(id) && id.as_str() != "video.widescreen"))).map(|(id, v)| (id.clone(), v.clone())).collect();
    if source.is_3ds() != dest.is_3ds() {
        chosen = for_other_console(&chosen, now, source.is_3ds());
    }
    chosen
}

impl MobileSettings {
    /// Capture the known edition directories only. In particular do not create
    /// missing sibling directories, follow symlinks or sweep arbitrary folders.
    fn capture(root: &Path, current: &Version, data_root: Option<&Path>, global: Option<&Path>, versions: &[Version]) -> Result<Self, String> {
        if !directory(root) || !safe_stem(current.stem) { return Err(read_err(root, "Invalid player data directory")); }
        let root = root.canonicalize().map_err(|e| read_err(root, e))?;
        let current = EditionFile { version: current.clone(), ini: ini_of(&root, current) };
        let mut peers = Vec::new();
        if let Some(base) = data_root.filter(|path| directory(path)).and_then(|path| path.canonicalize().ok()) {
            for v in versions.iter().filter(|v| v.code != current.version.code && safe_stem(v.stem)) {
                let folder = base.join(v.stem);
                if !directory(&folder) { continue; }
                let Ok(folder) = folder.canonicalize() else { continue; };
                if folder.parent() != Some(base.as_path()) || folder == root { continue; }
                peers.push(EditionFile { version: v.clone(), ini: ini_of(&folder, v) });
            }
        }
        // Before a module exists the launcher can store preferences in
        // mobile-ui/<stem>.ini. This is the same edition, not a sibling or a
        // general settings file. Capture that exact source and never erase it.
        let fallback = global.filter(|path| directory(path)).and_then(|path| path.canonicalize().ok())
            .filter(|path| path != &root).map(|path| ini_of(&path, &current.version));
        Ok(Self { current, peers, fallback, before_play: None })
    }

    /// The caller has already selected/reserved this specific edition. Capture
    /// the mobile root once; later settings operations do not read game::version().
    #[cfg(target_os = "android")]
    pub(crate) fn for_android(root: &Path, current: &Version) -> Result<Self, String> {
        let global = crate::paths::mobile_storage();
        let data_root = global.and_then(Path::parent).map(|p| p.join("data"));
        Self::capture(root, current, data_root.as_deref(), global, crate::cartridge::versions())
    }

    pub(crate) fn data(&self) -> &Path {
        // capture() only forms a filename in an existing canonical directory.
        self.current.ini.parent().expect("edition INI has a parent")
    }

    fn text(&self) -> Result<String, String> { Ok(read_ini(&self.current.ini)?.unwrap_or_default()) }

    pub(crate) fn read(&self) -> Result<BTreeMap<String, String>, String> {
        Ok(read_text_for_platform(&self.text()?, self.current.version.is_3ds(), true))
    }

    /// Propagate only the passed part of the current file. Never create peer INIs:
    /// a first launch seeds an edition separately, preserving choices already there.
    fn propagate(&self, changes: &BTreeMap<String, String>) -> Result<(), String> {
        if changes.is_empty() { return Ok(()); }
        let now = self.read()?;
        let mut failed = None;
        for peer in &self.peers {
            let chosen = for_peer(&self.current.version, &peer.version, changes, &now);
            if chosen.is_empty() { continue; }
            let result = (|| {
                let Some(before) = read_ini(&peer.ini)? else { return Ok(()); };
                let out = write_accepted_for_platform(&before, &chosen, peer.version.is_3ds(), true)?;
                if out != before { write_ini(&peer.ini, &out)?; }
                Ok::<_, String>(())
            })();
            if let Err(e) = result { failed.get_or_insert(e); }
        }
        failed.map_or(Ok(()), Err)
    }

    pub(crate) fn write(&self, changes: &BTreeMap<String, String>) -> Result<BTreeMap<String, String>, String> {
        let before = self.text()?;
        let out = write_text_for_platform(&before, changes, self.current.version.is_3ds(), true)?;
        if out != before { write_ini(&self.current.ini, &out)?; }
        // Only the explicit values chosen in this interaction travel to peers.
        // Never propagate keys added by normalizing the current INI.
        self.propagate(changes)?;
        Ok(read_text_for_platform(&out, self.current.version.is_3ds(), true))
    }

    /// On the first play, prefer the latest explicitly stored settings of the
    /// same game, then the common preferences of the other games. A player's
    /// choices in the target INI (including settings made before its first play)
    /// always take precedence; no defaults or hidden trials are injected.
    pub(crate) fn seed(&self) -> Result<(), String> {
        let before = self.text()?;
        let had_controls = has_controls(&before);
        // Existing controls distinguish a previously initialized INI. Do not
        // seed it again every launch: later differences may be deliberate.
        if had_controls { return Ok(()); }
        let newest = |same: bool| self.peers.iter().filter(|peer| same_game(&peer.version, &self.current.version) == same)
            .filter_map(|peer| {
                let text = read_ini(&peer.ini).ok().flatten()?;
                let chosen = for_peer(&peer.version, &self.current.version, &explicit(&text, peer.version.is_3ds()),
                    &read_text_for_platform(&text, peer.version.is_3ds(), true));
                let modified = fs::metadata(&peer.ini).and_then(|m| m.modified()).ok()?;
                (!chosen.is_empty()).then_some((modified, chosen))
            }).max_by_key(|(modified, _)| *modified).map(|(_, chosen)| chosen);
        let mut changes = newest(false).unwrap_or_default();
        changes.extend(newest(true).unwrap_or_default());
        // The player's exact-edition preferences made before preparation win
        // over other games' defaults/preferences, but never over a value already
        // chosen in the prepared edition. Only known explicit settings.
        if let Some(text) = self.fallback.as_deref().and_then(|p| read_ini(p).ok().flatten()) {
            let is_3ds = self.current.version.is_3ds();
            let mut exact = explicit(&text, is_3ds);
            // UI language is normally controlled globally (shared_of skips it
            // across games). Here the fallback is the very same edition.
            if ini_get(&text, "ui", "language").is_some() {
                if let Some(language) = read_text_for_platform(&text, is_3ds, true).get("ui.language") {
                    exact.insert("ui.language".into(), language.clone());
                }
            }
            changes.extend(exact);
        }
        changes.retain(|id, _| id.split_once('.').is_some_and(|(section, key)| ini_get(&before, section, key).is_none()));
        if changes.is_empty() { return Ok(()); }
        let out = write_accepted_for_platform(&before, &changes, self.current.version.is_3ds(), true)?;
        if out != before { write_ini(&self.current.ini, &out)?; }
        Ok(())
    }

    /// Take a baseline *after* initial preferences/theme have been seeded, but
    /// before the game process starts. Defaults written by a first launch are
    /// not mistaken for changes made in its Pause menu.
    pub(crate) fn remember_before_play(&mut self) -> Result<(), String> {
        self.before_play = Some(self.read()?);
        Ok(())
    }

    /// Called only after the actual game lease ended, with the original snapshot.
    /// Propagate explicit preferences which actually changed relative to that
    /// launch's effective values, not the entire INI or stale defaults.
    pub(crate) fn sync_after_play(&self) -> Result<(), String> {
        let Some(before) = &self.before_play else { return Ok(()); };
        let mut changed = explicit(&self.text()?, self.current.version.is_3ds());
        changed.retain(|id, value| before.get(id).is_some_and(|old| old != value));
        self.propagate(&changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    fn one(k: &str, v: &str) -> BTreeMap<String, String> { BTreeMap::from([(k.into(), v.into())]) }

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().canonicalize().unwrap()
                .join(format!("mobile-settings-sync-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&path).unwrap();
            fs::create_dir(path.join("data")).unwrap();
            Self(path)
        }
        fn data(&self) -> PathBuf { self.0.join("data") }
        fn version(code: &str) -> &'static Version { crate::cartridge::version_of(code).unwrap() }
        fn dir(&self, code: &str) -> PathBuf { self.data().join(Self::version(code).stem) }
        fn ini(&self, code: &str) -> PathBuf { ini_of(&self.dir(code), Self::version(code)) }
        fn make(&self, code: &str, text: &str) {
            fs::create_dir_all(self.dir(code)).unwrap();
            fs::write(self.ini(code), text).unwrap();
        }
        fn read(&self, code: &str) -> String { fs::read_to_string(self.ini(code)).unwrap() }
        fn snapshot(&self, code: &str) -> MobileSettings {
            MobileSettings::capture(&self.dir(code), Self::version(code), Some(&self.data()), None, crate::cartridge::versions()).unwrap()
        }
        fn get(&self, code: &str, s: &str, k: &str) -> Option<String> { ini_get(&self.read(code), s, k) }
    }
    impl Drop for Fixture {
        fn drop(&mut self) { fs::remove_dir_all(&self.0).unwrap(); }
    }

    #[test]
    fn mobile_write_uses_real_sibling_inis_and_preserves_distinct_games() {
        let f = Fixture::new();
        f.make("BEEF", "[video]\nlayout = phone\nresolution_3d = 1\n[mods]\nenabled = fixture-fire\n[game]\nsave = fire.sav\n");
        f.make("BEBF", "[video]\nresolution_3d = 2\n[mods]\nenabled = fixture-ice\n[game]\nsave = ice.sav\n");
        f.make("AXGP", "[video]\nresolution_3d = 4\nwidescreen = 21:9\n[game]\nsave = ogre\n");
        let s = f.snapshot("BEEF");
        assert_eq!(s.data(), f.dir("BEEF").canonicalize().unwrap());
        // This edition was absent at snapshot time, and must not be added later
        // merely because an unrelated preparation created its directory.
        f.make("YEEF", "[video]\nresolution_3d = 6\n");
        let untouched = f.read("YEEF");
        let changes = BTreeMap::from([
            ("touch.size".to_string(), "145".to_string()), ("video.resolution_3d".to_string(), "3".to_string()),
            ("video.layout".to_string(), "stacked".to_string()), ("video.widescreen".to_string(), "off".to_string()),
            ("video.second_window".to_string(), "false".to_string()),
        ]);
        assert_eq!(s.write(&changes).unwrap()["touch.size"], "145");
        assert_eq!(f.get("BEBF", "touch", "size").as_deref(), Some("145"));
        assert_eq!(f.get("BEBF", "video", "resolution_3d").as_deref(), Some("3"));
        assert_eq!(f.get("BEBF", "video", "layout").as_deref(), Some("stacked"));
        assert_eq!(f.get("BEBF", "game", "save").as_deref(), Some("ice.sav"));
        assert_eq!(f.get("BEBF", "mods", "enabled").as_deref(), Some("fixture-ice"));
        assert_eq!(f.get("AXGP", "touch", "size").as_deref(), Some("145"));
        assert_eq!(f.get("AXGP", "video", "resolution_3d").as_deref(), Some("4"));
        assert_eq!(f.get("AXGP", "video", "widescreen").as_deref(), Some("21:9"));
        assert_eq!(f.get("AXGP", "video", "layout"), None);
        assert_eq!(f.read("YEEF"), untouched);
    }

    #[test]
    fn mobile_seed_only_fills_unset_preferences() {
        let f = Fixture::new();
        f.make("BEEF", "[touch]\nsize = 175\n[video]\nresolution_3d = 1\n[game]\nsave = player.sav\n");
        f.make("BEBF", "[touch]\nsize = 80\nopacity = 70\n[video]\nresolution_3d = 6\n[keyboard]\nby_position = true\nA = X\n[mods]\nenabled = other\n[game]\nsave = another.sav\n");
        f.make("YEEF", "[audio]\nvolume = 24\n[ui]\nspeedrun_timer = true\n");
        let s = f.snapshot("BEEF");
        s.seed().unwrap();
        assert_eq!(f.get("BEEF", "touch", "size").as_deref(), Some("175"));
        assert_eq!(f.get("BEEF", "touch", "opacity").as_deref(), Some("70"));
        assert_eq!(f.get("BEEF", "video", "resolution_3d").as_deref(), Some("1"));
        assert_eq!(f.get("BEEF", "audio", "volume").as_deref(), Some("24"));
        assert_eq!(f.get("BEEF", "keyboard", "A").as_deref(), Some("X"));
        assert_eq!(f.get("BEEF", "game", "save").as_deref(), Some("player.sav"));
        assert_eq!(f.get("BEEF", "mods", "enabled"), None);
        assert_eq!(f.get("BEEF", "ui", "speedrun_timer"), None);
        let once = f.read("BEEF");
        f.make("BEBF", "[touch]\nopacity = 18\n");
        s.seed().unwrap();
        assert_eq!(f.read("BEEF"), once);
    }

    #[test]
    fn mobile_seed_prefers_exact_preparation_fallback_without_replacing_target_choices() {
        let f = Fixture::new();
        let global = f.0.join("mobile-ui");
        fs::create_dir(&global).unwrap();
        let fallback = ini_of(&global, Fixture::version("BEEF"));
        let original = "[touch]\nsize = 80\nopacity = 72\n[ui]\nlanguage = fr\n[game]\nsave = unknown.sav\n[mods]\nenabled = never\n[photo]\nreplay_offer = false\n";
        fs::write(&fallback, original).unwrap();
        // Another pre-preparation edition's file is not a source for this one.
        fs::write(ini_of(&global, Fixture::version("BEBF")), "[audio]\nvolume = 99\n").unwrap();
        f.make("BEEF", "[video]\nlayout = phone\n[touch]\nsize = 175\n[game]\nsave = player.sav\n");
        f.make("BEBF", "[touch]\nopacity = 40\n");
        let s = MobileSettings::capture(&f.dir("BEEF"), Fixture::version("BEEF"), Some(&f.data()), Some(&global), crate::cartridge::versions()).unwrap();
        s.seed().unwrap();
        assert_eq!(f.get("BEEF", "touch", "size").as_deref(), Some("175"));
        assert_eq!(f.get("BEEF", "touch", "opacity").as_deref(), Some("72"));
        assert_eq!(f.get("BEEF", "ui", "language").as_deref(), Some("fr"));
        assert_eq!(f.get("BEEF", "game", "save").as_deref(), Some("player.sav"));
        assert_eq!(f.get("BEEF", "audio", "volume"), None);
        assert_eq!(f.get("BEEF", "mods", "enabled"), None);
        assert_eq!(f.get("BEEF", "photo", "replay_offer"), None);
        assert_eq!(fs::read_to_string(fallback).unwrap(), original);
    }

    #[test]
    fn mobile_sync_after_play_only_copies_preferences_actually_changed_in_pause() {
        let f = Fixture::new();
        f.make("BEEF", "[touch]\nopacity = 60\n[audio]\nvolume = 35\n[game]\nrewind = true\nsave = player.sav\n");
        f.make("BEBF", "[touch]\nopacity = 51\n[audio]\nvolume = 22\n[game]\nrewind = true\nsave = ice.sav\n[mods]\nenabled = ice\n");
        f.make("AXGP", "[touch]\nopacity = 43\n[audio]\nvolume = 50\n");
        let mut s = f.snapshot("BEEF");
        // No baseline means a launcher recovered mid-game must never guess what
        // changed, or propagate the game's entire settings on its exit.
        s.sync_after_play().unwrap();
        s.remember_before_play().unwrap();
        f.make("BEEF", "[touch]\nopacity = 80\nsize = 100\nautohide = 5\ncontrols = auto\n[audio]\nvolume = 35\n[game]\nrewind = false\nsave = different.sav\n[photo]\nreplay_offer = false\n[ui]\nspeedrun_timer = true\n[mods]\nenabled = different\n");
        s.sync_after_play().unwrap();
        for code in ["BEBF", "AXGP"] {
            assert_eq!(f.get(code, "touch", "opacity").as_deref(), Some("80"));
            assert_eq!(f.get(code, "touch", "size"), None);
            assert_eq!(f.get(code, "touch", "controls"), None);
            assert_eq!(f.get(code, "game", "rewind").as_deref(), Some("false"));
            assert_eq!(f.get(code, "photo", "replay_offer"), None);
            assert_eq!(f.get(code, "ui", "speedrun_timer"), None);
        }
        assert_eq!(f.get("BEBF", "audio", "volume").as_deref(), Some("22"));
        assert_eq!(f.get("AXGP", "audio", "volume").as_deref(), Some("50"));
        assert_eq!(f.get("BEBF", "mods", "enabled").as_deref(), Some("ice"));
        assert_eq!(f.get("BEBF", "game", "save").as_deref(), Some("ice.sav"));
    }

    #[test]
    fn mobile_write_does_not_create_other_editions_or_uninitialized_peer_files() {
        let f = Fixture::new();
        f.make("BEEF", "[touch]\nsize = 100\n");
        fs::create_dir(f.dir("BEBF")).unwrap();
        let s = f.snapshot("BEEF");
        s.write(&one("touch.size", "130")).unwrap();
        assert!(!f.ini("BEBF").exists());
        assert!(!f.dir("AXGP").exists());
        assert!(!f.dir("YEEF").exists());
    }

    #[cfg(unix)]
    #[test]
    fn mobile_sync_refuses_links_in_sibling_directories_or_ini_files() {
        let f = Fixture::new();
        f.make("BEEF", "[touch]\nsize = 100\n");
        let external = f.0.join("outside");
        fs::create_dir(&external).unwrap();
        let source = external.join("private.ini");
        fs::write(&source, "[touch]\nsize = 90\n").unwrap();
        std::os::unix::fs::symlink(&external, f.dir("BEBF")).unwrap();
        fs::create_dir(f.dir("AXGP")).unwrap();
        std::os::unix::fs::symlink(&source, f.ini("AXGP")).unwrap();
        let s = f.snapshot("BEEF");
        assert!(s.write(&one("touch.size", "160")).is_err());
        assert_eq!(fs::read_to_string(source).unwrap(), "[touch]\nsize = 90\n");
        assert!(!external.join("ie2blizzard.ini").exists());
    }
}
