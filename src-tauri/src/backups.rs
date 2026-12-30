//! Safety copies (decision record 0005): before each game, a copy of the chosen save in
//! `backups/<save>/<date>.sav`, with its achievements. The space is limited (50 MB to 1 GB, or
//! unlimited): the oldest copies go first, but the last 3 of each save always stay. The quick
//! saves (≈ 6 MB each) are copied too, in `backups/states/<date>/`.

use crate::error::fail;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The copies always kept, whatever the space.
pub const KEEP: usize = 3;
pub const STATES: &str = "states";

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub enabled: bool,
    /// Maximum space in MB; 0 = unlimited.
    pub max_mb: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { enabled: true, max_mb: 250 }
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Copy {
    /// `<save>/<date>.sav`, relative to `backups/`.
    pub id: String,
    /// The original save (`mark-1.sav`).
    pub save: String,
    /// Date of the copy, in milliseconds since 1970.
    pub taken: u64,
    pub size: u64,
    /// A recovery archive contains exact originals and must not be rotated.
    pub protected: bool,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub bytes: u64,
    pub copies: usize,
    pub max_mb: u64,
    pub protected_copies: usize,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The name of a copy: its date, sortable ("1765000000000"), unique in the folder.
fn stamp_name(dir: &Path, ext: &str) -> String {
    let mut t = now_ms();
    loop {
        let name = format!("{t}{ext}");
        let path = dir.join(&name);
        if !path.exists() && ["achievements.json", "label.json", "marks.json", "bundle.json", "retained"].iter().all(|ext| !path.with_extension(ext).exists()) {
            return name;
        }
        t += 1;
    }
}

fn size_of(path: &Path) -> u64 {
    match path.symlink_metadata() {
        Ok(m) if m.file_type().is_dir() => std::fs::read_dir(path).map(|r| r.flatten().map(|e| size_of(&e.path())).fold(0u64, u64::saturating_add)).unwrap_or(0),
        Ok(m) if m.file_type().is_file() => m.len(),
        _ => 0, // links and special files are never traversed
    }
}

/// The `.retained` sibling contains original files moved during an explicit
/// cloud/backup application, not disposable backup duplicates. Any unknown
/// or inaccessible retained sibling is also protected (fail closed).
fn has_recovery_archive(copy: &Path) -> bool {
    !copy.with_extension("retained").symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
}

const BUNDLE_MARKER: &[u8] = b"ie-recomp-backup-bundle-v1";
const FILE_SIDECARS: [&str; 3] = ["achievements.json", "label.json", "marks.json"];
const FOLDER_SIDECARS: [&str; 2] = ["label.json", "marks.json"];

fn optional_regular(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    match path.symlink_metadata() {
        Ok(m) if m.file_type().is_file() => std::fs::read(path).map(Some),
        Ok(_) => Err(std::io::Error::other("backup sidecar is not a regular file")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn sibling_snapshot<'a>(from: &Path, extensions: &[&'a str]) -> std::io::Result<Vec<(&'a str, Option<Vec<u8>>)>> {
    extensions.iter().map(|&ext| optional_regular(&from.with_extension(ext)).map(|b| (ext, b))).collect()
}

fn siblings_match(copy: &Path, sidecars: &[(&str, Option<Vec<u8>>)]) -> bool {
    sidecars.iter().all(|(ext, bytes)| optional_regular(&copy.with_extension(ext)).is_ok_and(|found| found == *bytes))
}

pub(crate) fn complete_bundle_backup(copy: &Path) -> bool {
    optional_regular(&copy.with_extension("bundle.json")).is_ok_and(|b| b.as_deref() == Some(BUNDLE_MARKER))
}

fn write_bundle_siblings(copy: &Path, sidecars: &[(&str, Option<Vec<u8>>)]) -> std::io::Result<()> {
    for (ext, bytes) in sidecars {
        if let Some(bytes) = bytes { crate::paths::write_whole(&copy.with_extension(ext), bytes)?; }
    }
    crate::paths::write_whole(&copy.with_extension("bundle.json"), BUNDLE_MARKER)
}

fn clean_unfinished_siblings(copy: &Path, extensions: &[&str]) {
    // These are only files created for a new, uncommitted backup timestamp.
    for ext in extensions.iter().copied().chain(std::iter::once("bundle.json")) { let _ = std::fs::remove_file(copy.with_extension(ext)); }
}

/// Move an active sidecar out of the selected save only if an exact complete
/// safety copy of that file exists. Keep the original file beside the backup;
/// never delete it or follow symlinks. The returned path can be used to undo
/// a partially applied operation.
pub(crate) fn retain_verified_sidecar(active: &Path, backup_file: &Path, anchor: &Path) -> Result<Option<PathBuf>, String> {
    let Some(bytes) = optional_regular(active).map_err(|e| fail("backups.copyFailed").detail(e))? else { return Ok(None); };
    if !complete_bundle_backup(anchor) || !optional_regular(backup_file).is_ok_and(|b| b.as_deref() == Some(bytes.as_slice())) {
        return Err(fail("backups.copyFailed").detail("unverified sidecar backup").into());
    }
    let retained = anchor.with_extension("retained");
    std::fs::create_dir_all(&retained).map_err(|e| fail("backups.copyFailed").detail(e))?;
    if !retained.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()) { return Err(fail("backups.copyFailed").detail("invalid retained sidecar folder").into()); }
    let name = active.file_name().ok_or_else(|| fail("backups.copyFailed").detail("sidecar name missing"))?.to_string_lossy();
    let destination = (0..10000).map(|n| retained.join(format!("{n}-{name}"))).find(|p| p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)).ok_or_else(|| fail("backups.copyFailed").detail("no free retained filename"))?;
    std::fs::rename(active, &destination).map_err(|e| fail("backups.copyFailed").detail(e))?;
    Ok(Some(destination))
}

/// Copies the save before a game. Nothing if it has not changed since the last copy.
/// Returns the name of the copy made.
pub fn backup_save(root: &Path, saves: &Path, save: &str) -> Result<Option<String>, String> {
    if !crate::saves::valid_name(save) {
        return Err(fail("saves.notASave").with("id", save).into());
    }
    let from = saves.join(save);
    match from.symlink_metadata() {
        Ok(m) if m.file_type().is_file() => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        _ => return Err(fail("backups.copyFailed").detail("save is not a regular file").into()),
    }
    let data = std::fs::read(&from).map_err(|e| fail("backups.copyFailed").detail(e))?;
    let sidecars = sibling_snapshot(&from, &FILE_SIDECARS).map_err(|e| fail("backups.copyFailed").detail(e))?;
    let stem = Path::new(save).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = root.join(&stem);
    if let Some(last) = list_of(&dir, save).last() {
        let copy = root.join(&last.id);
        if complete_bundle_backup(&copy) && std::fs::read(&copy).ok().as_deref() == Some(&data[..]) && siblings_match(&copy, &sidecars) {
            return Ok(None);
        }
    }
    std::fs::create_dir_all(&dir).map_err(|e| fail("fs.createFailed").with("path", dir.display()).detail(e))?;
    let name = stamp_name(&dir, ".sav");
    let copy = dir.join(&name);
    // The .sav appears only after every sidecar has been safely copied.
    if let Err(e) = write_bundle_siblings(&copy, &sidecars).and_then(|()| crate::paths::write_whole(&copy, &data)) {
        clean_unfinished_siblings(&copy, &FILE_SIDECARS);
        return Err(fail("backups.copyFailed").detail(e).into());
    }
    Ok(Some(format!("{stem}/{name}")))
}

fn dir_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let cur = if rel.as_os_str().is_empty() { root.to_path_buf() } else { root.join(&rel) };
        let Ok(entries) = std::fs::read_dir(&cur) else { continue };
        for e in entries.flatten() {
            let child_rel = rel.join(e.file_name());
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(child_rel);
            } else if ft.is_file() {
                out.push(child_rel);
            }
        }
    }
    out.sort();
    out
}

fn same_dir_contents(a: &Path, b: &Path) -> bool {
    let (fa, fb) = (dir_files(a), dir_files(b));
    if fa != fb {
        return false;
    }
    fa.iter().all(|rel| matches!((std::fs::read(a.join(rel)), std::fs::read(b.join(rel))), (Ok(x), Ok(y)) if x == y))
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for rel in dir_files(from) {
        let dst = to.join(&rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from.join(&rel), &dst)?;
    }
    Ok(())
}

/// Copies a 3DS save folder (`<saves>/<stem>/`) into `backups/<stem>/<timestamp>/` before playing.
/// Does nothing when the folder is absent, empty, or identical to the latest copy.
pub fn backup_dir(root: &Path, saves: &Path, stem: &str) -> Result<Option<String>, String> {
    let from = saves.join(stem);
    match from.symlink_metadata() {
        Ok(m) if m.file_type().is_dir() => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        _ => return Err(fail("backups.copyFailed").detail("save folder is not a regular directory").into()),
    }
    if dir_files(&from).is_empty() { return Ok(None); }
    let sidecars = sibling_snapshot(&from, &FOLDER_SIDECARS).map_err(|e| fail("backups.copyFailed").detail(e))?;
    let dir = root.join(stem);
    if let Some(last) = list_of(&dir, stem).last() {
        let last_path = root.join(&last.id);
        if last_path.is_dir() && complete_bundle_backup(&last_path) && same_dir_contents(&from, &last_path) && siblings_match(&last_path, &sidecars) {
            return Ok(None);
        }
    }
    std::fs::create_dir_all(&dir).map_err(|e| fail("fs.createFailed").with("path", dir.display()).detail(e))?;
    let name = stamp_name(&dir, "");
    let tmp = dir.join(format!(".tmp-{name}"));
    let dst = dir.join(&name);
    if let Err(e) = copy_tree(&from, &tmp).and_then(|()| write_bundle_siblings(&dst, &sidecars)).and_then(|()| std::fs::rename(&tmp, &dst)) {
        let _ = std::fs::remove_dir_all(&tmp);
        clean_unfinished_siblings(&dst, &FOLDER_SIDECARS);
        return Err(fail("backups.copyFailed").detail(e).into());
    }
    Ok(Some(format!("{stem}/{name}")))
}

/// The quick saves under `states`: `ie2-slotN.state`, and those of each set of mods in its
/// own folder (`mods-<fingerprint>/ie2-slotN.state`), as paths relative to `states`.
fn state_files(states: &Path) -> Vec<PathBuf> {
    let is_state = |p: &Path| p.is_file() && p.extension().is_some_and(|x| x == "state");
    let mut out = Vec::new();
    for e in std::fs::read_dir(states).into_iter().flatten().flatten() {
        let p = e.path();
        if is_state(&p) {
            out.push(PathBuf::from(e.file_name()));
        } else if p.is_dir() {
            for f in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                if is_state(&f.path()) {
                    out.push(PathBuf::from(e.file_name()).join(f.file_name()));
                }
            }
        }
    }
    out
}

/// Copies the quick saves that changed since the last copy.
pub fn backup_states(root: &Path, states: &Path) -> Result<bool, String> {
    if !states.is_dir() {
        return Ok(false);
    }
    let base = root.join(STATES);
    // A copy holds only what changed, so each file is compared with its latest copy.
    let mut copies: Vec<PathBuf> =
        std::fs::read_dir(&base).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    copies.sort();
    let changed: Vec<PathBuf> = state_files(states)
        .into_iter()
        .filter(|rel| match copies.iter().rev().find(|c| c.join(rel).is_file()) {
            Some(c) => std::fs::read(c.join(rel)).ok() != std::fs::read(states.join(rel)).ok(),
            None => true,
        })
        .collect();
    if changed.is_empty() {
        return Ok(false);
    }
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let dir = base.join(stamp_name(&base, ""));
    for rel in changed {
        let to = dir.join(&rel);
        std::fs::create_dir_all(to.parent().unwrap_or(&dir)).map_err(|e| e.to_string())?;
        std::fs::copy(states.join(&rel), &to).map_err(|e| fail("backups.copyFailed").detail(e))?;
    }
    Ok(true)
}

fn list_of(dir: &Path, save: &str) -> Vec<Copy> {
    if !dir.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()) { return Vec::new(); }
    let stem = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out: Vec<Copy> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    let path = e.path();
                    let ft = e.file_type().ok()?;
                    if let Some(taken) = name.strip_suffix(".sav").and_then(|t| t.parse().ok()) {
                        if !ft.is_file() { return None; }
                        let size = size_of(&path)
                            + size_of(&path.with_extension("achievements.json"))
                            + size_of(&path.with_extension("label.json"))
                            + size_of(&path.with_extension("marks.json"))
                            + size_of(&path.with_extension("bundle.json"))
                            + size_of(&path.with_extension("retained"));
                        return Some(Copy { id: format!("{stem}/{name}"), save: save.to_string(), taken, size, protected: has_recovery_archive(&path) });
                    }
                    if ft.is_dir() {
                        let taken = name.parse().ok()?;
                        return Some(Copy { id: format!("{stem}/{name}"), save: save.to_string(), taken, size: size_of(&path) + size_of(&path.with_extension("label.json")) + size_of(&path.with_extension("marks.json")) + size_of(&path.with_extension("bundle.json")) + size_of(&path.with_extension("retained")), protected: has_recovery_archive(&path) });
                    }
                    None
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by_key(|c| c.taken);
    out
}

/// The copies of a save, most recent first.
pub fn list(root: &Path, save: &str) -> Vec<Copy> {
    if !root.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()) || !crate::saves::valid_name(save) {
        return Vec::new();
    }
    let stem = Path::new(save).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut l = list_of(&root.join(stem), save);
    l.reverse();
    l
}

pub fn usage(root: &Path, settings: &Settings) -> Usage {
    let (mut copies, mut protected_copies) = (0usize, 0usize);
    if !root.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()) { return Usage { bytes: 0, copies, max_mb: settings.max_mb, protected_copies }; }
    for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|t| t.is_dir()) { continue; }
        if entry.file_name() == STATES {
            copies += std::fs::read_dir(entry.path()).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name().to_string_lossy().parse::<u64>().is_ok()).count();
        } else {
            let list = list_of(&entry.path(), "");
            copies += list.len();
            protected_copies += list.iter().filter(|c| c.protected).count();
        }
    }
    Usage { bytes: size_of(root), copies, max_mb: settings.max_mb, protected_copies }
}

/// Removes the oldest copies while the space is over the limit; keeps the last KEEP of each save
/// (quick saves have no such guarantee). Recovery archives are always retained.
/// Returns how many were removed. The configured limit may therefore be exceeded.
pub fn recycle(root: &Path, settings: &Settings) -> usize {
    if settings.max_mb == 0 || !root.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()) {
        return 0;
    }
    let max = settings.max_mb.saturating_mul(1024 * 1024);
    let mut total = size_of(root);
    // (date, path) of the copies that may be removed.
    let mut removable: Vec<(u64, PathBuf)> = Vec::new();
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if !e.file_type().is_ok_and(|t| t.is_dir()) { continue; }
        let name = e.file_name().to_string_lossy().into_owned();
        if name == STATES {
            for s in std::fs::read_dir(e.path()).into_iter().flatten().flatten() {
                if let Ok(t) = s.file_name().to_string_lossy().parse::<u64>() {
                    if !s.file_type().is_ok_and(|t| t.is_dir()) { continue; }
                    removable.push((t, s.path()));
                }
            }
        } else {
            let l = list_of(&e.path(), "");
            let n = l.len().saturating_sub(KEEP);
            for c in l.into_iter().take(n).filter(|c| !c.protected) {
                removable.push((c.taken, root.join(&c.id)));
            }
        }
    }
    removable.sort_by_key(|r| r.0);
    let mut removed = 0;
    for (_, path) in removable {
        if total <= max {
            break;
        }
        // Recheck immediately before cleanup, including an archive created
        // after the initial scan. Never remove retained originals.
        if has_recovery_archive(&path) { continue; }
        let removed_primary = match path.symlink_metadata() {
            Ok(m) if m.file_type().is_dir() => std::fs::remove_dir_all(&path),
            Ok(m) if m.file_type().is_file() => std::fs::remove_file(&path),
            _ => continue,
        };
        if removed_primary.is_err() { continue; }
        for ext in ["achievements.json", "label.json", "marks.json", "bundle.json"] { let _ = std::fs::remove_file(path.with_extension(ext)); }
        // Refresh the actual post-removal usage rather than pretend that
        // failed sibling cleanup freed its space.
        total = size_of(root);
        removed += 1;
    }
    removed
}

fn current_backup_anchor(root: &Path, id: &str, created: Option<String>) -> Option<PathBuf> {
    created.map(|id| root.join(id)).or_else(|| list(root, id).first().map(|copy| root.join(&copy.id)))
        .filter(|p| complete_bundle_backup(p))
}

/// A new complete backup describes absence; an older one may simply have
/// omitted this sidecar. Retain the active original only in the former case.
fn restore_absent_sibling(from: &Path, target: &Path, ext: &str, anchor: Option<&Path>) -> Result<Option<(PathBuf, PathBuf)>, String> {
    if !complete_bundle_backup(from) { return Ok(None); }
    let source = from.with_extension(ext);
    let active = target.with_extension(ext);
    if optional_regular(&source).map_err(|e| fail("backups.restoreFailed").detail(e))?.is_none()
        && optional_regular(&active).map_err(|e| fail("backups.restoreFailed").detail(e))?.is_some() {
        let anchor = anchor.ok_or_else(|| fail("backups.copyFailed").detail("complete current backup required"))?;
        return Ok(retain_verified_sidecar(&active, &anchor.with_extension(ext), anchor)?.map(|retained| (active, retained)));
    }
    Ok(None)
}

fn return_retained(moved: &[(PathBuf, PathBuf)]) {
    for (active, retained) in moved.iter().rev() {
        if active.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) { let _ = std::fs::rename(retained, active); }
    }
}

fn restore_present_sibling(from: &Path, target: &Path, ext: &str) -> Result<(), String> {
    if let Some(bytes) = optional_regular(&from.with_extension(ext)).map_err(|e| fail("backups.restoreFailed").detail(e))? {
        crate::paths::write_whole(&target.with_extension(ext), bytes).map_err(|e| fail("backups.restoreFailed").detail(e))?;
    }
    Ok(())
}

/// Puts a copy back in place of the save (file or 3DS save folder). The current save is copied
/// first, so this can be undone.
pub fn restore(root: &Path, saves: &Path, id: &str) -> Result<String, String> {
    let (stem, name) = id.split_once('/').ok_or_else(|| fail("backups.notACopy").with("id", id))?;
    if !crate::saves::valid_name(stem) || !crate::saves::valid_name(name) || stem == STATES {
        return Err(fail("backups.notACopy").with("id", id).into());
    }
    let from = root.join(stem).join(name);
    // Only listed timestamp snapshots are restorable, not arbitrary archive
    // siblings or a symlink targeting files outside the backup store.
    let regular_parent = root.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()) && from.parent().is_some_and(|p| p.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()));
    let regular_kind = from.symlink_metadata().ok().map(|m| m.file_type());
    let dir_copy = name.parse::<u64>().is_ok() && regular_kind.is_some_and(|t| t.is_dir());
    let sav_copy = name.strip_suffix(".sav").is_some_and(|n| n.parse::<u64>().is_ok()) && regular_kind.is_some_and(|t| t.is_file());
    if !regular_parent || !(dir_copy || sav_copy) { return Err(fail("backups.notACopy").with("id", id).into()); }
    if dir_copy {
        let current = backup_dir(root, saves, stem)?;
        let anchor = current_backup_anchor(root, stem, current);
        std::fs::create_dir_all(saves).map_err(|e| e.to_string())?;
        let target = saves.join(stem);
        let staging = saves.join(format!(".{stem}.restoring"));
        let _ = std::fs::remove_dir_all(&staging);
        copy_tree(&from, &staging).map_err(|e| fail("backups.restoreFailed").detail(e))?;
        // An older copy did not attest absence of optional progress files.
        if !complete_bundle_backup(&from) && !staging.join("achievements.json").exists() && target.join("achievements.json").is_file() {
            std::fs::copy(target.join("achievements.json"), staging.join("achievements.json")).map_err(|e| fail("backups.restoreFailed").detail(e))?;
        }
        // The saves set aside since that copy (deleted, or replaced by an import) stay where they are.
        let (aside, kept) = (target.join(crate::saves::IE3_SET_ASIDE), staging.join(crate::saves::IE3_SET_ASIDE));
        for e in std::fs::read_dir(&aside).into_iter().flatten().flatten().filter(|e| !kept.join(e.file_name()).exists()) {
            std::fs::create_dir_all(&kept).and_then(|()| copy_tree(&e.path(), &kept.join(e.file_name()))).map_err(|e| fail("backups.restoreFailed").detail(e))?;
        }
        let moved: Vec<_> = restore_absent_sibling(&from, &target, "label.json", anchor.as_deref())?.into_iter().collect();
        if target.exists() {
            if let Err(e) = std::fs::remove_dir_all(&target) { return_retained(&moved); return Err(fail("backups.restoreFailed").detail(e).into()); }
        }
        if let Err(e) = std::fs::rename(&staging, &target) { return_retained(&moved); return Err(fail("backups.restoreFailed").detail(e).into()); }
        restore_present_sibling(&from, &target, "label.json")?;
        let backed_marks = crate::saves::read_marks(&from);
        if !backed_marks.is_empty() { crate::saves::write_marks(&target, backed_marks)?; }
        return Ok(stem.to_string());
    }
    if !from.is_file() {
        return Err(fail("backups.notACopy").with("id", id).into());
    }
    let save = format!("{stem}.sav");
    let current = backup_save(root, saves, &save)?;
    let anchor = current_backup_anchor(root, &save, current);
    std::fs::create_dir_all(saves).map_err(|e| e.to_string())?;
    let target = saves.join(&save);
    let bytes = std::fs::read(&from).map_err(|e| fail("backups.restoreFailed").detail(e))?;
    let mut moved = Vec::new();
    for ext in ["achievements.json", "label.json"] {
        match restore_absent_sibling(&from, &target, ext, anchor.as_deref()) {
            Ok(Some(paths)) => moved.push(paths), Ok(None) => (),
            Err(e) => { return_retained(&moved); return Err(e); }
        }
    }
    if let Err(e) = crate::paths::write_whole(&target, bytes) { return_retained(&moved); return Err(fail("backups.restoreFailed").detail(e).into()); }
    crate::saves::sav_replaced(&target);
    for ext in ["achievements.json", "label.json"] { restore_present_sibling(&from, &target, ext)?; }
    // Permanent marks never clear on restore: merge monotonically with any backed-up marks (decision 0011).
    let backed_marks = crate::saves::read_marks(&from);
    if !backed_marks.is_empty() {
        let _ = crate::saves::write_marks(&saves.join(&save), backed_marks);
    }
    if let Some(seed) = crate::saves::read_randomizer(&from) {
        let _ = crate::saves::write_randomizer(&saves.join(&save), &seed);
    }
    Ok(save)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ie-backups-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("saves")).unwrap();
        d
    }

    #[test]
    fn backup_recycle_restore() {
        let d = dir("base");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        std::fs::write(saves.join("mark-1.sav"), vec![1u8; 300 * 1024]).unwrap();
        std::fs::write(saves.join("mark-1.achievements.json"), b"{}").unwrap();

        // No copy for a save that does not exist, nor twice the same one.
        assert_eq!(backup_save(&backups, &saves, "none.sav").unwrap(), None);
        assert!(backup_save(&backups, &saves, "mark-1.sav").unwrap().is_some());
        assert_eq!(backup_save(&backups, &saves, "mark-1.sav").unwrap(), None);

        // Six different versions of 300 KiB.
        for i in 2..=6u8 {
            std::fs::write(saves.join("mark-1.sav"), vec![i; 300 * 1024]).unwrap();
            backup_save(&backups, &saves, "mark-1.sav").unwrap();
        }
        assert_eq!(list(&backups, "mark-1.sav").len(), 6);
        assert_eq!(usage(&backups, &Settings::default()).copies, 6);

        // Unlimited: nothing goes. 1 MB: only the last 3 (guaranteed) remain.
        assert_eq!(recycle(&backups, &Settings { max_mb: 0, ..Settings::default() }), 0);
        assert_eq!(recycle(&backups, &Settings { max_mb: 1, ..Settings::default() }), 3);
        let left = list(&backups, "mark-1.sav");
        assert_eq!(left.len(), 3);
        assert_eq!(std::fs::read(backups.join(&left[0].id)).unwrap()[0], 6); // most recent first

        // Restore the oldest remaining one (version 4): the current version (6) is already copied.
        let oldest = &left[2].id;
        assert_eq!(restore(&backups, &saves, oldest).unwrap(), "mark-1.sav");
        assert_eq!(std::fs::read(saves.join("mark-1.sav")).unwrap()[0], 4);
        assert!(restore(&backups, &saves, "../saves/mark-1.sav").is_err());
        assert!(restore(&backups, &saves, "states/1").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn complete_backup_tracks_same_save_with_new_sidecars_and_retains_absent_on_restore() {
        let d = dir("bundle-sidecars");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let save = saves.join("mark-1.sav");
        std::fs::write(&save, b"synthetic same save").unwrap();
        let first = backup_save(&backups, &saves, "mark-1.sav").unwrap().unwrap();
        assert!(complete_bundle_backup(&backups.join(&first)));
        let ach = br#"{"first":true}"#;
        let label = br#"{"name":"Synthetic"}"#;
        std::fs::write(save.with_extension("achievements.json"), ach).unwrap();
        std::fs::write(save.with_extension("label.json"), label).unwrap();
        crate::saves::write_marks(&save, crate::saves::Marks { modified: true, imported: false }).unwrap();
        let latest = backup_save(&backups, &saves, "mark-1.sav").unwrap().unwrap();
        let copy = backups.join(&latest);
        assert_eq!(std::fs::read(copy.with_extension("achievements.json")).unwrap(), ach);
        assert_eq!(std::fs::read(copy.with_extension("label.json")).unwrap(), label);
        assert!(crate::saves::read_marks(&copy).modified);
        assert_eq!(backup_save(&backups, &saves, "mark-1.sav").unwrap(), None);
        restore(&backups, &saves, &first).unwrap();
        assert!(!save.with_extension("achievements.json").exists());
        assert!(!save.with_extension("label.json").exists());
        assert!(crate::saves::read_marks(&save).modified);
        let retained: Vec<_> = std::fs::read_dir(copy.with_extension("retained")).unwrap().flatten().map(|e| std::fs::read(e.path()).unwrap()).collect();
        assert!(retained.contains(&ach.to_vec()) && retained.contains(&label.to_vec()));
        assert_eq!(std::fs::read(&save).unwrap(), b"synthetic same save");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn legacy_backup_does_not_assert_sidecar_absence() {
        let d = dir("legacy-sidecars");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let save = saves.join("mark-1.sav");
        std::fs::write(&save, b"current").unwrap();
        std::fs::write(save.with_extension("label.json"), b"{\"name\":\"current\"}").unwrap();
        std::fs::write(save.with_extension("achievements.json"), b"{}").unwrap();
        let legacy = backups.join("mark-1/1.sav");
        std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
        std::fs::write(&legacy, b"older").unwrap();
        assert!(!complete_bundle_backup(&legacy));
        assert!(retain_verified_sidecar(&save.with_extension("label.json"), &legacy.with_extension("label.json"), &legacy).is_err());
        restore(&backups, &saves, "mark-1/1.sav").unwrap();
        assert_eq!(std::fs::read(save.with_extension("label.json")).unwrap(), b"{\"name\":\"current\"}");
        assert_eq!(std::fs::read(save.with_extension("achievements.json")).unwrap(), b"{}");
        assert_eq!(std::fs::read(save).unwrap(), b"older");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn folder_backup_copies_sibling_label_and_marks_even_when_game_bytes_match() {
        let d = dir("folder-bundle");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let folder = saves.join("ie3ogre");
        std::fs::create_dir_all(folder.join("save")).unwrap();
        std::fs::write(folder.join("save/fixture.dat"), b"same").unwrap();
        let old = backup_dir(&backups, &saves, "ie3ogre").unwrap().unwrap();
        let label = br#"{"name":"Synthetic"}"#;
        std::fs::write(folder.with_extension("label.json"), label).unwrap();
        crate::saves::write_marks(&folder, crate::saves::Marks { modified: false, imported: true }).unwrap();
        let latest = backup_dir(&backups, &saves, "ie3ogre").unwrap().unwrap();
        assert_eq!(std::fs::read(backups.join(&latest).with_extension("label.json")).unwrap(), label);
        assert!(crate::saves::read_marks(&backups.join(&latest)).imported);
        restore(&backups, &saves, &old).unwrap();
        assert!(!folder.with_extension("label.json").exists());
        assert!(crate::saves::read_marks(&folder).imported);
        assert!(backups.join(&latest).with_extension("retained").read_dir().unwrap().any(|e| std::fs::read(e.unwrap().path()).unwrap() == label));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn save_states() {
        let d = dir("states");
        let (states, backups) = (d.join("savestates"), d.join("backups"));
        assert!(!backup_states(&backups, &states).unwrap());
        std::fs::create_dir_all(&states).unwrap();
        std::fs::write(states.join("ie2-slot1.state"), b"a").unwrap();
        assert!(backup_states(&backups, &states).unwrap());
        assert!(!backup_states(&backups, &states).unwrap()); // nothing changed
        std::fs::write(states.join("ie2-slot1.state"), b"b").unwrap();
        assert!(backup_states(&backups, &states).unwrap());
        assert_eq!(std::fs::read_dir(backups.join(STATES)).unwrap().count(), 2);
        // the slots of a set of mods, in their own folder
        std::fs::create_dir_all(states.join("mods-0123456789abcdef")).unwrap();
        std::fs::write(states.join("mods-0123456789abcdef/ie2-slot2.state"), b"c").unwrap();
        assert!(backup_states(&backups, &states).unwrap());
        let newest = std::fs::read_dir(backups.join(STATES)).unwrap().flatten().map(|e| e.path()).max().unwrap();
        assert_eq!(std::fs::read(newest.join("mods-0123456789abcdef/ie2-slot2.state")).unwrap(), b"c");
        assert!(!backup_states(&backups, &states).unwrap());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn backup_recycle_restore_dir() {
        let d = dir("dir3ds");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        // Missing or empty folder: nothing copied.
        assert_eq!(backup_dir(&backups, &saves, "ie3ogre").unwrap(), None);
        std::fs::create_dir_all(saves.join("ie3ogre/save")).unwrap();
        assert_eq!(backup_dir(&backups, &saves, "ie3ogre").unwrap(), None);

        // First copy succeeds, unchanged copy is skipped.
        std::fs::write(saves.join("ie3ogre/save/slot0.bin"), vec![1u8; 300 * 1024]).unwrap();
        assert!(backup_dir(&backups, &saves, "ie3ogre").unwrap().is_some());
        assert_eq!(backup_dir(&backups, &saves, "ie3ogre").unwrap(), None);

        // 5 more distinct versions -> 6 total.
        for i in 2..=6u8 {
            std::fs::write(saves.join("ie3ogre/save/slot0.bin"), vec![i; 300 * 1024]).unwrap();
            assert!(backup_dir(&backups, &saves, "ie3ogre").unwrap().is_some());
        }
        assert_eq!(list(&backups, "ie3ogre").len(), 6);
        assert_eq!(usage(&backups, &Settings::default()).copies, 6);

        // Recycle under 1 MB keeps the 3 newest copies.
        assert_eq!(recycle(&backups, &Settings { max_mb: 1, ..Settings::default() }), 3);
        let left = list(&backups, "ie3ogre");
        assert_eq!(left.len(), 3);
        let oldest = &left[2].id;
        assert_eq!(restore(&backups, &saves, oldest).unwrap(), "ie3ogre");
        assert_eq!(std::fs::read(saves.join("ie3ogre/save/slot0.bin")).unwrap()[0], 4);
        // A save set aside since the copy is still there after it.
        let aside = saves.join("ie3ogre/save-backups/20261225-100000/save/ina3O_save.dat");
        std::fs::create_dir_all(aside.parent().unwrap()).unwrap();
        std::fs::write(&aside, b"aside").unwrap();
        restore(&backups, &saves, oldest).unwrap();
        assert_eq!(std::fs::read(&aside).unwrap(), b"aside");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn rejects_traversal_and_allows_dotted_save() {
        let d = dir("sec");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        std::fs::write(d.join("launcher.json"), b"{\"secret\":true}").unwrap();
        assert!(backup_save(&backups, &saves, "../launcher.json").is_err());
        assert!(backup_save(&backups, &saves, ".").is_err());
        assert!(backup_save(&backups, &saves, "..").is_err());
        assert!(backup_save(&backups, &saves, "").is_err());
        assert!(list(&backups, "../launcher.json").is_empty());
        // Single dot in save filename is backed up and restored cleanly.
        std::fs::write(saves.join("mark.1.sav"), b"v1").unwrap();
        let copy = backup_save(&backups, &saves, "mark.1.sav").unwrap().unwrap();
        std::fs::write(saves.join("mark.1.sav"), b"v2").unwrap();
        assert_eq!(restore(&backups, &saves, &copy).unwrap(), "mark.1.sav");
        assert_eq!(std::fs::read(saves.join("mark.1.sav")).unwrap(), b"v1");
        assert!(restore(&backups, &saves, "mark..1/1.sav").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn rotation_preserves_recovery_archives_and_refuses_to_restore_them_as_saves() {
        let d = dir("protected-rotation");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let save = saves.join("mark-1.sav");
        let mut ids = Vec::new();
        for i in 1..=6u8 {
            std::fs::write(&save, vec![i; 300 * 1024]).unwrap();
            ids.push(backup_save(&backups, &saves, "mark-1.sav").unwrap().unwrap());
        }
        let oldest = backups.join(&ids[0]);
        let retained = oldest.with_extension("retained");
        std::fs::create_dir_all(retained.join("txn-1")).unwrap();
        std::fs::write(retained.join("txn-1/old-0.bin"), b"exact original").unwrap();
        assert_eq!(usage(&backups, &Settings::default()).protected_copies, 1);
        assert_eq!(recycle(&backups, &Settings { max_mb: 1, ..Settings::default() }), 2);
        assert_eq!(list(&backups, "mark-1.sav").len(), 4);
        assert!(list(&backups, "mark-1.sav").last().unwrap().protected);
        assert_eq!(std::fs::read(retained.join("txn-1/old-0.bin")).unwrap(), b"exact original");
        assert!(restore(&backups, &saves, &format!("mark-1/{}", retained.file_name().unwrap().to_string_lossy())).is_err());
        assert_eq!(std::fs::read(&save).unwrap()[0], 6);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn backup_store_never_follows_linked_recovery_paths() {
        use std::os::unix::fs::symlink;
        let d = dir("backup-links");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        std::fs::create_dir_all(backups.join("mark-1")).unwrap();
        let outside = d.join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("1.sav"), vec![8u8; 2 * 1024 * 1024]).unwrap();
        symlink(&outside, backups.join("foreign")).unwrap();
        symlink(&outside, backups.join("mark-1/1.retained")).unwrap();
        symlink(outside.join("1.sav"), backups.join("mark-1/1.sav")).unwrap();
        assert_eq!(usage(&backups, &Settings::default()).bytes, 0);
        assert!(list(&backups, "mark-1.sav").is_empty());
        assert_eq!(recycle(&backups, &Settings { max_mb: 1, ..Settings::default() }), 0);
        assert!(restore(&backups, &saves, "mark-1/1.sav").is_err());
        assert!(restore(&backups, &saves, "foreign/1.sav").is_err());
        assert_eq!(std::fs::metadata(outside.join("1.sav")).unwrap().len(), 2 * 1024 * 1024);
        std::fs::remove_dir_all(d).unwrap();
    }
}
