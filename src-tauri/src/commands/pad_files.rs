//! The launcher's own choice of a file, for who holds a controller: no controller moves in the system's dialogs.

use super::*;
use std::path::{Path, PathBuf};

/// A folder or a file, as shown.
#[derive(Debug, PartialEq, serde::Serialize)]
pub(crate) struct Entry {
    name: String,
    path: String,
}

#[derive(serde::Serialize)]
pub(crate) struct Listing {
    path: String,
    parent: Option<String>,
    folders: Vec<Entry>,
    files: Vec<Entry>,
    /// Where files are usually: Downloads, Documents, the home folder, the disks and the memory cards. Given with the first folder only.
    places: Vec<Entry>,
}

/// What a folder shows at most.
const MAX: usize = 1000;

fn entry(path: &Path) -> Option<Entry> {
    // A path the interface could not give back as it is cannot be opened from it.
    let text = path.to_str()?;
    Some(Entry { name: path.file_name().and_then(|n| n.to_str()).unwrap_or(text).to_string(), path: text.to_string() })
}

/// The folders and the files of `dir` with one of these endings, by name.
fn inside(dir: &Path, extensions: &[String]) -> std::io::Result<(Vec<Entry>, Vec<Entry>)> {
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for e in std::fs::read_dir(dir)?.flatten() {
        let path = e.path();
        let Some(shown) = entry(&path).filter(|x| !x.name.starts_with(['.', '$'])) else { continue };
        // Through a link too.
        match std::fs::metadata(&path) {
            Ok(m) if m.is_dir() => folders.push(shown),
            Ok(_) if path.extension().and_then(|x| x.to_str()).is_some_and(|x| extensions.iter().any(|w| w.eq_ignore_ascii_case(x))) => files.push(shown),
            _ => {}
        }
    }
    for list in [&mut folders, &mut files] {
        list.sort_by_cached_key(|e| e.name.to_lowercase());
        list.truncate(MAX);
    }
    Ok((folders, files))
}

#[cfg(windows)]
fn disks() -> Vec<PathBuf> {
    ('C'..='Z').map(|c| PathBuf::from(format!("{c}:\\"))).filter(|p| p.is_dir()).collect()
}

/// `/run/media/<user>/<card>` on a Steam Deck and most systems, `/media/<user>/<disk>` on others, `/Volumes/<disk>` on macOS.
#[cfg(not(windows))]
fn disks() -> Vec<PathBuf> {
    let under = |dir: &Path| -> Vec<PathBuf> { std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect() };
    let mut out: Vec<PathBuf> = ["/run/media", "/media"].iter().flat_map(|d| under(Path::new(d))).flat_map(|d| under(&d)).collect();
    if cfg!(target_os = "macos") {
        out.extend(under(Path::new("/Volumes")));
    }
    out.sort();
    out
}

fn places() -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    let known = [dirs::download_dir(), dirs::document_dir(), dirs::desktop_dir(), dirs::home_dir()].into_iter().flatten().filter(|p| p.is_dir());
    for e in known.chain(disks()).filter_map(|p| entry(&p)) {
        if !out.contains(&e) {
            out.push(e);
        }
    }
    out
}

/// What is in `path`, or in the first usual place that opens.
#[tauri::command]
pub(crate) async fn browse_files(path: Option<String>, extensions: Vec<String>) -> Result<Listing, String> {
    blocking(move || {
        // Once: a disk that does not answer would slow each step down.
        let places = if path.is_none() { places() } else { Vec::new() };
        let first = || places.iter().map(|p| PathBuf::from(&p.path)).find(|p| std::fs::read_dir(p).is_ok());
        let dir = path.map(PathBuf::from).or_else(first).unwrap_or_else(|| dirs().data);
        let (folders, files) = inside(&dir, &extensions).map_err(|e| fail("fs.readFailed").with("path", dir.display()).detail(e))?;
        Ok(Listing { path: dir.display().to_string(), parent: dir.parent().and_then(|p| p.to_str()).map(str::to_string), folders, files, places })
    })
    .await
}

/// `name` in `dir`, or `name (2)`... when it is taken.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let name: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let (stem, ext) = name.rsplit_once('.').map_or((name.as_str(), String::new()), |(s, e)| (s, format!(".{e}")));
    std::iter::once(name.clone()).chain((2..).map(|n| format!("{stem} ({n}){ext}"))).map(|n| dir.join(n)).find(|p| !p.exists()).unwrap_or_else(|| dir.join(&name))
}

/// Where a file to keep goes when no folder can be asked for: the Downloads folder.
#[tauri::command]
pub(crate) async fn download_path(name: String) -> Result<String, String> {
    blocking(move || {
        let dir = dirs::download_dir().filter(|p| p.is_dir()).unwrap_or_else(|| dirs().data);
        Ok(free_name(&dir, &name).display().to_string())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_shows_what_can_be_chosen() {
        let d = std::env::temp_dir().join(format!("ie-pad-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for n in ["Jeux", "art", ".cache", "$RECYCLE.BIN"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
        }
        for n in ["b.NDS", "A.nds", "notes.txt", ".c.nds", "nds"] {
            std::fs::write(d.join(n), "x").unwrap();
        }
        let (folders, files) = inside(&d, &["nds".into(), "3ds".into()]).unwrap();
        let names = |l: &[Entry]| l.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&folders), ["art", "Jeux"]);
        assert_eq!(names(&files), ["A.nds", "b.NDS"]);
        assert!(inside(&d, &[]).unwrap().1.is_empty());
        assert!(inside(&d.join("gone"), &[]).is_err());

        assert_eq!(free_name(&d, "c.zip"), d.join("c.zip"));
        assert_eq!(free_name(&d, "A.nds"), d.join("A (2).nds"));
        assert_eq!(free_name(&d, "../a:b.zip"), d.join(".._a_b.zip"));
        assert_eq!(free_name(&d, "nds"), d.join("nds (2)"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
