//! Où le launcher range les choses (fiche de décision 0005) : les données du joueur à part du
//! launcher, pour qu'une réinstallation, même des mois plus tard, n'en perde rien.
//!
//! | Quoi                                            | Windows                  | Linux                        | macOS                                  |
//! |-------------------------------------------------|--------------------------|------------------------------|----------------------------------------|
//! | réglages, sauvegardes, mods, copies de sécurité | `%APPDATA%\IE Recomp`     | `~/.local/share/ie-recomp`    | `~/Library/Application Support/IE Recomp` |
//! | captures                                        | `Images\IE Recomp`        | `~/Images/IE Recomp`          | `~/Pictures/IE Recomp`                 |
//! | cartouche copiée, jeu préparé                   | `%LOCALAPPDATA%\IE Recomp`| `~/.local/share/ie-recomp`    | `~/Library/Application Support/IE Recomp` |
//!
//! `IE_RECOMP_DIR` met tout dans un seul dossier (développement et tests).

use std::path::PathBuf;

/// Le nom des dossiers : la convention de chaque système.
const NAME: &str = if cfg!(target_os = "linux") { "ie-recomp" } else { "IE Recomp" };

#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    /// Réglages (`ie2.ini`), `saves/`, `mods/`, `savestates/`, `logs/`, `backups/`.
    pub data: PathBuf,
    /// Les captures d'écran.
    pub shots: PathBuf,
    /// La copie de la cartouche (`cartridge/`) et le jeu préparé (`game/`).
    pub local: PathBuf,
    /// Tout dans un seul dossier (`IE_RECOMP_DIR`) : le jeu est à sa racine.
    pub single: bool,
}

impl Paths {
    /// Tout dans un seul dossier, comme l'ancien launcher (développement, tests).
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

    /// Le dossier du jeu préparé : l'exécutable, le .pak, les succès.
    pub fn game(&self) -> PathBuf {
        if self.single { self.local.clone() } else { self.local.join("game") }
    }

    pub fn cartridge(&self) -> PathBuf {
        self.local.join("cartridge")
    }

    /// Les copies de sécurité (backups.rs).
    pub fn backups(&self) -> PathBuf {
        self.data.join("backups")
    }

    /// Les fichiers téléchargés par les mises à jour (updates.rs).
    pub fn downloads(&self) -> PathBuf {
        self.local.join("downloads")
    }

    /// Les anciens noms (en français) des dossiers et fichiers du launcher, et les nouveaux, dans
    /// l'ordre où les renommer (un dossier avant ce qu'il contient). Pas les noms que le jeu lit
    /// (`saves/`, `mods/`, `ie2.ini`…), qui n'ont pas changé.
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

    /// Au lancement, avant tout le reste : les dossiers et fichiers aux anciens noms prennent les
    /// nouveaux. Si les deux existent, rien ne bouge (et c'est noté). Renvoie ce qui a été renommé.
    pub fn migrate_names(&self) -> Vec<PathBuf> {
        let mut done = Vec::new();
        for (old, new) in self.renamed() {
            rename_if_free(&old, &new, &mut done);
        }
        // Le nom donné à une sauvegarde : `<sauvegarde>.nom.json` → `<sauvegarde>.label.json`.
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
        eprintln!("[dossiers] {} et {} existent tous les deux : rien n'est renommé", old.display(), new.display());
        return;
    }
    match std::fs::rename(old, new) {
        Ok(()) => done.push(new.to_path_buf()),
        Err(e) => eprintln!("[dossiers] impossible de renommer {} en {} : {e}", old.display(), new.display()),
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
        // Les deux existent : rien ne bouge.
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

        // Une deuxième fois : plus rien à renommer (sauf le dossier resté en double).
        assert!(p.migrate_names().is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
