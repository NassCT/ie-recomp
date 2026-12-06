//! Les réglages propres au launcher, dans `launcher.json` à côté des données du joueur (les
//! réglages du jeu restent dans `ie2.ini`, que le jeu lit). Un fichier abîmé ou absent donne
//! les réglages par défaut ; un réglage inconnu est ignoré.

use crate::backups;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub backups: backups::Settings,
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
    std::fs::write(&tmp, serde_json::to_string_pretty(s).unwrap()).map_err(|e| format!("écriture des réglages impossible : {e}"))?;
    std::fs::rename(&tmp, file(data)).map_err(|e| format!("écriture des réglages impossible : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lire_ecrire() {
        let d = std::env::temp_dir().join(format!("ie-reglages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(load(&d), Settings::default());
        let mut s = Settings::default();
        s.backups.max_mb = 0;
        s.backups.states = true;
        save(&d, &s).unwrap();
        assert_eq!(load(&d), s);
        std::fs::write(file(&d), "{\"backups\":{\"enabled\":false},\"inconnu\":1}").unwrap();
        assert_eq!(load(&d).backups, backups::Settings { enabled: false, ..backups::Settings::default() });
        std::fs::write(file(&d), "pas du json").unwrap();
        assert_eq!(load(&d), Settings::default());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
