//! The saves on this computer: read, copied, checked, written; IE3 keeps a folder per edition.

use super::*;

pub(super) fn ie3_version_for_stem(stem: &str) -> Option<&'static cartridge::Version> {
    cartridge::versions()
        .iter()
        .find(|v| v.is_3ds() && v.game == "ie3" && v.stem == stem)
}

pub(super) fn ie3_preferred_filename_for_stem(stem: &str) -> Option<&'static str> {
    if let Some(v) = ie3_version_for_stem(stem) {
        return saves::ie3_save_filename(v.code);
    }
    let lower = stem.to_ascii_lowercase();
    if lower.starts_with("ie3ogre") {
        Some("ina3O_save.dat")
    } else if lower.starts_with("ie3bomb") {
        Some("ina3B_save.dat")
    } else if lower.starts_with("ie3spark") {
        Some("ina3S_save.dat")
    } else {
        None
    }
}

pub(super) fn ie3_target_filename(folder: &Path, local_id: &str) -> &'static str {
    if let Some(preferred) = ie3_preferred_filename_for_stem(local_id) {
        return preferred;
    }
    for candidate in ["ina3O_save.dat", "ina3B_save.dat", "ina3S_save.dat"] {
        if folder
            .join("save")
            .join(candidate)
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_file())
        {
            return candidate;
        }
    }
    "ina3O_save.dat"
}

/// Locates an IE3 3DS `ina3{O,B,S}_save.dat` inside `<folder>/save/` (preferred) or `<folder>/`.
/// Never follows symlinks.
pub(super) fn find_ie3_dat_file(folder: &Path, local_id: &str) -> Option<PathBuf> {
    if !folder.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()) {
        return None;
    }
    let mut names: Vec<&str> = Vec::with_capacity(3);
    if let Some(preferred) = ie3_preferred_filename_for_stem(local_id) {
        names.push(preferred);
    }
    for fallback in ["ina3O_save.dat", "ina3B_save.dat", "ina3S_save.dat"] {
        if !names.contains(&fallback) {
            names.push(fallback);
        }
    }
    for dir in [folder.join("save"), folder.to_path_buf()] {
        for name in &names {
            let p = dir.join(name);
            if p.symlink_metadata().is_ok_and(|m| m.file_type().is_file()) {
                return Some(p);
            }
        }
    }
    None
}

pub(super) fn local_save_exists(group: &str, saves_dir: &Path, local_id: &str) -> bool {
    if !saves::valid_name(local_id) {
        return false;
    }
    if is_3ds_group(group) {
        find_ie3_dat_file(&saves_dir.join(local_id), local_id).is_some()
    } else {
        saves_dir
            .join(local_id)
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_file())
    }
}

/// Removes console secure-value anti-tamper markers so the 3DS engine loads cloud-synced saves cleanly.
pub(super) fn strip_3ds_secure_values(folder: &Path) {
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("save_secure_value_")
                && entry.file_type().is_ok_and(|ft| ft.is_file())
            {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

pub(super) fn backup_local_save(
    group: &str,
    backups_dir: &Path,
    saves_dir: &Path,
    local_id: &str,
) -> Result<Option<String>, String> {
    if !saves::valid_name(local_id) {
        return Err(api_err("cloud.errors.invalidLocalSave", "Invalid save file name"));
    }
    if is_3ds_group(group) {
        backups::backup_dir(backups_dir, saves_dir, local_id)
    } else {
        backups::backup_save(backups_dir, saves_dir, local_id)
    }
}

pub(super) fn free_3ds_folder_name(saves_dir: &Path, base: &str) -> Result<String, String> {
    let stem = crate::saves_3ds::version_of_id(base).map(|v| v.stem).unwrap_or(base);
    let backups = saves_dir.with_file_name("backups");
    (1..=10000).map(|n| format!("{stem}-{n}")).find(|name| {
        let folder = saves_dir.join(name);
        [folder.clone(), folder.with_extension("label.json"), saves::marks_of(&folder), backups.join(name)].iter()
            .all(|p| p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound))
    }).ok_or_else(|| api_err_with("cloud.errors.storageFailed", &[("detail", "no_free_folder".into())], "Could not choose a free local save folder"))
}

pub(super) fn copy_regular_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        let cur = if rel.as_os_str().is_empty() {
            from.to_path_buf()
        } else {
            from.join(&rel)
        };
        for entry in std::fs::read_dir(&cur)? {
            let entry = entry?;
            let ft = entry.file_type()?;
            if ft.is_symlink() {
                continue;
            }
            let child_rel = rel.join(entry.file_name());
            if ft.is_dir() {
                std::fs::create_dir_all(to.join(&child_rel))?;
                stack.push(child_rel);
            } else if ft.is_file() {
                let dst = to.join(&child_rel);
                if let Some(parent) = dst.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(entry.path(), dst)?;
            }
        }
    }
    Ok(())
}

/// A complete verified backup protects every synced file, including the
/// exact absence/presence of sidecars. A legacy or incomplete SAV-only copy
/// is never accepted as permission to replace a bundle.
pub(super) fn backup_verified_bundle(group: &str, backups_dir: &Path, saves_dir: &Path, id: &str, expected: &BundleHashes, marks: saves::Marks) -> Result<(Option<String>, PathBuf), String> {
    let made = backup_local_save(group, backups_dir, saves_dir, id)?;
    let candidates: Vec<String> = match &made { Some(id) => vec![id.clone()], None => backups::list(backups_dir, id).into_iter().map(|copy| copy.id).collect() };
    for id in candidates {
        let copy = backups_dir.join(id);
        if !backups::complete_bundle_backup(&copy) { continue; }
        let (Some(dir), Some(name)) = (copy.parent(), copy.file_name().and_then(|n| n.to_str())) else { continue; };
        if read_local_snapshot(group, dir, name).is_ok_and(|s| s.hashes == *expected && s.marks.merge(marks) == s.marks) {
            return Ok((made, copy));
        }
    }
    Err(api_err_with("cloud.errors.storageFailed", &[("detail", "backup_not_verified".into())], "Could not verify complete local safety copy"))
}

/// Duplicates a 3DS save folder (`saves/<stem>/` plus sibling marks and label) for `keep_both`.
pub(super) fn duplicate_3ds_folder(saves_dir: &Path, local_id: &str) -> Result<String, String> {
    if !saves::valid_name(local_id) {
        return Err(api_err("cloud.errors.invalidLocalSave", "Invalid save file name"));
    }
    let from = saves_dir.join(local_id);
    if !from.symlink_metadata().is_ok_and(|m| m.file_type().is_dir()) {
        return Err(api_err("cloud.errors.invalidLocalSave", "Local 3DS save folder does not exist"));
    }
    let copy_id = free_3ds_folder_name(saves_dir, local_id)?;
    let to = saves_dir.join(&copy_id);
    copy_regular_tree(&from, &to).map_err(|e| {
        let _ = std::fs::remove_dir_all(&to);
        api_err_with("cloud.errors.storageFailed", &[("detail", e.to_string())], &e.to_string())
    })?;
    for ext in ["marks.json", "label.json"] {
        let sibling = from.with_extension(ext);
        if sibling.symlink_metadata().is_ok_and(|m| m.file_type().is_file()) {
            std::fs::copy(&sibling, to.with_extension(ext)).map_err(|e| api_err_with("cloud.errors.storageFailed", &[("detail", e.to_string())], "Could not duplicate local sidecar"))?;
        }
    }
    Ok(copy_id)
}

pub(super) fn duplicate_local_save(group: &str, saves_dir: &Path, local_id: &str) -> Result<String, String> {
    if is_3ds_group(group) {
        duplicate_3ds_folder(saves_dir, local_id)
    } else {
        saves::duplicate(saves_dir, local_id)
    }
}

pub(super) fn is_3ds_edition_installed(data_dir: &Path, stem: &str) -> bool {
    let cart_dir = data_dir.join("cartridge");
    data_dir.join(format!("{stem}.ini")).is_file()
        || cart_dir.join(format!("{stem}.3ds")).is_file()
        || cart_dir.join(format!("{stem}.3ds.path")).is_file()
}

pub(super) fn choose_3ds_local_id(
    data_dir: &Path,
    saves_dir: &Path,
    state: &SyncState,
    remote: &RemoteSave,
    preferred: Option<&str>,
) -> Result<String, String> {
    // Free: nothing of another save there, on this computer or in the cloud.
    let is_unlinked = |stem: &str| {
        let (ach, label) = sidecar_paths(&remote.group, saves_dir, stem);
        !local_save_exists(&remote.group, saves_dir, stem) && [ach, label, saves::marks_of(&saves_dir.join(stem))].iter().all(|p| p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)) && state
            .link_for_local(&remote.group, stem)
            .is_none_or(|l| l.remote_id == remote.id)
    };
    let preferred = preferred.filter(|s| ie3_version_for_stem(s).is_some());
    if let Some(stem) = preferred.filter(|s| is_unlinked(s)) {
        return Ok(stem.to_string());
    }
    let label = remote.label.trim();
    // Another save is in the way: beside it (saves_3ds.rs), never over it. The edition is the one
    // an unnamed save's label says, else the one played.
    if let Some(v) = crate::saves_3ds::version_of_id(label) {
        return if is_unlinked(v.stem) { Ok(v.stem.to_string()) } else { free_3ds_folder_name(saves_dir, v.stem) };
    }
    if let Some(stem) = preferred {
        return free_3ds_folder_name(saves_dir, stem);
    }
    if let Some(&stem) = IE3_CANONICAL_STEMS
        .iter()
        .find(|&&s| is_3ds_edition_installed(data_dir, s) && is_unlinked(s))
    {
        return Ok(stem.to_string());
    }
    if let Some(&stem) = IE3_CANONICAL_STEMS.iter().find(|&&s| is_unlinked(s)) {
        return Ok(stem.to_string());
    }
    free_3ds_folder_name(saves_dir, "ie3ogre")
}

/// Validates IE3 3DS container flags and extra block size to match `ie-recomp-server`'s `ie-save::ie3`.
pub(super) fn validate_ie3_cloud_container(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() != saves::SAVE_SIZE {
        return Err(api_err_with(
            "cloud.errors.invalidFile",
            &[("detail", "bad_size".into())],
            "Only 64 KiB save files can be synced to the cloud",
        ));
    }
    let has_extra = bytes[0x25];
    if has_extra > 1 {
        return Err(api_err_with(
            "cloud.errors.invalidFile",
            &[("detail", "bad_container".into())],
            "This save cannot be synced (invalid container flags)",
        ));
    }
    if has_extra == 1 {
        let extra_size = u32::from_le_bytes([bytes[0x98], bytes[0x99], bytes[0x9A], bytes[0x9B]]);
        if extra_size != 0 && extra_size != IE3_EXTRA_SIZE {
            return Err(api_err_with(
                "cloud.errors.invalidFile",
                &[("detail", "bad_container".into())],
                "This save cannot be synced (invalid extra block size)",
            ));
        }
    }
    Ok(())
}

pub(super) fn sidecar_paths(group: &str, saves_dir: &Path, id: &str) -> (PathBuf, PathBuf) {
    let target = saves_dir.join(id);
    (if is_3ds_group(group) { target.join("achievements.json") } else { target.with_extension("achievements.json") }, target.with_extension("label.json"))
}

fn read_optional_sidecar(path: &Path, max: usize) -> Result<Option<Vec<u8>>, String> {
    let m = match path.symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(api_err_with("cloud.errors.readFailed", &[("detail", e.to_string())], "Could not read local sidecar")),
    };
    if !m.file_type().is_file() || m.len() == 0 || m.len() > max as u64 {
        return Err(api_err("cloud.errors.invalidSidecar", "Local sidecar is invalid or too large"));
    }
    let bytes = super::transaction::optional_file_bounded(path, max).map_err(|e| api_err_with("cloud.errors.readFailed", &[("detail", e.to_string())], "Could not read local sidecar"))?.ok_or_else(|| api_err("cloud.errors.conflictChanged", "Local sidecar disappeared during read"))?;
    if bytes.is_empty() || bytes.len() > max { return Err(api_err("cloud.errors.invalidSidecar", "Local sidecar is invalid or too large")); }
    Ok(Some(bytes))
}

struct CheckedSidecars { achievements: Option<(Vec<u8>, String)>, label: Option<(Vec<u8>, String)>, label_name: Option<String> }
fn checked_sidecars(ach_path: &Path, label_path: &Path) -> Result<CheckedSidecars, String> {
    let invalid = || api_err("cloud.errors.invalidSidecar", "Local sidecar is not valid for cloud sync");
    let achievements = read_optional_sidecar(ach_path, MAX_ACHIEVEMENTS_BYTES)?.map(|b| {
        if !serde_json::from_slice::<serde_json::Value>(&b).is_ok_and(|v| v.is_object()) { return Err(invalid()); }
        let sha = sha256_hex(&b); Ok((b, sha))
    }).transpose()?;
    let mut label_name = None;
    let label = read_optional_sidecar(label_path, MAX_LABEL_BYTES)?.map(|b| {
        let parsed: saves::Label = serde_json::from_slice(&b).map_err(|_| invalid())?;
        if parsed.name.as_ref().is_some_and(|n| n.chars().count() > 40 || n.chars().any(char::is_control)) { return Err(invalid()); }
        label_name = parsed.name;
        let sha = sha256_hex(&b); Ok((b, sha))
    }).transpose()?;
    Ok(CheckedSidecars { achievements, label, label_name })
}

pub(super) struct LocalSnapshot { pub hashes: BundleHashes, pub mtime: u64, pub summary: saves::Summary, pub marks: saves::Marks }
pub(super) fn read_local_snapshot(group: &str, saves_dir: &Path, id: &str) -> Result<LocalSnapshot, String> {
    let (sav, mtime, summary, marks) = read_local_sha_and_meta(group, saves_dir, id)?;
    let (ach, label) = sidecar_paths(group, saves_dir, id);
    let side = checked_sidecars(&ach, &label)?;
    Ok(LocalSnapshot { hashes: BundleHashes { sav: Some(sav), achievements: side.achievements.map(|(_, h)| h), label: side.label.map(|(_, h)| h) }, mtime, summary, marks })
}

pub(super) struct LocalSaveBundle {
    pub(super) sav_bytes: Vec<u8>,
    pub(super) sav_sha256: String,
    pub(super) summary: saves::Summary,
    pub(super) mtime_ms: u64,
    pub(super) marks: saves::Marks,
    pub(super) achievements: Option<(Vec<u8>, String)>,
    pub(super) label: Option<(Vec<u8>, String)>,
    pub(super) label_name: Option<String>,
}

impl LocalSaveBundle {
    pub(super) fn hashes(&self) -> BundleHashes { BundleHashes { sav: Some(self.sav_sha256.clone()), achievements: self.achievements.as_ref().map(|(_, h)| h.clone()), label: self.label.as_ref().map(|(_, h)| h.clone()) } }
}

pub(super) fn read_local_bundle(group: &str, saves_dir: &Path, local_id: &str) -> Result<LocalSaveBundle, String> {
    if !saves::valid_name(local_id) {
        return Err(api_err("cloud.errors.invalidLocalSave", "Invalid save file name"));
    }
    let (dat_path, marks_target, ach_path, label_path) = if is_3ds_group(group) {
        let folder = saves_dir.join(local_id);
        let dat = find_ie3_dat_file(&folder, local_id).ok_or_else(|| {
            api_err_with(
                "cloud.errors.readFailed",
                &[("detail", "not_found".into())],
                "Could not find an IE3 3DS save file in this edition folder",
            )
        })?;
        let ach = folder.join("achievements.json");
        let lbl = folder.with_extension("label.json");
        (dat, folder, ach, lbl)
    } else {
        let path = saves_dir.join(local_id);
        if !path.symlink_metadata().is_ok_and(|m| m.file_type().is_file()) {
            return Err(api_err_with(
                "cloud.errors.readFailed",
                &[("detail", "not_found".into())],
                "Could not read local save file",
            ));
        }
        let ach = path.with_extension("achievements.json");
        let lbl = path.with_extension("label.json");
        (path.clone(), path, ach, lbl)
    };

    let sav_bytes = read_cloud_sav_bytes(&dat_path)?;
    if is_3ds_group(group) && sav_bytes.iter().all(|&b| b == 0) {
        return Err(api_err_with(
            "cloud.errors.invalidFile",
            &[("detail", "never_saved".into())],
            "This save cannot be synced (empty or invalid checksum)",
        ));
    }
    let summary = saves::read(&sav_bytes);
    if !summary.valid || summary.empty || summary.unknown {
        let detail = if summary.valid && summary.empty && !summary.unknown {
            "never_saved"
        } else {
            "invalid_save"
        };
        return Err(api_err_with(
            "cloud.errors.invalidFile",
            &[("detail", detail.into())],
            "This save cannot be synced (empty or invalid checksum)",
        ));
    }
    if summary.code == "IE3" {
        validate_ie3_cloud_container(&sav_bytes)?;
    }
    let mtime_ms = std::fs::metadata(&dat_path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let marks = read_cloud_marks(&marks_target)?;
    let sav_sha256 = sha256_hex(&sav_bytes);

    let CheckedSidecars { achievements, label, label_name } = checked_sidecars(&ach_path, &label_path)?;

    Ok(LocalSaveBundle {
        sav_bytes,
        sav_sha256,
        summary,
        mtime_ms,
        marks,
        achievements,
        label,
        label_name,
    })
}

fn read_cloud_sav_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let bad_size = || api_err_with("cloud.errors.invalidFile", &[("detail", "bad_size".into())], "Only 64 KiB save files can be synced to the cloud");
    let read_error = |e: std::io::Error| api_err_with("cloud.errors.readFailed", &[("detail", e.to_string())], "Could not read local save");
    let meta = path.symlink_metadata().map_err(read_error)?;
    if !meta.file_type().is_file() { return Err(api_err("cloud.errors.invalidFile", "Local save is not a regular file")); }
    if meta.len() != saves::SAVE_SIZE as u64 { return Err(bad_size()); }
    let bytes = super::transaction::optional_file_bounded(path, saves::SAVE_SIZE).map_err(read_error)?.ok_or_else(|| api_err("cloud.errors.conflictChanged", "Local save disappeared during read"))?;
    if bytes.len() != saves::SAVE_SIZE { return Err(bad_size()); }
    Ok(bytes)
}

pub(super) fn read_local_sha_and_meta(
    group: &str,
    saves_dir: &Path,
    local_id: &str,
) -> Result<(String, u64, saves::Summary, saves::Marks), String> {
    if !saves::valid_name(local_id) { return Err(api_err("cloud.errors.invalidLocalSave", "Invalid save file name")); }
    let (dat_path, marks_target) = if is_3ds_group(group) {
        let folder = saves_dir.join(local_id);
        let dat = find_ie3_dat_file(&folder, local_id).ok_or_else(|| api_err_with("cloud.errors.readFailed", &[("detail", "not_found".into())], "Could not find an IE3 save"))?;
        (dat, folder)
    } else {
        let path = saves_dir.join(local_id);
        (path.clone(), path)
    };
    let bytes = read_cloud_sav_bytes(&dat_path)?;
    let sha = sha256_hex(&bytes);
    let summary = saves::read(&bytes);
    let mtime_ms = std::fs::metadata(&dat_path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let marks = read_cloud_marks(&marks_target)?;
    Ok((sha, mtime_ms, summary, marks))
}

// Cloud operations must not turn malformed or oversize marks into a clean
// save. Preserve unknown local keys (including the randomizer) on writes.
fn read_cloud_marks(target: &Path) -> Result<saves::Marks, String> {
    let Some(bytes) = super::transaction::optional_file(&saves::marks_of(target)).map_err(|e| api_err_with("cloud.errors.readFailed", &[("detail", e.to_string())], "Could not read local marks"))? else { return Ok(saves::Marks::default()); };
    let invalid = || api_err("cloud.errors.invalidSidecar", "Local marks are malformed");
    let raw: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if !raw.is_object() { return Err(invalid()); }
    serde_json::from_value(raw).map_err(|_| invalid())
}
