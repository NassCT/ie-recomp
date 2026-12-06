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
    /// Réglages (`ie2.ini`), `saves/`, `mods/`, `savestates/`, `logs/`, `copies/`.
    pub data: PathBuf,
    /// Les captures d'écran.
    pub shots: PathBuf,
    /// La copie de la cartouche (`cartouche/`) et le jeu préparé (`jeu/`).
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
        if self.single { self.local.clone() } else { self.local.join("jeu") }
    }

    pub fn cartridge(&self) -> PathBuf {
        self.local.join("cartouche")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_seul_dossier() {
        let p = Paths::single(PathBuf::from("/tmp/x"));
        assert_eq!(p.saves(), PathBuf::from("/tmp/x/saves"));
        assert_eq!(p.shots, PathBuf::from("/tmp/x/screenshots"));
        assert_eq!(p.game(), PathBuf::from("/tmp/x"));
        assert_eq!(p.cartridge(), PathBuf::from("/tmp/x/cartouche"));
    }

    #[test]
    fn dossiers_du_systeme() {
        if std::env::var_os("IE_RECOMP_DIR").is_some() {
            return;
        }
        let p = Paths::system();
        assert!(p.data.ends_with(NAME) && p.local.ends_with(NAME));
        assert!(p.game().ends_with("jeu") && !p.single);
    }
}
