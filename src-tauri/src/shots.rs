//! The game's screenshots (roadmap 2.3.e-4): the PNGs in the `screenshots/` folder, taken with
//! the screenshot key (F12 by default), and the BMPs put there, like the old Gallery
//! (`launcher/gallery.cpp`). Their name is the date: they are not tied to any save.

use crate::error::fail;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShotFile {
    /// The file name, used as the identifier.
    pub id: String,
    /// The full path, to show it (Tauri's `asset:` protocol).
    pub path: String,
    /// Date of the last change, in milliseconds since 1970.
    pub modified: u64,
}

/// The screenshots of a folder, most recent first.
pub fn list(dir: &Path) -> Vec<ShotFile> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<ShotFile> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("png") || x.eq_ignore_ascii_case("bmp")))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
            Some(ShotFile { id: e.file_name().to_string_lossy().into_owned(), path: e.path().to_string_lossy().into_owned(), modified })
        })
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| b.id.cmp(&a.id)));
    out
}

/// Sets a screenshot aside in `.deleted/` of its folder (nothing is erased for good; the list
/// does not look into folders).
pub fn delete(dir: &Path, id: &str) -> Result<(), String> {
    let from = dir.join(id);
    let is_shot = !id.contains(['/', '\\']) && !id.starts_with('.') && from.is_file() && list(dir).iter().any(|s| s.id == id);
    if !is_shot {
        return Err(fail("shots.notAShot").with("id", id).into());
    }
    let bin = dir.join(".deleted");
    std::fs::create_dir_all(&bin).map_err(|e| fail("fs.createFailed").with("path", bin.display()).detail(e))?;
    let to = (0..).map(|n| if n == 0 { bin.join(id) } else { bin.join(format!("{n}-{id}")) }).find(|p| !p.exists()).unwrap();
    std::fs::rename(&from, &to).map_err(|e| fail("shots.deleteFailed").with("id", id).detail(e).into())
}

/// Opens a folder in the system's file explorer (created if it does not exist yet).
pub fn open_folder(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| fail("fs.createFailed").with("path", dir.display()).detail(e))?;
    let program = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    std::process::Command::new(program).arg(dir).spawn().map(|_| ()).map_err(|e| fail("folders.openFailed").with("path", dir.display()).detail(e).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder() {
        let dir = std::env::temp_dir().join(format!("ie2-shots-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("subfolder.png")).unwrap();
        std::fs::write(dir.join("ie2-20261206-101500.png"), b"x").unwrap();
        std::fs::write(dir.join("old.BMP"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let mut ids: Vec<String> = list(&dir).into_iter().map(|s| s.id).collect();
        ids.sort();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(ids, ["ie2-20261206-101500.png", "old.BMP"]);
    }

    #[test]
    fn delete_sets_aside() {
        let dir = std::env::temp_dir().join(format!("ie2-shots-del-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.png"), b"1").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        delete(&dir, "a.png").unwrap();
        std::fs::write(dir.join("a.png"), b"2").unwrap();
        delete(&dir, "a.png").unwrap();
        assert!(delete(&dir, "notes.txt").is_err());
        assert!(delete(&dir, "../a.png").is_err());
        assert!(delete(&dir, "a.png").is_err());
        assert!(list(&dir).is_empty());
        assert_eq!(std::fs::read_dir(dir.join(".deleted")).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_folder() {
        assert!(list(Path::new("/nowhere/ie2")).is_empty());
    }
}
