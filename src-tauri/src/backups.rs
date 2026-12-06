//! Copies de sécurité (fiche de décision 0005) : avant chaque partie, une copie de la sauvegarde
//! choisie dans `copies/<sauvegarde>/<date>.sav`, avec ses succès. La place est limitée (50 Mo
//! à 1 Go, ou illimitée) : les plus vieilles copies partent d'abord, mais les 3 dernières de
//! chaque sauvegarde restent toujours. En option, les sauvegardes rapides (≈ 6 Mo chacune) dans
//! `copies/rapides/<date>/`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Les copies qu'on garde toujours, quelle que soit la place.
pub const KEEP: usize = 3;
pub const STATES: &str = "rapides";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    /// Place maximale en Mo ; 0 = illimitée.
    pub max_mb: u64,
    /// Copier aussi les sauvegardes rapides.
    pub states: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: true, max_mb: 100, states: false }
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Copy {
    /// `<sauvegarde>/<date>.sav`, relatif à `copies/`.
    pub id: String,
    /// La sauvegarde d'origine (`mark-1.sav`).
    pub save: String,
    /// Date de la copie, en millisecondes depuis 1970.
    pub taken: u64,
    pub size: u64,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub bytes: u64,
    pub copies: usize,
    pub max_mb: u64,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Le nom d'une copie : sa date, triable (« 1765000000000 »), unique dans le dossier.
fn stamp_name(dir: &Path, ext: &str) -> String {
    let mut t = now_ms();
    loop {
        let name = format!("{t}{ext}");
        if !dir.join(&name).exists() {
            return name;
        }
        t += 1;
    }
}

fn size_of(path: &Path) -> u64 {
    if path.is_dir() {
        std::fs::read_dir(path).map(|r| r.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0)
    } else {
        path.metadata().map(|m| m.len()).unwrap_or(0)
    }
}

/// Copie la sauvegarde avant une partie. Rien si elle n'a pas changé depuis la dernière copie.
/// Renvoie le nom de la copie faite.
pub fn backup_save(copies: &Path, saves: &Path, save: &str) -> Result<Option<String>, String> {
    let from = saves.join(save);
    let Ok(data) = std::fs::read(&from) else { return Ok(None) }; // nouvelle partie : rien à copier
    let stem = Path::new(save).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = copies.join(&stem);
    if let Some(last) = list_of(&dir, save).last() {
        if std::fs::read(copies.join(&last.id)).ok().as_deref() == Some(&data[..]) {
            return Ok(None);
        }
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("création de {} impossible : {e}", dir.display()))?;
    let name = stamp_name(&dir, ".sav");
    std::fs::write(dir.join(&name), &data).map_err(|e| format!("copie de sécurité impossible : {e}"))?;
    let ach = from.with_extension("achievements.json");
    if ach.is_file() {
        let _ = std::fs::copy(&ach, dir.join(&name).with_extension("achievements.json"));
    }
    Ok(Some(format!("{stem}/{name}")))
}

/// Copie les sauvegardes rapides qui ont changé depuis la dernière copie.
pub fn backup_states(copies: &Path, states: &Path) -> Result<bool, String> {
    let Ok(entries) = std::fs::read_dir(states) else { return Ok(false) };
    let base = copies.join(STATES);
    let last = std::fs::read_dir(&base).ok().and_then(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).max());
    let changed: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "state"))
        .filter(|p| match &last {
            Some(l) => std::fs::read(l.join(p.file_name().unwrap())).ok() != std::fs::read(p).ok(),
            None => true,
        })
        .collect();
    if changed.is_empty() {
        return Ok(false);
    }
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let dir = base.join(stamp_name(&base, ""));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for p in changed {
        std::fs::copy(&p, dir.join(p.file_name().unwrap())).map_err(|e| format!("copie de sécurité impossible : {e}"))?;
    }
    Ok(true)
}

fn list_of(dir: &Path, save: &str) -> Vec<Copy> {
    let stem = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out: Vec<Copy> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let taken = name.strip_suffix(".sav")?.parse().ok()?;
                    let size = size_of(&e.path()) + size_of(&e.path().with_extension("achievements.json"));
                    Some(Copy { id: format!("{stem}/{name}"), save: save.to_string(), taken, size })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|c| c.taken);
    out
}

/// Les copies d'une sauvegarde, la plus récente d'abord.
pub fn list(copies: &Path, save: &str) -> Vec<Copy> {
    let stem = Path::new(save).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut l = list_of(&copies.join(stem), save);
    l.reverse();
    l
}

pub fn usage(copies: &Path, settings: &Settings) -> Usage {
    let copies_n = std::fs::read_dir(copies)
        .map(|r| r.flatten().map(|e| std::fs::read_dir(e.path()).map(|d| d.flatten().filter(|f| !f.file_name().to_string_lossy().ends_with(".json")).count()).unwrap_or(0)).sum())
        .unwrap_or(0);
    Usage { bytes: size_of(copies), copies: copies_n, max_mb: settings.max_mb }
}

/// Retire les plus vieilles copies tant que la place dépasse la limite ; garde les KEEP dernières
/// de chaque sauvegarde (les sauvegardes rapides n'ont pas cette garantie). Renvoie le nombre retiré.
pub fn recycle(copies: &Path, settings: &Settings) -> usize {
    if settings.max_mb == 0 {
        return 0;
    }
    let max = settings.max_mb * 1024 * 1024;
    let mut total = size_of(copies);
    // (date, chemin, taille) des copies qu'on peut retirer.
    let mut removable: Vec<(u64, PathBuf, u64)> = Vec::new();
    for e in std::fs::read_dir(copies).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == STATES {
            for s in std::fs::read_dir(e.path()).into_iter().flatten().flatten() {
                if let Ok(t) = s.file_name().to_string_lossy().parse::<u64>() {
                    removable.push((t, s.path(), size_of(&s.path())));
                }
            }
        } else {
            let l = list_of(&e.path(), "");
            let n = l.len().saturating_sub(KEEP);
            for c in l.into_iter().take(n) {
                removable.push((c.taken, copies.join(&c.id), c.size));
            }
        }
    }
    removable.sort_by_key(|r| r.0);
    let mut removed = 0;
    for (_, path, size) in removable {
        if total <= max {
            break;
        }
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else {
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(path.with_extension("achievements.json"));
        }
        total = total.saturating_sub(size);
        removed += 1;
    }
    removed
}

/// Remet une copie à la place de la sauvegarde. La sauvegarde actuelle est d'abord copiée,
/// pour pouvoir revenir en arrière.
pub fn restore(copies: &Path, saves: &Path, id: &str) -> Result<String, String> {
    let (stem, name) = id.split_once('/').ok_or("copie inconnue")?;
    if stem.is_empty() || stem.contains(['\\', '.']) || name.contains(['/', '\\']) || name.contains("..") || stem == STATES {
        return Err(format!("« {id} » n'est pas une copie de sécurité"));
    }
    let from = copies.join(stem).join(name);
    if !from.is_file() {
        return Err(format!("« {id} » n'est pas une copie de sécurité"));
    }
    let save = format!("{stem}.sav");
    backup_save(copies, saves, &save)?;
    std::fs::create_dir_all(saves).map_err(|e| e.to_string())?;
    std::fs::copy(&from, saves.join(&save)).map_err(|e| format!("impossible de remettre la copie : {e}"))?;
    let ach = from.with_extension("achievements.json");
    if ach.is_file() {
        let _ = std::fs::copy(&ach, saves.join(&save).with_extension("achievements.json"));
    }
    Ok(save)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ie-copies-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("saves")).unwrap();
        d
    }

    #[test]
    fn copier_recycler_remettre() {
        let d = dir("base");
        let (saves, copies) = (d.join("saves"), d.join("copies"));
        std::fs::write(saves.join("mark-1.sav"), vec![1u8; 300 * 1024]).unwrap();
        std::fs::write(saves.join("mark-1.achievements.json"), b"{}").unwrap();

        // Pas de copie pour une sauvegarde qui n'existe pas, ni deux fois la même.
        assert_eq!(backup_save(&copies, &saves, "rien.sav").unwrap(), None);
        assert!(backup_save(&copies, &saves, "mark-1.sav").unwrap().is_some());
        assert_eq!(backup_save(&copies, &saves, "mark-1.sav").unwrap(), None);

        // Six versions différentes de 300 Kio.
        for i in 2..=6u8 {
            std::fs::write(saves.join("mark-1.sav"), vec![i; 300 * 1024]).unwrap();
            backup_save(&copies, &saves, "mark-1.sav").unwrap();
        }
        assert_eq!(list(&copies, "mark-1.sav").len(), 6);
        assert_eq!(usage(&copies, &Settings::default()).copies, 6);

        // Illimité : rien ne part. 1 Mo : il ne reste que les 3 dernières (garanties).
        assert_eq!(recycle(&copies, &Settings { max_mb: 0, ..Settings::default() }), 0);
        assert_eq!(recycle(&copies, &Settings { max_mb: 1, ..Settings::default() }), 3);
        let left = list(&copies, "mark-1.sav");
        assert_eq!(left.len(), 3);
        assert_eq!(std::fs::read(copies.join(&left[0].id)).unwrap()[0], 6); // la plus récente d'abord

        // Remettre la plus vieille restante (version 4) : la version actuelle (6) est déjà copiée.
        let oldest = &left[2].id;
        assert_eq!(restore(&copies, &saves, oldest).unwrap(), "mark-1.sav");
        assert_eq!(std::fs::read(saves.join("mark-1.sav")).unwrap()[0], 4);
        assert!(restore(&copies, &saves, "../saves/mark-1.sav").is_err());
        assert!(restore(&copies, &saves, "rapides/1").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn sauvegardes_rapides() {
        let d = dir("rapides");
        let (states, copies) = (d.join("savestates"), d.join("copies"));
        assert!(!backup_states(&copies, &states).unwrap());
        std::fs::create_dir_all(&states).unwrap();
        std::fs::write(states.join("ie2-slot1.state"), b"a").unwrap();
        assert!(backup_states(&copies, &states).unwrap());
        assert!(!backup_states(&copies, &states).unwrap()); // rien n'a changé
        std::fs::write(states.join("ie2-slot1.state"), b"b").unwrap();
        assert!(backup_states(&copies, &states).unwrap());
        assert_eq!(std::fs::read_dir(copies.join(STATES)).unwrap().count(), 2);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
