//! Les mods (feuille de route 2.3.e-4) : un dossier ou un `.zip` par mod dans `mods/`, décrit par
//! son `mod.ini` (`[mod] name, version, author, description`), comme l'ancien launcher
//! (`launcher/mods.cpp`, format dans `docs/modding/MODS.md` d'ie2-recomp). Les mods activés et
//! leur ordre sont dans `ie2.ini` : `[mods] enabled = a,b.zip` (le nom du dossier ou du .zip).

use crate::game;
use serde::Serialize;
use std::io::Read;
use std::path::Path;

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    /// Le nom du dossier ou du .zip dans `mods/`, qui sert d'identifiant.
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub enabled: bool,
}

/// Clé de tri sans majuscules ni accents (« Écran » avant « Sans »).
fn sort_key(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

fn is_zip(name: &str) -> bool {
    name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".zip")
}

/// Le texte de `mod.ini` : à la racine du dossier, ou dans un .zip (à sa racine ou dans son seul dossier).
fn read_mod_ini(path: &Path, zip: bool) -> Option<String> {
    if !zip {
        return std::fs::read_to_string(path.join("mod.ini")).ok();
    }
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let name = archive
        .file_names()
        .filter(|n| *n == "mod.ini" || (n.ends_with("/mod.ini") && n.matches('/').count() == 1))
        .min_by_key(|n| n.len())?
        .to_string();
    let mut text = String::new();
    archive.by_name(&name).ok()?.read_to_string(&mut text).ok()?;
    Some(text)
}

/// Les mods activés, dans leur ordre (`[mods] enabled` de `ie2.ini`).
pub fn enabled_list(root: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(game::ini(root)).unwrap_or_default();
    game::ini_get(&text, "mods", "enabled")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Les mods de `mods/` : d'abord les activés dans leur ordre, puis les autres par nom.
pub fn list(root: &Path) -> Vec<ModInfo> {
    let enabled = enabled_list(root);
    let Ok(entries) = std::fs::read_dir(root.join("mods")) else { return Vec::new() };
    let mut out: Vec<ModInfo> = entries
        .flatten()
        .filter_map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let zip = is_zip(&id);
            let dir = e.file_type().ok()?.is_dir();
            if (!zip && !dir) || id.contains(',') || id.starts_with('.') {
                return None;
            }
            let text = read_mod_ini(&e.path(), zip)?; // sans mod.ini, ce n'est pas un mod
            let get = |k: &str| game::ini_get(&text, "mod", k).unwrap_or_default();
            let name = Some(get("name")).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
            Some(ModInfo { enabled: enabled.contains(&id), name, version: get("version"), author: get("author"), description: get("description"), id })
        })
        .collect();
    out.sort_by_key(|m| (enabled.iter().position(|e| *e == m.id).unwrap_or(usize::MAX), sort_key(&m.name)));
    out
}

/// Active ou désactive un mod : la liste de `ie2.ini` est réécrite (un mod activé va à la fin).
pub fn set_enabled(root: &Path, id: &str, on: bool) -> Result<(), String> {
    if !list(root).iter().any(|m| m.id == id) {
        return Err(format!("« {id} » n'est pas un mod du dossier mods/"));
    }
    let mut enabled = enabled_list(root);
    enabled.retain(|e| e != id);
    if on {
        enabled.push(id.to_string());
    }
    let path = game::ini(root);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::write(&path, game::ini_set(&text, "mods", "enabled", &enabled.join(","))).map_err(|e| format!("écriture de {} impossible : {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn root(name: &str) -> std::path::PathBuf {
        let r = std::env::temp_dir().join(format!("ie2-mods-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(r.join("mods")).unwrap();
        r
    }

    fn folder_mod(root: &Path, id: &str, ini: &str) {
        std::fs::create_dir_all(root.join("mods").join(id)).unwrap();
        std::fs::write(root.join("mods").join(id).join("mod.ini"), ini).unwrap();
    }

    fn zip_mod(root: &Path, id: &str, inner: &str, ini: &str) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(root.join("mods").join(id)).unwrap());
        z.start_file(inner, zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(ini.as_bytes()).unwrap();
        z.finish().unwrap();
    }

    #[test]
    fn lister() {
        let r = root("lister");
        folder_mod(&r, "ecran-large", "[mod]\nname = Écran large\nversion = 1.2\nauthor = Communauté\ndescription = Plus de terrain.\n");
        zip_mod(&r, "police-hd.zip", "police-hd/mod.ini", "[mod]\nname = Police HD\nversion = 0.4\n");
        folder_mod(&r, "sans-nom", "[mod]\nversion = 1\n");
        std::fs::create_dir_all(r.join("mods").join("pas-un-mod")).unwrap();
        std::fs::write(r.join("ie2.ini"), "[mods]\nenabled = police-hd.zip, absent\n").unwrap();
        let l = list(&r);
        std::fs::remove_dir_all(&r).unwrap();
        let ids: Vec<&str> = l.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["police-hd.zip", "ecran-large", "sans-nom"]);
        assert!(l[0].enabled && !l[1].enabled);
        assert_eq!((l[0].name.as_str(), l[0].version.as_str()), ("Police HD", "0.4"));
        assert_eq!((l[1].author.as_str(), l[1].description.as_str()), ("Communauté", "Plus de terrain."));
        assert_eq!(l[2].name, "sans-nom");
    }

    #[test]
    fn activer_et_desactiver() {
        let r = root("activer");
        folder_mod(&r, "a", "[mod]\nname = A\n");
        zip_mod(&r, "b.zip", "mod.ini", "[mod]\nname = B\n");
        std::fs::write(r.join("ie2.ini"), "[game]\nsave = x.sav\n\n[mods]\nenabled =\n").unwrap();
        set_enabled(&r, "b.zip", true).unwrap();
        set_enabled(&r, "a", true).unwrap();
        assert_eq!(enabled_list(&r), ["b.zip", "a"]);
        set_enabled(&r, "b.zip", false).unwrap();
        assert_eq!(enabled_list(&r), ["a"]);
        assert!(set_enabled(&r, "inconnu", true).is_err());
        let ini = std::fs::read_to_string(r.join("ie2.ini")).unwrap();
        std::fs::remove_dir_all(&r).unwrap();
        assert!(ini.contains("save = x.sav"));
    }
}
