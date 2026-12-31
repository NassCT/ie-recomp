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
/// A dangling symlink also occupies a name; never claim it as a new file.
fn stamp_name(dir: &Path, ext: &str) -> std::io::Result<String> {
    let t = now_ms();
    for i in 0..10000 {
        let name = format!("{}{ext}", t.saturating_add(i));
        let path = dir.join(&name);
        let mut candidates = vec![path.clone(), dir.join(format!(".tmp-{name}"))];
        candidates.extend(["achievements.json", "label.json", "marks.json", "bundle.json", "retained"].iter().map(|ext| path.with_extension(ext)));
        let mut free = true;
        for candidate in candidates {
            match candidate.symlink_metadata() {
                Ok(_) => { free = false; break; },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
        if free { return Ok(name); }
    }
    Err(std::io::Error::other("No free backup timestamp"))
}

/// The backup store and its per-save directory are app-owned paths, not
/// symlink destinations. Refuse an unexpected existing type before reading
/// or creating a backup generation.
fn backup_store(root: &Path, stem: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(root)?;
    if !root.symlink_metadata()?.file_type().is_dir() { return Err(std::io::Error::other("Backup root is not a regular directory")); }
    let dir = root.join(stem);
    match dir.symlink_metadata() {
        Ok(m) if m.file_type().is_dir() => (),
        Ok(_) => return Err(std::io::Error::other("Backup store is not a regular directory")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir(&dir)?,
        Err(e) => return Err(e),
    }
    Ok(dir)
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

#[path = "backup_manifest.rs"]
mod manifest;
use manifest::{optional_regular, sibling_snapshot};

/// Exact tree identity and flushing are shared with the durable save restore
/// journal. The v2 backup manifest itself remains private to this module.
pub(crate) fn restore_directory_identity(path: &Path) -> std::io::Result<String> { manifest::directory_identity(path) }
pub(crate) fn sync_restore_directory(path: &Path) -> std::io::Result<()> { manifest::sync_staged_tree(path) }

const FILE_SIDECARS: [&str; 3] = ["achievements.json", "label.json", "marks.json"];
const FOLDER_SIDECARS: [&str; 2] = ["label.json", "marks.json"];

fn backup_manifest(copy: &Path) -> std::io::Result<manifest::Manifest> {
    let kind = copy.symlink_metadata()?.file_type();
    if kind.is_file() {
        let data = optional_regular(copy)?.ok_or_else(|| std::io::Error::other("Safety copy disappeared"))?;
        Ok(manifest::for_save(&data, &sibling_snapshot(copy, &FILE_SIDECARS)?))
    } else if kind.is_dir() {
        manifest::for_dir(copy, &sibling_snapshot(copy, &FOLDER_SIDECARS)?)
    } else { Err(std::io::Error::other("Safety copy is not a regular file or folder")) }
}

fn verified_manifest(copy: &Path) -> std::io::Result<Option<manifest::Manifest>> {
    let Some(stored) = manifest::read(copy)? else { return Ok(None); };
    manifest::check(Some(&stored), &backup_manifest(copy)?)?;
    Ok(Some(stored))
}

pub(crate) fn complete_bundle_backup(copy: &Path) -> bool {
    verified_manifest(copy).is_ok_and(|m| m.is_some())
}

fn write_bundle_siblings(copy: &Path, sidecars: &[(&str, Option<Vec<u8>>)], bundle: &manifest::Manifest) -> std::io::Result<()> {
    for (ext, bytes) in sidecars {
        if let Some(bytes) = bytes { crate::paths::write_whole(&copy.with_extension(ext), bytes)?; }
    }
    manifest::write(copy, bundle)
}

fn clean_unfinished_siblings(copy: &Path, extensions: &[&str]) {
    // These are only files created for a new, uncommitted backup timestamp.
    for ext in extensions.iter().copied().chain(std::iter::once("bundle.json")) { let _ = std::fs::remove_file(copy.with_extension(ext)); }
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
    let data = optional_regular(&from).map_err(|e| fail("backups.copyFailed").detail(e))?.ok_or_else(|| fail("backups.copyFailed").detail("Save disappeared"))?;
    let sidecars = sibling_snapshot(&from, &FILE_SIDECARS).map_err(|e| fail("backups.copyFailed").detail(e))?;
    let expected = manifest::for_save(&data, &sidecars);
    let stem = Path::new(save).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = backup_store(root, &stem).map_err(|e| fail("backups.copyFailed").detail(e))?;
    if let Some(last) = list_of(&dir, save).last() {
        let copy = root.join(&last.id);
        if verified_manifest(&copy).is_ok_and(|m| m.as_ref() == Some(&expected)) {
            return Ok(None);
        }
    }
    let name = stamp_name(&dir, ".sav").map_err(|e| fail("backups.copyFailed").detail(e))?;
    let copy = dir.join(&name);
    // The .sav appears only after every sidecar has been safely copied.
    if let Err(e) = write_bundle_siblings(&copy, &sidecars, &expected)
        .and_then(|()| manifest::check(Some(&expected), &backup_manifest(&from)?))
        .and_then(|()| crate::paths::write_whole(&copy, &data)) {
        clean_unfinished_siblings(&copy, &FILE_SIDECARS);
        return Err(fail("backups.copyFailed").detail(e).into());
    }
    // Never label a partly written file as complete. Leave any unexpected
    // published bytes available for inspection rather than remove them.
    if !verified_manifest(&copy).is_ok_and(|m| m.as_ref() == Some(&expected)) {
        return Err(fail("backups.copyFailed").detail("Published backup failed manifest verification").into());
    }
    Ok(Some(format!("{stem}/{name}")))
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for rel in manifest::dir_files(from)? {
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
    if !crate::saves::valid_name(stem) { return Err(fail("saves.notASave").with("id", stem).into()); }
    let from = saves.join(stem);
    match from.symlink_metadata() {
        Ok(m) if m.file_type().is_dir() => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        _ => return Err(fail("backups.copyFailed").detail("save folder is not a regular directory").into()),
    }
    let sidecars = sibling_snapshot(&from, &FOLDER_SIDECARS).map_err(|e| fail("backups.copyFailed").detail(e))?;
    let expected = manifest::for_dir(&from, &sidecars).map_err(|e| fail("backups.copyFailed").detail(e))?;
    if expected.is_empty_directory() { return Ok(None); }
    let dir = backup_store(root, stem).map_err(|e| fail("backups.copyFailed").detail(e))?;
    if let Some(last) = list_of(&dir, stem).last() {
        let last_path = root.join(&last.id);
        if verified_manifest(&last_path).is_ok_and(|m| m.as_ref() == Some(&expected)) {
            return Ok(None);
        }
    }
    let name = stamp_name(&dir, "").map_err(|e| fail("backups.copyFailed").detail(e))?;
    let tmp = dir.join(format!(".tmp-{name}"));
    let dst = dir.join(&name);
    std::fs::create_dir(&tmp).map_err(|e| fail("backups.copyFailed").detail(e))?;
    if let Err(e) = copy_tree(&from, &tmp)
        .and_then(|()| manifest::check(Some(&expected), &manifest::for_dir(&tmp, &sidecars)?))
        .and_then(|()| manifest::check(Some(&expected), &backup_manifest(&from)?))
        .and_then(|()| write_bundle_siblings(&dst, &sidecars, &expected))
        .and_then(|()| std::fs::rename(&tmp, &dst)) {
        let _ = std::fs::remove_dir_all(&tmp);
        clean_unfinished_siblings(&dst, &FOLDER_SIDECARS);
        return Err(fail("backups.copyFailed").detail(e).into());
    }
    if !verified_manifest(&dst).is_ok_and(|m| m.as_ref() == Some(&expected)) {
        return Err(fail("backups.copyFailed").detail("Published backup folder failed manifest verification").into());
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
    let base = backup_store(root, STATES).map_err(|e| fail("backups.copyFailed").detail(e))?;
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
    let dir = base.join(stamp_name(&base, "").map_err(|e| fail("backups.copyFailed").detail(e))?);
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

fn current_backup_anchor(root: &Path, target: &Path, id: &str, created: Option<String>) -> Option<PathBuf> {
    // `None` from backup_save/dir can mean unchanged *or absent*. Only an
    // exact current snapshot is an anchor; an old copy for an orphaned name
    // must not be used as evidence that its active sidecars are protected.
    let candidate = created.map(|id| root.join(id)).or_else(|| list(root, id).first().map(|copy| root.join(&copy.id)))?;
    let current = backup_manifest(target).ok()?;
    verified_manifest(&candidate).is_ok_and(|m| m.as_ref() == Some(&current)).then_some(candidate)
}

fn verify_current_anchor(target: &Path, anchor: Option<&Path>) -> Result<(), String> {
    let error = |e: std::io::Error| fail("backups.copyFailed").detail(e);
    if let Some(anchor) = anchor {
        let expected = verified_manifest(anchor).map_err(error)?.ok_or_else(|| fail("backups.copyFailed").detail("Current backup is not verified"))?;
        let current = backup_manifest(target).map_err(error)?;
        return manifest::check(Some(&expected), &current).map_err(error).map_err(Into::into);
    }
    match target.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(m) if m.file_type().is_dir() && manifest::dir_files(target).is_ok_and(|f| f.is_empty()) => Ok(()),
        _ => Err(fail("backups.copyFailed").detail("No exact current safety copy").into()),
    }
}

fn sidecar_bytes<'a>(sidecars: &'a [(&str, Option<Vec<u8>>)], wanted: &str) -> Option<&'a [u8]> {
    sidecars.iter().find(|(ext, _)| *ext == wanted).and_then(|(_, bytes)| bytes.as_deref())
}

fn bytes_sha(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

/// Merge permanent flags monotonically and keep all current unknown keys.
/// The DS randomizer seed follows the selected backup as before. No malformed
/// active metadata is silently replaced with a default object.
fn restore_marks(current: Option<&[u8]>, backed: Option<&[u8]>, ds: bool) -> Result<Option<Vec<u8>>, String> {
    let Some(backed) = backed else { return Ok(current.map(<[u8]>::to_vec)); };
    let invalid = || fail("backups.restoreFailed").detail("Save marks are malformed");
    let parse = |b: &[u8]| -> Result<serde_json::Map<String, serde_json::Value>, String> {
        serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(b).map_err(|_| invalid().into())
    };
    let original = current.map(parse).transpose()?.unwrap_or_default();
    let backed = parse(backed)?;
    let flags = |m: &serde_json::Map<String, serde_json::Value>| -> Result<crate::saves::Marks, String> {
        serde_json::from_value(serde_json::Value::Object(m.clone())).map_err(|_| invalid().into())
    };
    let merged = flags(&original)?.merge(flags(&backed)?);
    let mut next = original.clone();
    // It names the save that was imported here: the backup's own, not the replaced one's.
    next.remove(crate::migrate::IMPORTED_SHA);
    for (key, value) in &backed {
        if !["modified", "imported", "randomizer"].contains(&key.as_str()) { next.entry(key.clone()).or_insert_with(|| value.clone()); }
    }
    if ds { if let Some(seed) = backed.get("randomizer").and_then(|v| v.as_str()) { next.insert("randomizer".into(), seed.into()); } }
    if !merged.is_empty() || !next.is_empty() {
        next.insert("modified".into(), merged.modified.into());
        next.insert("imported".into(), merged.imported.into());
    }
    if next == original { return Ok(current.map(<[u8]>::to_vec)); }
    serde_json::to_vec_pretty(&next).map(Some).map_err(|e| fail("backups.restoreFailed").detail(e).into())
}

fn file_restore_change(target: PathBuf, old: Option<Vec<u8>>, new: Option<Vec<u8>>, anchor: Option<&Path>) -> Result<crate::cloud::RestoreChange, String> {
    // An absent primary can leave an orphaned sidecar. A previous backup
    // for the same name is not evidence that these bytes belong to it.
    if old.is_some() && old != new && anchor.is_none() {
        return Err(fail("backups.copyFailed").detail("No exact current safety copy for the file being replaced").into());
    }
    Ok(crate::cloud::RestoreChange { target, expected_old: old.as_deref().map(bytes_sha), content: crate::cloud::RestoreContent::File(new) })
}

fn restore_sibling_changes(target: &Path, sidecars: &[(&str, Option<Vec<u8>>)], extensions: &[&str], verified: bool, ds: bool, anchor: Option<&Path>) -> Result<Vec<crate::cloud::RestoreChange>, String> {
    let mut changes = Vec::new();
    for ext in extensions {
        let path = target.with_extension(ext);
        let old = optional_regular(&path).map_err(|e| fail("backups.restoreFailed").detail(e))?;
        let backed = sidecar_bytes(sidecars, ext);
        let new = if *ext == "marks.json" { restore_marks(old.as_deref(), backed, ds)? }
            else if let Some(bytes) = backed { Some(bytes.to_vec()) }
            // V2 attests absence. Older copies may simply have omitted this
            // optional sidecar, so its current bytes must stay untouched.
            else if verified { None } else { old.clone() };
        changes.push(file_restore_change(path, old, new, anchor)?);
    }
    Ok(changes)
}

/// Copy history created after the selected snapshot into private staging.
/// A collision may be two distinct earlier saves, not a duplicate: preserve
/// both under their existing date or a free suffixed name.
fn preserve_3ds_history(target: &Path, staging: &Path) -> std::io::Result<()> {
    let (aside, kept) = (target.join(crate::saves::IE3_SET_ASIDE), staging.join(crate::saves::IE3_SET_ASIDE));
    match aside.symlink_metadata() {
        Ok(m) if m.file_type().is_dir() => (),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Ok(_) => return Err(std::io::Error::other("Invalid save history folder")),
        Err(e) => return Err(e),
    }
    std::fs::create_dir_all(&kept)?;
    for entry in std::fs::read_dir(&aside)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() { return Err(std::io::Error::other("Invalid save history entry")); }
        let source = entry.path();
        let name = entry.file_name();
        let mut destination = kept.join(&name);
        if destination.symlink_metadata().is_ok() {
            if manifest::directory_identity(&source)? == manifest::directory_identity(&destination)? { continue; }
            let base: String = name.to_string_lossy().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
            destination = (2..10000).map(|n| kept.join(format!("{base}-kept-{n}"))).find(|p| p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)).ok_or_else(|| std::io::Error::other("No free history name"))?;
        }
        std::fs::create_dir(&destination)?;
        copy_tree(&source, &destination)?;
    }
    Ok(())
}
/// Puts a copy back in place using the shared durable save journal. The
/// exact current generation is backed up and its physical originals are
/// moved into a retained recovery archive, never deleted during restore.
pub fn restore(root: &Path, saves: &Path, id: &str) -> Result<String, String> {
    crate::cloud::recover_pending_bundle(saves)?;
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
    if !regular_parent || !(dir_copy || sav_copy) || (dir_copy && crate::saves_3ds::version_of_id(stem).is_none()) { return Err(fail("backups.notACopy").with("id", id).into()); }
    let restore_error = |e: std::io::Error| fail("backups.restoreFailed").detail(e);
    let integrity_error = |e: std::io::Error| fail("backups.integrityFailed").detail(e);
    // Reject a damaged/unsupported v2 manifest before creating a new backup
    // or mutating any active file. An exact historic v1 marker is legacy.
    let stored = verified_manifest(&from).map_err(integrity_error)?;
    let verified = stored.is_some();
    if dir_copy {
        let sidecars = sibling_snapshot(&from, &FOLDER_SIDECARS).map_err(restore_error)?;
        let current = backup_dir(root, saves, stem)?;
        std::fs::create_dir_all(saves).map_err(|e| e.to_string())?;
        let target = saves.join(stem);
        let anchor = current_backup_anchor(root, &target, stem, current);
        let old_primary = crate::cloud::restore_identity(&target, true).map_err(restore_error)?;
        let changes = restore_sibling_changes(&target, &sidecars, &FOLDER_SIDECARS, verified, false, anchor.as_deref())?;
        // If the exact selected generation is already active (possibly
        // with newer non-colliding history), avoid redundant folder staging.
        // Guard its full identity under the same journal lock before applying
        // optional metadata changes.
        if let Some(active_sha) = old_primary.as_ref() {
            if manifest::restore_preserves_primary(&from, &target, !verified).map_err(restore_error)? {
                manifest::check(stored.as_ref(), &manifest::for_dir(&from, &sidecars).map_err(integrity_error)?).map_err(integrity_error)?;
                verify_current_anchor(&target, anchor.as_deref())?;
                let mut plan = vec![crate::cloud::RestoreChange { target: target.clone(), expected_old: old_primary.clone(), content: crate::cloud::RestoreContent::KeepDirectory { sha256: active_sha.clone() } }];
                plan.extend(changes);
                crate::cloud::apply_restore(saves, plan, anchor.as_deref())?;
                return Ok(stem.to_string());
            }
        }
        // Do not remove any old staging folder that may have survived an
        // interrupted restore; select a new private staging directory.
        let staging = (0..10000).map(|n| saves.join(format!(".{stem}.restoring-{}-{n}", now_ms()))).find(|p| p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)).ok_or_else(|| fail("backups.restoreFailed").detail("No free restore staging folder"))?;
        std::fs::create_dir(&staging).map_err(restore_error)?;
        copy_tree(&from, &staging).map_err(restore_error)?;
        // Verify the exact staged bytes, not a second read of the source,
        // in case a v2 snapshot changed since the initial verification.
        manifest::check(stored.as_ref(), &manifest::for_dir(&staging, &sidecars).map_err(integrity_error)?).map_err(integrity_error)?;
        // An older copy did not attest absence of optional progress files.
        if !verified && !staging.join("achievements.json").exists() {
            if let Some(ach) = optional_regular(&target.join("achievements.json")).map_err(restore_error)? {
                crate::paths::write_whole(&staging.join("achievements.json"), ach).map_err(restore_error)?;
            }
        }
        preserve_3ds_history(&target, &staging).map_err(restore_error)?;
        let staged_sha = crate::cloud::restore_identity(&staging, true).map_err(restore_error)?.ok_or_else(|| fail("backups.restoreFailed").detail("Verified restore staging disappeared"))?;
        // Verify the *current* safety anchor after capturing all planned old
        // identities and before the journal checks them again under its lock.
        verify_current_anchor(&target, anchor.as_deref())?;
        let mut plan = vec![crate::cloud::RestoreChange { target: target.clone(), expected_old: old_primary, content: crate::cloud::RestoreContent::Directory { staged: staging, sha256: staged_sha } }];
        plan.extend(changes);
        crate::cloud::apply_restore(saves, plan, anchor.as_deref())?;
        return Ok(stem.to_string());
    }
    if !from.is_file() {
        return Err(fail("backups.notACopy").with("id", id).into());
    }
    let save = format!("{stem}.sav");
    let sidecars = sibling_snapshot(&from, &FILE_SIDECARS).map_err(restore_error)?;
    let bytes = optional_regular(&from).map_err(restore_error)?.ok_or_else(|| fail("backups.restoreFailed").detail("Safety copy disappeared"))?;
    manifest::check(stored.as_ref(), &manifest::for_save(&bytes, &sidecars)).map_err(integrity_error)?;
    let current = backup_save(root, saves, &save)?;
    std::fs::create_dir_all(saves).map_err(|e| e.to_string())?;
    let target = saves.join(&save);
    let anchor = current_backup_anchor(root, &target, &save, current);
    let old = optional_regular(&target).map_err(restore_error)?;
    let primary_changed = old.as_deref() != Some(bytes.as_slice());
    let mut plan = vec![file_restore_change(target.clone(), old, Some(bytes), anchor.as_deref())?];
    plan.extend(restore_sibling_changes(&target, &sidecars, &FILE_SIDECARS, verified, true, anchor.as_deref())?);
    verify_current_anchor(&target, anchor.as_deref())?;
    crate::cloud::apply_restore(saves, plan, anchor.as_deref())?;
    // Clear only the engine's generated interrupted-write marker, and only
    // after the full save/sidecar generation is durably committed.
    if primary_changed { crate::saves::sav_replaced(&target); }
    Ok(save)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restored_save_keeps_its_own_import_not_the_replaced_one_s() {
        let sha = |marks: &[u8], backed: &[u8]| {
            let out = restore_marks(Some(marks), Some(backed), true).unwrap().unwrap();
            serde_json::from_slice::<serde_json::Value>(&out).unwrap().get("importedSha").and_then(|v| v.as_str()).map(String::from)
        };
        assert_eq!(sha(br#"{"imported":true,"importedSha":"aa"}"#, br#"{"imported":true,"importedSha":"bb"}"#).as_deref(), Some("bb"));
        assert_eq!(sha(br#"{"imported":true,"importedSha":"aa"}"#, br#"{"modified":true}"#), None);
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ie-backups-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("saves")).unwrap();
        d
    }

    fn retained_contains(dir: &Path, expected: &[u8]) -> bool {
        std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            if e.file_type().is_ok_and(|t| t.is_dir()) { retained_contains(&e.path(), expected) }
            else { std::fs::read(e.path()).is_ok_and(|b| b == expected) }
        })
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
        assert!(retained_contains(&copy.with_extension("retained"), ach));
        assert!(retained_contains(&copy.with_extension("retained"), label));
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
        assert!(retained_contains(&backups.join(&latest).with_extension("retained"), label));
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
        assert!(!std::fs::read_dir(&saves).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains(".restoring-")), "identical primary plus newer history needs no staging duplicate");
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
        std::fs::write(saves.join("foreign.sav"), b"new synthetic save").unwrap();
        assert!(backup_save(&backups, &saves, "foreign.sav").is_err());
        let linked_root = d.join("linked-root");
        symlink(&outside, &linked_root).unwrap();
        assert!(backup_save(&linked_root, &saves, "foreign.sav").is_err());
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 1);
        assert_eq!(std::fs::metadata(outside.join("1.sav")).unwrap().len(), 2 * 1024 * 1024);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn v2_ds_manifest_refuses_missing_tampered_and_unexpected_files_before_restore() {
        for (case, change) in ["missing-ach", "altered-ach", "unexpected-label", "altered-save", "bad-manifest"].into_iter().enumerate() {
            let d = dir(&format!("v2-ds-{case}"));
            let (saves, backups) = (d.join("saves"), d.join("backups"));
            let active = saves.join("mark-1.sav");
            std::fs::write(&active, vec![1u8; crate::saves::SAVE_SIZE]).unwrap();
            std::fs::write(active.with_extension("achievements.json"), b"{\"old\":true}").unwrap();
            let id = backup_save(&backups, &saves, "mark-1.sav").unwrap().unwrap();
            let copy = backups.join(&id);
            let marker = copy.with_extension("bundle.json");
            let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&marker).unwrap()).unwrap();
            assert_eq!(json["version"], 2);
            assert_eq!(json["primary"]["file"]["bytes"], crate::saves::SAVE_SIZE);
            assert!(json["sidecars"]["label.json"].is_null());
            assert_eq!(json["sidecars"]["achievements.json"]["sha256"].as_str().unwrap().len(), 64);
            assert!(complete_bundle_backup(&copy));
            std::fs::write(&active, vec![2u8; crate::saves::SAVE_SIZE]).unwrap();
            let ach = b"{\"current\":true}";
            let label = b"{\"name\":\"current\"}";
            std::fs::write(active.with_extension("achievements.json"), ach).unwrap();
            std::fs::write(active.with_extension("label.json"), label).unwrap();
            crate::saves::write_marks(&active, crate::saves::Marks { modified: true, imported: false }).unwrap();
            match change {
                "missing-ach" => std::fs::remove_file(copy.with_extension("achievements.json")).unwrap(),
                "altered-ach" => std::fs::write(copy.with_extension("achievements.json"), b"{\"xx\":true}").unwrap(),
                "unexpected-label" => std::fs::write(copy.with_extension("label.json"), b"{\"name\":\"unexpected\"}").unwrap(),
                "altered-save" => std::fs::write(&copy, vec![9u8; crate::saves::SAVE_SIZE]).unwrap(),
                "bad-manifest" => std::fs::write(&marker, b"{\"version\":99}").unwrap(),
                _ => unreachable!(),
            }
            assert!(!complete_bundle_backup(&copy), "{change}");
            assert!(restore(&backups, &saves, &id).unwrap_err().contains("backups.integrityFailed"), "{change}");
            assert_eq!(list(&backups, "mark-1.sav").len(), 1, "no new safety copy made for an invalid source");
            assert_eq!(std::fs::read(&active).unwrap(), vec![2u8; crate::saves::SAVE_SIZE]);
            assert_eq!(std::fs::read(active.with_extension("achievements.json")).unwrap(), ach);
            assert_eq!(std::fs::read(active.with_extension("label.json")).unwrap(), label);
            assert!(crate::saves::read_marks(&active).modified);
            std::fs::remove_dir_all(d).unwrap();
        }
    }

    #[test]
    fn v2_3ds_manifest_checks_internal_achievements_and_all_relative_files() {
        let d = dir("v2-3ds");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let active = saves.join("ie3ogre");
        std::fs::create_dir_all(active.join("save")).unwrap();
        let dat = active.join("save/ina3O_save.dat");
        std::fs::write(&dat, vec![1u8; crate::saves::SAVE_SIZE]).unwrap();
        std::fs::write(active.join("achievements.json"), b"{\"old\":true}").unwrap();
        let id = backup_dir(&backups, &saves, "ie3ogre").unwrap().unwrap();
        let copy = backups.join(&id);
        let json: serde_json::Value = serde_json::from_slice(&std::fs::read(copy.with_extension("bundle.json")).unwrap()).unwrap();
        assert_eq!(json["primary"]["files"]["save/ina3O_save.dat"]["bytes"], crate::saves::SAVE_SIZE);
        assert!(json["primary"]["files"]["achievements.json"]["sha256"].is_string());
        assert!(complete_bundle_backup(&copy));
        std::fs::write(&dat, vec![2u8; crate::saves::SAVE_SIZE]).unwrap();
        std::fs::write(active.join("achievements.json"), b"{\"current\":true}").unwrap();
        std::fs::remove_file(copy.join("achievements.json")).unwrap();
        assert!(!complete_bundle_backup(&copy));
        assert!(restore(&backups, &saves, &id).is_err());
        assert_eq!(std::fs::read(active.join("achievements.json")).unwrap(), b"{\"current\":true}");
        std::fs::write(copy.join("achievements.json"), b"{\"old\":true}").unwrap();
        assert!(complete_bundle_backup(&copy));
        std::fs::write(copy.join("save/unexpected.dat"), b"unexpected").unwrap();
        assert!(!complete_bundle_backup(&copy));
        assert!(restore(&backups, &saves, &id).is_err());
        assert_eq!(std::fs::read(&dat).unwrap(), vec![2u8; crate::saves::SAVE_SIZE]);
        assert_eq!(list(&backups, "ie3ogre").len(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn v1_constant_marker_is_never_upgraded_in_place_or_used_to_assert_absence() {
        let d = dir("legacy-v1");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let active = saves.join("mark-1.sav");
        let old = backups.join("mark-1/1.sav");
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        let historical = vec![1u8; crate::saves::SAVE_SIZE];
        std::fs::write(&old, &historical).unwrap();
        let legacy_marker = b"ie-recomp-backup-bundle-v1";
        std::fs::write(old.with_extension("bundle.json"), legacy_marker).unwrap();
        std::fs::write(&active, &historical).unwrap();
        assert!(!complete_bundle_backup(&old));
        // Even identical bytes need a *new* verified backup, not a rewrite
        // of a historical marker whose original sidecar presence is unknown.
        let new_id = backup_save(&backups, &saves, "mark-1.sav").unwrap().unwrap();
        assert_ne!(new_id, "mark-1/1.sav");
        assert!(complete_bundle_backup(&backups.join(new_id)));
        assert_eq!(std::fs::read(old.with_extension("bundle.json")).unwrap(), legacy_marker);
        let active_ach = b"{\"progress\":true}";
        let active_label = b"{\"name\":\"Current\"}";
        std::fs::write(&active, vec![2u8; crate::saves::SAVE_SIZE]).unwrap();
        std::fs::write(active.with_extension("achievements.json"), active_ach).unwrap();
        std::fs::write(active.with_extension("label.json"), active_label).unwrap();
        restore(&backups, &saves, "mark-1/1.sav").unwrap();
        assert_eq!(std::fs::read(&active).unwrap(), historical);
        assert_eq!(std::fs::read(active.with_extension("achievements.json")).unwrap(), active_ach);
        assert_eq!(std::fs::read(active.with_extension("label.json")).unwrap(), active_label);
        assert_eq!(std::fs::read(old.with_extension("bundle.json")).unwrap(), legacy_marker);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn orphaned_active_sidecar_is_not_overwritten_using_an_unrelated_old_backup() {
        let d = dir("v2-orphan");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let active = saves.join("mark-1.sav");
        std::fs::write(&active, vec![1u8; crate::saves::SAVE_SIZE]).unwrap();
        std::fs::write(active.with_extension("label.json"), b"{\"name\":\"old\"}").unwrap();
        let id = backup_save(&backups, &saves, "mark-1.sav").unwrap().unwrap();
        std::fs::remove_file(&active).unwrap(); // synthetic interrupted import
        let orphan = b"{\"name\":\"newer orphan\"}";
        std::fs::write(active.with_extension("label.json"), orphan).unwrap();
        assert!(restore(&backups, &saves, &id).is_err());
        assert!(!active.exists());
        assert_eq!(std::fs::read(active.with_extension("label.json")).unwrap(), orphan);
        assert!(complete_bundle_backup(&backups.join(&id)));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn explicit_ds_restore_rolls_back_on_late_sidecar_failure_and_retains_originals_on_success() {
        let d = dir("restore-ds-transaction");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let active = saves.join("mark-1.sav");
        let older = vec![1u8; crate::saves::SAVE_SIZE];
        let newer = vec![2u8; crate::saves::SAVE_SIZE];
        std::fs::write(&active, &older).unwrap();
        std::fs::write(active.with_extension("achievements.json"), b"{\"old\":true}").unwrap();
        std::fs::write(active.with_extension("label.json"), b"{\"name\":\"old\"}").unwrap();
        std::fs::write(active.with_extension("marks.json"), br#"{"modified":false,"imported":true,"randomizer":"older-seed","old-key":7}"#).unwrap();
        let selected = backup_save(&backups, &saves, "mark-1.sav").unwrap().unwrap();
        let ach = b"{\"current\":true}";
        let label = b"{\"name\":\"current\"}";
        let marks = br#"{"modified":true,"imported":false,"randomizer":"current-seed","local-key":"keep"}"#;
        std::fs::write(&active, &newer).unwrap();
        std::fs::write(active.with_extension("achievements.json"), ach).unwrap();
        std::fs::write(active.with_extension("label.json"), label).unwrap();
        std::fs::write(active.with_extension("marks.json"), marks).unwrap();
        let result = crate::cloud::with_restore_failure_after_original_move(1, || restore(&backups, &saves, &selected));
        assert!(result.is_err());
        assert_eq!(std::fs::read(&active).unwrap(), newer);
        assert_eq!(std::fs::read(active.with_extension("achievements.json")).unwrap(), ach);
        assert_eq!(std::fs::read(active.with_extension("label.json")).unwrap(), label);
        assert_eq!(std::fs::read(active.with_extension("marks.json")).unwrap(), marks);
        crate::cloud::recover_pending_bundle(&saves).unwrap();
        let anchor = backups.join(&list(&backups, "mark-1.sav")[0].id);
        assert!(complete_bundle_backup(&anchor));
        restore(&backups, &saves, &selected).unwrap();
        assert_eq!(std::fs::read(&active).unwrap(), older);
        assert_eq!(std::fs::read(active.with_extension("achievements.json")).unwrap(), b"{\"old\":true}");
        let merged: serde_json::Value = serde_json::from_slice(&std::fs::read(active.with_extension("marks.json")).unwrap()).unwrap();
        assert_eq!(merged["modified"], true);
        assert_eq!(merged["imported"], true);
        assert_eq!(merged["randomizer"], "older-seed");
        assert_eq!(merged["local-key"], "keep");
        assert_eq!(merged["old-key"], 7);
        for bytes in [newer.as_slice(), ach.as_slice(), label.as_slice(), marks.as_slice()] { assert!(retained_contains(&anchor.with_extension("retained"), bytes)); }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn explicit_3ds_restore_rolls_back_folder_on_label_failure_and_preserves_both_history_generations() {
        let d = dir("restore-3ds-transaction");
        let (saves, backups) = (d.join("saves"), d.join("backups"));
        let folder = saves.join("ie3ogre");
        let dat = folder.join("save/ina3O_save.dat");
        let history_path = "save-backups/20261225-100000/save/ina3O_save.dat";
        let history = folder.join(history_path);
        std::fs::create_dir_all(dat.parent().unwrap()).unwrap();
        std::fs::create_dir_all(history.parent().unwrap()).unwrap();
        let older = vec![1u8; crate::saves::SAVE_SIZE];
        let newer = vec![2u8; crate::saves::SAVE_SIZE];
        std::fs::write(&dat, &older).unwrap();
        std::fs::write(&history, b"older history").unwrap();
        std::fs::write(folder.join("achievements.json"), b"{\"old\":true}").unwrap();
        std::fs::write(folder.with_extension("label.json"), b"{\"name\":\"old\"}").unwrap();
        let selected = backup_dir(&backups, &saves, "ie3ogre").unwrap().unwrap();
        std::fs::write(&dat, &newer).unwrap();
        std::fs::write(&history, b"newer collision").unwrap();
        std::fs::write(folder.join("achievements.json"), b"{\"current\":true}").unwrap();
        let label = b"{\"name\":\"current\"}";
        std::fs::write(folder.with_extension("label.json"), label).unwrap();
        let result = crate::cloud::with_restore_failure_after_original_move(1, || restore(&backups, &saves, &selected));
        assert!(result.is_err());
        assert_eq!(std::fs::read(&dat).unwrap(), newer);
        assert_eq!(std::fs::read(&history).unwrap(), b"newer collision");
        assert_eq!(std::fs::read(folder.join("achievements.json")).unwrap(), b"{\"current\":true}");
        assert_eq!(std::fs::read(folder.with_extension("label.json")).unwrap(), label);
        crate::cloud::recover_pending_bundle(&saves).unwrap();
        let anchor = backups.join(&list(&backups, "ie3ogre")[0].id);
        restore(&backups, &saves, &selected).unwrap();
        assert_eq!(std::fs::read(&dat).unwrap(), older);
        assert_eq!(std::fs::read(&history).unwrap(), b"older history");
        let other_history = folder.join("save-backups/20261225-100000-kept-2/save/ina3O_save.dat");
        assert_eq!(std::fs::read(other_history).unwrap(), b"newer collision");
        assert!(retained_contains(&anchor.with_extension("retained"), &newer));
        assert!(retained_contains(&anchor.with_extension("retained"), b"newer collision"));
        assert!(retained_contains(&anchor.with_extension("retained"), label));
        std::fs::remove_dir_all(d).unwrap();
    }
}
