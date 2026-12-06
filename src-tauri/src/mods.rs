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

// ---------- installer et désinstaller : mêmes règles que l'ancien launcher (launcher/mods.cpp) ----------
// Installer copie le dossier ou le .zip dans mods/ (l'original n'est pas touché). Il faut un mod.ini,
// et son `game` (s'il est donné) doit être celui d'IE2 Tempête de Feu (BEEF). Les autres copies du
// même mod (même nom dans mod.ini, version pas plus récente) lui laissent leur place dans la liste.
// Désinstaller met le mod de côté dans mods/.supprimes/ (rien n'est effacé pour de bon).

pub const GAME_CODE: &str = "BEEF";

/// Un nom de dossier sans caractère interdit ni virgule (la liste des mods est séparée par des virgules).
fn folder_name(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if ",/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
    // « 5421 - Nom » : le numéro d'une liste de sorties ne dit rien.
    if let Some(i) = out.find(|c: char| !c.is_ascii_digit()) {
        if i > 0 && out[i..].starts_with(" - ") {
            out = out[i + 3..].to_string();
        }
    }
    out.chars().take(96).collect::<String>().trim().to_string()
}

/// a est une version plus récente que b (« 1.10 » > « 1.9 »).
fn newer_version(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split('.').map(String::from).collect::<Vec<_>>();
    let (pa, pb) = (parts(a), parts(b));
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).map_or("0", |s| s.as_str());
        let y = pb.get(i).map_or("0", |s| s.as_str());
        match (x.parse::<u64>(), y.parse::<u64>()) {
            (Ok(m), Ok(n)) if m != n => return m > n,
            (Ok(_), Ok(_)) => {}
            _ if x != y => return x > y,
            _ => {}
        }
    }
    false
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
        }
    }
    Ok(())
}

fn set_aside(mods: &Path, id: &str) -> Result<(), String> {
    let bin = mods.join(".supprimes");
    std::fs::create_dir_all(&bin).map_err(|e| e.to_string())?;
    let name = (0..).map(|n| if n == 0 { id.to_string() } else { format!("{n}-{id}") }).find(|f| !bin.join(f).exists()).unwrap();
    std::fs::rename(mods.join(id), bin.join(name)).map_err(|e| format!("impossible de retirer {id} : {e}"))
}

fn write_enabled(root: &Path, list: &[String]) -> Result<(), String> {
    let path = game::ini(root);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    std::fs::write(&path, game::ini_set(&text, "mods", "enabled", &list.join(","))).map_err(|e| format!("écriture de {} impossible : {e}", path.display()))
}

/// Ce que l'installation a fait, pour le message à l'écran.
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installed {
    pub id: String,
    pub name: String,
    /// Une version du même mod était déjà là : elle est remplacée.
    pub replaced: bool,
}

pub fn install(root: &Path, from: &Path) -> Result<Installed, String> {
    let file = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = from.is_dir();
    if !dir && !is_zip(&file) {
        return Err("un mod est un dossier ou un .zip".into());
    }
    let text = read_mod_ini(from, !dir).ok_or_else(|| format!("{file} n'est pas un mod : il n'a pas de mod.ini"))?;
    let game = game::ini_get(&text, "mod", "game").unwrap_or_default();
    if !game.is_empty() && game != GAME_CODE {
        return Err(format!("ce mod est pour un autre jeu ({game})"));
    }
    let id = if dir {
        folder_name(&file)
    } else {
        format!("{}.zip", folder_name(from.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default().as_ref()))
    };
    let mods = root.join("mods");
    let target = mods.join(&id);
    if target.exists() && std::fs::canonicalize(&target).ok() == std::fs::canonicalize(from).ok() {
        return Err(format!("{id} est déjà dans le dossier mods"));
    }
    std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    let tmp = mods.join(".copie");
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::remove_file(&tmp);
    let copied = if dir { copy_dir(from, &tmp) } else { std::fs::copy(from, &tmp).map(|_| ()) };
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&tmp);
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("copie du mod impossible : {e}"));
    }
    let mut replaced = target.exists();
    if replaced {
        set_aside(&mods, &id)?;
    }
    std::fs::rename(&tmp, &target).map_err(|e| format!("copie du mod impossible : {e}"))?;

    // Les autres copies du même mod lui laissent leur place.
    let all = list(root);
    let added = all.iter().find(|m| m.id == id).ok_or("le mod copié est illisible")?;
    let (name, version) = (added.name.clone(), added.version.clone());
    let mut enabled = enabled_list(root);
    for old in all.iter().filter(|m| m.id != id && m.name == name && !newer_version(&m.version, &version)) {
        set_aside(&mods, &old.id)?;
        replaced = true;
        if let Some(i) = enabled.iter().position(|e| *e == old.id) {
            if enabled.contains(&id) {
                enabled.remove(i);
            } else {
                enabled[i] = id.clone();
            }
        }
    }
    write_enabled(root, &enabled)?;
    Ok(Installed { id, name, replaced })
}

pub fn uninstall(root: &Path, id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains(['/', '\\']) || id.contains("..") || id.starts_with('.') || !root.join("mods").join(id).exists() {
        return Err(format!("« {id} » n'est pas un mod du dossier mods/"));
    }
    set_aside(&root.join("mods"), id)?;
    let mut enabled = enabled_list(root);
    enabled.retain(|e| e != id);
    write_enabled(root, &enabled)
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

    #[test]
    fn versions_et_noms() {
        assert!(newer_version("1.10", "1.9"));
        assert!(!newer_version("1.0", "1"));
        assert!(newer_version("2.0b", "2.0a"));
        assert_eq!(folder_name("5421 - Mon mod, v2"), "Mon mod- v2");
    }

    #[test]
    fn installer_remplacer_desinstaller() {
        let r = root("installer");
        let src = r.join("source");
        std::fs::create_dir_all(src.join("ecran-large").join("files")).unwrap();
        std::fs::write(src.join("ecran-large").join("mod.ini"), "[mod]\nname = Écran large\nversion = 1.0\ngame = BEEF\n").unwrap();
        std::fs::write(src.join("ecran-large").join("files").join("a.bin"), b"x").unwrap();
        std::fs::create_dir_all(src.join("pas-un-mod")).unwrap();
        std::fs::create_dir_all(src.join("ie3")).unwrap();
        std::fs::write(src.join("ie3").join("mod.ini"), "[mod]\nname = IE3\ngame = BOEJ\n").unwrap();
        let mut z = zip::ZipWriter::new(std::fs::File::create(src.join("mod-ecran-large-1.1.zip")).unwrap());
        z.start_file("mod.ini", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"[mod]\nname = \xc3\x89cran large\nversion = 1.1\n").unwrap();
        z.finish().unwrap();

        let a = install(&r, &src.join("ecran-large")).unwrap();
        assert_eq!((a.id.as_str(), a.replaced), ("ecran-large", false));
        assert!(r.join("mods/ecran-large/files/a.bin").is_file());
        assert!(src.join("ecran-large/mod.ini").is_file()); // l'original reste
        assert!(install(&r, &src.join("pas-un-mod")).unwrap_err().contains("mod.ini"));
        assert!(install(&r, &src.join("ie3")).unwrap_err().contains("autre jeu"));

        // La version 1.1 en .zip prend la place de la 1.0, activée.
        set_enabled(&r, "ecran-large", true).unwrap();
        let b = install(&r, &src.join("mod-ecran-large-1.1.zip")).unwrap();
        assert_eq!((b.id.as_str(), b.replaced), ("mod-ecran-large-1.1.zip", true));
        assert_eq!(enabled_list(&r), ["mod-ecran-large-1.1.zip"]);
        assert_eq!(list(&r).len(), 1);

        uninstall(&r, "mod-ecran-large-1.1.zip").unwrap();
        assert!(list(&r).is_empty() && enabled_list(&r).is_empty());
        assert!(uninstall(&r, ".supprimes").is_err());
        let kept = std::fs::read_dir(r.join("mods/.supprimes")).unwrap().count();
        std::fs::remove_dir_all(&r).unwrap();
        assert_eq!(kept, 2);
    }
}
