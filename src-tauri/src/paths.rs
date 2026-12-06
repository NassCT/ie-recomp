//! Where the launcher keeps things (decision record 0005): the player's data apart from the
//! launcher, so that a reinstall, even months later, loses none of it.
//!
//! | What                                     | Windows                   | Linux                        | macOS                                     |
//! |------------------------------------------|---------------------------|------------------------------|-------------------------------------------|
//! | settings, saves, mods, safety copies     | `%APPDATA%\IE Recomp`     | `~/.local/share/ie-recomp`    | `~/Library/Application Support/IE Recomp` |
//! | screenshots                              | `Pictures\IE Recomp`      | `~/Pictures/IE Recomp`        | `~/Pictures/IE Recomp`                    |
//! | copied cartridge, prepared game          | `%LOCALAPPDATA%\IE Recomp`| `~/.local/share/ie-recomp`    | `~/Library/Application Support/IE Recomp` |
//!
//! `IE_RECOMP_DIR` puts everything in a single folder (development and tests).

use std::path::PathBuf;

/// The folder name: each system's convention.
const NAME: &str = if cfg!(target_os = "linux") { "ie-recomp" } else { "IE Recomp" };

#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    /// Settings (`ie2.ini`), `saves/`, `mods/`, `savestates/`, `logs/`, `backups/`.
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

    /// The files downloaded by updates (updates.rs).
    pub fn downloads(&self) -> PathBuf {
        self.local.join("downloads")
    }

    /// The old (French) names of the launcher's folders and files, and the new ones, in the order
    /// to rename them (a folder before what it contains). Not the names the game reads (`saves/`,
    /// `mods/`, `ie2.ini`…), which have not changed.
    fn renamed(&self) -> Vec<(PathBuf, PathBuf)> {
        let (d, l) = (&self.data, &self.local);
        let mut v = vec![
            (d.join("copies"), d.join("backups")),
            (d.join("backups").join("rapides"), d.join("backups").join("states")),
            (d.join("saves").join("supprimees"), d.join("saves").join("deleted")),
            (d.join("mods").join(".supprimes"), d.join("mods").join(".deleted")),
            (d.join("mods").join(".copie"), d.join("mods").join(".copy")),
            (l.join("cartouche"), l.join("cartridge")),
            (l.join("telechargements"), l.join("downloads")),
            (l.join("outils"), l.join("tools")),
            (l.join("tools").join("telechargement.zip"), l.join("tools").join("download.zip")),
            (l.join("construction"), l.join("build")),
            (l.join("jeu.version"), l.join("game.version")),
            (l.join("kit.nouveau"), l.join("kit.new")),
            (l.join("kit.ancien"), l.join("kit.old")),
        ];
        if !self.single {
            v.insert(5, (l.join("jeu"), l.join("game")));
        }
        v
    }

    /// At startup, before anything else: folders and files with the old names take the new ones.
    /// If both exist, nothing moves (and it is logged). Returns what was renamed.
    pub fn migrate_names(&self) -> Vec<PathBuf> {
        let mut done = Vec::new();
        for (old, new) in self.renamed() {
            rename_if_free(&old, &new, &mut done);
        }
        // The name given to a save: `<save>.nom.json` → `<save>.label.json`.
        let saves = self.saves();
        for dir in [saves.clone(), saves.join("deleted")] {
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if let Some(stem) = name.strip_suffix(".nom.json") {
                    rename_if_free(&e.path(), &dir.join(format!("{stem}.label.json")), &mut done);
                }
            }
        }
        done
    }
}

fn rename_if_free(old: &std::path::Path, new: &std::path::Path, done: &mut Vec<PathBuf>) {
    if std::fs::symlink_metadata(old).is_err() {
        return;
    }
    if std::fs::symlink_metadata(new).is_ok() {
        eprintln!("[folders] {} and {} both exist: nothing is renamed", old.display(), new.display());
        return;
    }
    match std::fs::rename(old, new) {
        Ok(()) => done.push(new.to_path_buf()),
        Err(e) => eprintln!("[folders] could not rename {} to {}: {e}", old.display(), new.display()),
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

    #[test]
    fn migrate_old_names() {
        let d = std::env::temp_dir().join(format!("ie-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let mk = |rel: &str| {
            let f = d.join(rel);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, rel).unwrap();
        };
        mk("data/copies/mark-1/1.sav");
        mk("data/copies/rapides/1/ie2-slot1.state");
        mk("data/saves/mark-1.sav");
        mk("data/saves/mark-1.nom.json");
        mk("data/saves/supprimees/mark-2.nom.json");
        mk("data/mods/.supprimes/a/mod.ini");
        mk("local/jeu/ie2.pak");
        mk("local/jeu.version");
        mk("local/cartouche/ie2.nds");
        mk("local/outils/telechargement.zip");
        mk("local/kit.ancien/version.txt");
        // Both exist: nothing moves.
        mk("local/telechargements/a.zip");
        mk("local/downloads/b.zip");

        assert!(!p.migrate_names().is_empty());
        let read = |rel: &str| std::fs::read_to_string(d.join(rel)).ok();
        assert_eq!(read("data/backups/mark-1/1.sav").as_deref(), Some("data/copies/mark-1/1.sav"));
        assert!(d.join("data/backups/states/1/ie2-slot1.state").is_file());
        assert!(d.join("data/saves/mark-1.sav").is_file() && d.join("data/saves/mark-1.label.json").is_file());
        assert!(d.join("data/saves/deleted/mark-2.label.json").is_file());
        assert!(d.join("data/mods/.deleted/a/mod.ini").is_file());
        assert_eq!(read("local/game/ie2.pak").as_deref(), Some("local/jeu/ie2.pak"));
        assert!(d.join("local/game.version").is_file() && d.join("local/cartridge/ie2.nds").is_file());
        assert!(d.join("local/tools/download.zip").is_file() && d.join("local/kit.old/version.txt").is_file());
        for old in ["data/copies", "data/saves/supprimees", "data/saves/mark-1.nom.json", "local/jeu", "local/cartouche", "local/outils", "local/kit.ancien"] {
            assert!(!d.join(old).exists(), "{old}");
        }
        assert!(d.join("local/telechargements/a.zip").is_file() && d.join("local/downloads/b.zip").is_file());
        assert!(!d.join("local/downloads/a.zip").exists());

        // A second time: nothing left to rename (except the folder left duplicated).
        assert!(p.migrate_names().is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
