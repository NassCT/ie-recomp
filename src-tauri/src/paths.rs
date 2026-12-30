//! Where the launcher keeps things (decision record 0005): the player's data apart from the
//! launcher, so that a reinstall, even months later, loses none of it.
//!
//! | What                                     | Windows                   | Linux                        | macOS                                     |
//! |------------------------------------------|---------------------------|------------------------------|-------------------------------------------|
//! | settings, saves, mods, safety copies     | `%APPDATA%\IE Recomp`     | `~/.local/share/ie-recomp`    | `~/Library/Application Support/IE Recomp` |
//! | screenshots                              | `Pictures\IE Recomp`      | `~/Pictures/IE Recomp`        | `~/Pictures/IE Recomp`                    |
//! | copied cartridge, prepared game          | `%LOCALAPPDATA%\IE Recomp`| `~/.local/share/ie-recomp`    | `~/Library/Application Support/IE Recomp` |
//!
//! The development launcher (`dev_mode`: `IE_RECOMP_DEV_KIT` or `IE_RECOMP_DEV=1`) has the same
//! layout under its own names, `IE Recomp Dev` (`ie-recomp-dev` on Linux): `%APPDATA%\IE Recomp
//! Dev`, `%LOCALAPPDATA%\IE Recomp Dev`, `Pictures\IE Recomp Dev`. It never touches the player's
//! folders, and its web view keeps its own data (`webview/` in its local folder: the interface's
//! language, music, gamepad) instead of the installed launcher's.
//!
//! `IE_RECOMP_DIR` puts everything in a single folder (tests or development); it wins over the rest.
//! With `IE_RECOMP_LAYOUT=organized`, an explicitly verified migration puts the prepared binaries in
//! `game/` and the edition artwork in `artwork/<stem>/`, leaving player data in its original folders.
//!
//! Installed by a game catalog (catalog.rs: `--data`, `RECOMPLAUNCHER_DATA`), everything is in the
//! catalog's data folder (`Paths::catalog`): settings, saves and logs at its root, `screenshots/`,
//! `cartridge/`, `game/`, `webview/`.

use std::path::{Path, PathBuf};

/// The folder name: each system's convention.
const NAME: &str = if cfg!(target_os = "linux") { "ie-recomp" } else { "IE Recomp" };
/// The development launcher's.
const DEV_NAME: &str = if cfg!(target_os = "linux") { "ie-recomp-dev" } else { "IE Recomp Dev" };
/// The pictures folder's name (the same on every system).
const PICTURES: &str = "IE Recomp";
const DEV_PICTURES: &str = "IE Recomp Dev";

/// The launcher runs for development: a kit built by hand (`IE_RECOMP_DEV_KIT`, updates.rs) or
/// `IE_RECOMP_DEV=1`. It then uses its own folders (`IE Recomp Dev`).
pub fn dev_mode() -> bool {
    let set = |name: &str| std::env::var_os(name).is_some_and(|v| !v.is_empty() && v != "0");
    set(crate::updates::DEV_KIT_VAR) || set("IE_RECOMP_DEV")
}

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

#[cfg(target_os = "android")]
static MOBILE_STORAGE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
pub fn set_mobile_storage(path: PathBuf) {
    let _ = MOBILE_STORAGE.set(path);
}

#[cfg(target_os = "android")]
pub fn mobile_storage() -> Option<&'static Path> {
    MOBILE_STORAGE.get().map(PathBuf::as_path)
}

#[cfg(target_os = "android")]
pub fn mobile_game_storage(v: &crate::cartridge::Version) -> Option<PathBuf> {
    let dir = mobile_storage()?.parent()?.join("data").join(v.stem);
    dir.is_dir().then_some(dir)
}

impl Paths {
    /// Everything in a single folder, like the old launcher (development, tests).
    pub fn single(dir: PathBuf) -> Paths {
        Paths { shots: dir.join("screenshots"), local: dir.clone(), data: dir, single: true }
    }

    pub fn system() -> Paths {
        #[cfg(target_os = "android")]
        if let Some(dir) = mobile_storage() {
            // The Android game activity already stores each game's player data
            // in files/data/<module_id>. Reuse it instead of creating parallel saves.
            return Paths::single(mobile_game_storage(crate::game::version()).unwrap_or_else(|| dir.to_path_buf()));
        }
        if let Some(dir) = std::env::var_os("IE_RECOMP_DIR") {
            let dir = PathBuf::from(dir);
            #[cfg(not(target_os = "android"))]
            return crate::desktop_layout::override_paths(dir);
            #[cfg(target_os = "android")]
            return Paths::single(dir);
        }
        if let Some(dir) = crate::catalog::data_dir() {
            return Paths::catalog(dir);
        }
        let home = dirs::home_dir().unwrap_or_default();
        let data = dirs::data_dir().unwrap_or_else(|| home.clone());
        let local = dirs::data_local_dir().unwrap_or(home);
        Paths::under(&data, &local, dirs::picture_dir().as_deref(), dev_mode())
    }

    /// Everything in the data folder a game catalog gives (catalog.rs), nothing elsewhere: the
    /// same layout as the player's folders, with the local folder's content beside the data.
    pub fn catalog(dir: PathBuf) -> Paths {
        Paths { shots: dir.join("screenshots"), local: dir.clone(), data: dir, single: false }
    }

    /// The folders under the system's data, local data and pictures folders: the player's
    /// (`IE Recomp`) or the development launcher's (`IE Recomp Dev`).
    pub fn under(data: &Path, local: &Path, pictures: Option<&Path>, dev: bool) -> Paths {
        let (name, shots_name) = if dev { (DEV_NAME, DEV_PICTURES) } else { (NAME, PICTURES) };
        let data = data.join(name);
        let shots = pictures.map(|p| p.join(shots_name)).unwrap_or_else(|| data.join("screenshots"));
        Paths { shots, local: local.join(name), data, single: false }
    }

    /// The web view's own data in development (cookies, local storage: the interface's
    /// language, music, gamepad), apart from the installed launcher's.
    pub fn webview(&self) -> PathBuf {
        self.local.join("webview")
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

    /// Lightweight disk cache of identified cartridge metadata (`meta.json`, cartridge.rs).
    pub fn cartridge_meta(&self) -> PathBuf {
        self.local.join("meta.json")
    }

    /// The safety copies (backups.rs).
    pub fn backups(&self) -> PathBuf {
        self.data.join("backups")
    }

    /// A version's illustrations and icon, read from its own cartridge (art.rs).
    /// Desktop layouts group them by edition; legacy single-folder and Android
    /// retain their established paths.
    pub fn art_of(&self, v: &crate::cartridge::Version) -> PathBuf {
        #[cfg(not(target_os = "android"))]
        if !self.single { return crate::desktop_layout::art_path(self, v); }
        self.legacy_art_of(v)
    }

    pub fn grouped_art_of(&self, v: &crate::cartridge::Version) -> PathBuf {
        self.local.join("artwork").join(v.stem)
    }

    pub fn legacy_art_of(&self, v: &crate::cartridge::Version) -> PathBuf {
        self.local.join(format!("art-{}", v.stem))
    }

    /// Where older launchers put a version's illustrations: `art/` for Tempête de Feu,
    /// `art-ie2glace/` for Tempête de Glace (rename.rs).
    pub fn old_art_of(&self, v: &crate::cartridge::Version) -> PathBuf {
        if v.code == crate::cartridge::versions()[0].code { self.local.join("art") } else { self.local.join(format!("art-{}", v.old_stem)) }
    }

    /// Pictures the player or the owner chose for the home page, one per version
    /// (`backgrounds/ie2blizzard.webp`): never shipped, only read (lib.rs `background`).
    pub fn backgrounds(&self) -> PathBuf {
        self.data.join("backgrounds")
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

/// The launcher's identifier until 2026-12-06 (now `fr.ierecomp.launcher`): its web view data
/// folder, `%LOCALAPPDATA%\fr.ie2recomp.launcher`, may be left over.
pub const OLD_IDENTIFIER: &str = "fr.ie2recomp.launcher";

/// Removes the web view data folder of the launcher's old identifier, `<local>/<OLD_IDENTIFIER>`,
/// when it holds nothing but the web view's cache (`EBWebView`); anything else in it, and it
/// stays. Returns what was done, for the log (`None`: no such folder).
pub fn remove_old_webview(local: &Path) -> Option<String> {
    let dir = local.join(OLD_IDENTIFIER);
    if !dir.is_dir() {
        return None;
    }
    let others: Vec<String> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != "EBWebView")
        .collect();
    if !others.is_empty() {
        return Some(format!("{} kept: it holds more than the web view's cache ({})", dir.display(), others.join(", ")));
    }
    Some(match std::fs::remove_dir_all(&dir) {
        Ok(()) => format!("{} removed (web view cache of the old identifier)", dir.display()),
        Err(e) => format!("{} kept: {e}", dir.display()),
    })
}

/// A line in `logs/startup.log` (and the terminal).
pub fn startup_log(paths: &Paths, line: &str) {
    eprintln!("[startup] {line}");
    let dir = paths.data.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("startup.log")) {
        use std::io::Write;
        let _ = writeln!(f, "{line}");
    }
}

/// Whether the launcher has never been used with this data folder: no settings of its own, none of a game.
pub fn first_start(data: &Path) -> bool {
    !data.join("launcher.json").exists()
        && !std::fs::read_dir(data).is_ok_and(|d| d.flatten().any(|f| f.path().extension().is_some_and(|e| e == "ini")))
}

/// Writes a file the player cares about (settings, a save): beside it first, then in its place, so
/// that a full disk or a power cut leaves the old one whole instead of half a file.
pub fn write_whole(path: &Path, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    // One at a time: two writers of a file would share the one beside it.
    static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _writing = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    // A link the player made stays a link: the file it leads to is replaced.
    let path = &std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut tmp = path.clone().into_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let done = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(bytes.as_ref())?;
        f.sync_all()
    });
    done.and_then(|()| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_start() {
        let d = std::env::temp_dir().join(format!("ie-first-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert!(first_start(&d), "no folder yet");
        std::fs::create_dir_all(d.join("saves")).unwrap();
        assert!(first_start(&d));
        std::fs::write(d.join("ie1.ini"), "").unwrap();
        assert!(!first_start(&d), "a game was played");
        std::fs::remove_file(d.join("ie1.ini")).unwrap();
        std::fs::write(d.join("launcher.json"), "{}").unwrap();
        assert!(!first_start(&d));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn single_folder() {
        let p = Paths::single(PathBuf::from("/tmp/x"));
        assert_eq!(p.saves(), PathBuf::from("/tmp/x/saves"));
        assert_eq!(p.shots, PathBuf::from("/tmp/x/screenshots"));
        assert_eq!(p.game(), PathBuf::from("/tmp/x"));
        assert_eq!(p.cartridge(), PathBuf::from("/tmp/x/cartridge"));
        assert_eq!(p.cartridge_meta(), PathBuf::from("/tmp/x/meta.json"));
    }

    /// The development launcher: the same layout, its own folders, nothing shared.
    #[test]
    fn dev_folders() {
        let (data, local, pictures) = (PathBuf::from("/r/Roaming"), PathBuf::from("/r/Local"), PathBuf::from("/r/Pictures"));
        let player = Paths::under(&data, &local, Some(&pictures), false);
        let dev = Paths::under(&data, &local, Some(&pictures), true);
        assert_eq!(player.data, data.join(NAME));
        assert_eq!(player.local, local.join(NAME));
        assert_eq!(player.shots, pictures.join("IE Recomp"));
        assert_eq!(dev.data, data.join(DEV_NAME));
        assert_eq!(dev.local, local.join(DEV_NAME));
        assert_eq!(dev.shots, pictures.join("IE Recomp Dev"));
        assert!(DEV_NAME.ends_with("Dev") || DEV_NAME.ends_with("-dev"));
        assert_eq!((dev.saves(), dev.game(), dev.cartridge()), (data.join(DEV_NAME).join("saves"), local.join(DEV_NAME).join("game"), local.join(DEV_NAME).join("cartridge")));
        assert_eq!(dev.webview(), local.join(DEV_NAME).join("webview"));
        assert!(!dev.single);
        // Nothing of the development launcher is inside the player's folders, or the reverse.
        for (a, b) in [(&dev.data, &player.data), (&dev.local, &player.local), (&dev.shots, &player.shots)] {
            assert!(!a.starts_with(b) && !b.starts_with(a), "{} {}", a.display(), b.display());
        }
        // Without a pictures folder, the screenshots go with the data.
        assert_eq!(Paths::under(&data, &local, None, true).shots, data.join(DEV_NAME).join("screenshots"));
    }

    /// A catalog's data folder holds everything, and the game is not at its root.
    #[test]
    fn catalog_folder() {
        let d = PathBuf::from("/games/IE/recompdata");
        let p = Paths::catalog(d.clone());
        assert_eq!((p.saves(), p.mods(), p.shots.clone()), (d.join("saves"), d.join("mods"), d.join("screenshots")));
        assert_eq!((p.game(), p.cartridge(), p.webview(), p.downloads()), (d.join("game"), d.join("cartridge"), d.join("webview"), d.join("downloads")));
        assert!(!p.single);
    }

    #[test]
    fn old_webview_folder() {
        let local = std::env::temp_dir().join(format!("ie-old-webview-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&local);
        assert_eq!(remove_old_webview(&local), None);
        // Only the web view's cache: removed.
        std::fs::create_dir_all(local.join(OLD_IDENTIFIER).join("EBWebView/Default")).unwrap();
        std::fs::write(local.join(OLD_IDENTIFIER).join("EBWebView/Default/Cookies"), b"x").unwrap();
        assert!(remove_old_webview(&local).unwrap().contains("removed"));
        assert!(!local.join(OLD_IDENTIFIER).exists());
        // Anything else: kept, whole.
        std::fs::create_dir_all(local.join(OLD_IDENTIFIER).join("EBWebView")).unwrap();
        std::fs::write(local.join(OLD_IDENTIFIER).join("notes.txt"), b"mine").unwrap();
        assert!(remove_old_webview(&local).unwrap().contains("kept"));
        assert!(local.join(OLD_IDENTIFIER).join("notes.txt").is_file() && local.join(OLD_IDENTIFIER).join("EBWebView").is_dir());
        // Neighbours are never touched.
        assert!(local.exists());
        std::fs::remove_dir_all(&local).unwrap();
    }

    #[test]
    fn a_refused_write_keeps_the_old_file() {
        let dir = std::env::temp_dir().join(format!("ie-write-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("ie2.ini");
        write_whole(&file, "first").unwrap();
        write_whole(&file, "second").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"second");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing is left beside it");
        // The file beside cannot be made (a folder has its name): the old one stays.
        std::fs::create_dir(dir.join("ie2.ini.tmp")).unwrap();
        assert!(write_whole(&file, "third").is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"second");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn system_folders() {
        if std::env::var_os("IE_RECOMP_DIR").is_some() {
            return;
        }
        let p = Paths::system();
        let name = if dev_mode() { DEV_NAME } else { NAME };
        assert!(p.data.ends_with(name) && p.local.ends_with(name));
        assert!(p.game().ends_with("game") && !p.single);
    }
}
