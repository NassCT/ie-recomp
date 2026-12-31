//! Bringing a cloud save back.

use super::*;

/// Downloads a remote cloud save into `<data>/saves/`, backing up any existing local save first
/// and returning an explicit `SyncConflict` if both sides diverged.
pub fn pull_save(
    data_dir: &Path,
    base_url: &str,
    group: &str,
    remote_id: &str,
) -> Result<PullResult, String> {
    pull_save_for(data_dir, base_url, group, remote_id, None)
}

/// Same as [`pull_save`], optionally targeting a specific 3DS edition folder stem (e.g. `"ie3bomb"`)
/// when pulling an unlinked `"ie3-eu"` cloud save onto a device.
pub fn pull_save_for(
    data_dir: &Path,
    base_url: &str,
    group: &str,
    remote_id: &str,
    preferred_local_id: Option<&str>,
) -> Result<PullResult, String> {
    if !valid_group(group) {
        return Err(api_err(
            "cloud.errors.unsupportedGame",
            "Cloud saves are available for European IE1, IE2, and IE3 saves",
        ));
    }
    super::recover_pending_bundle(&data_dir.join("saves"))?;
    let remote = get_remote_save(data_dir, base_url, remote_id)?;
    if remote.group != group {
        return Err(api_err("cloud.errors.wrongGroup", "This save belongs to another game group"));
    }
    let Some(head) = &remote.head else {
        return Err(api_err("cloud.errors.emptyRemote", "This cloud save has no uploaded version yet"));
    };
    let saves_dir = data_dir.join("saves");
    let backups_dir = data_dir.join("backups");
    let mut state = load_sync_state(data_dir);
    let remote_marks = saves::Marks {
        modified: remote.modified || head.modified,
        imported: remote.imported || head.imported,
    };

    if let Some(link) = state.link_for_remote(remote_id).cloned() {
        if local_save_exists(group, &saves_dir, &link.local_id) {
            let local = read_local_snapshot(group, &saves_dir, &link.local_id)?;
            let difference = divergence(&link, &local.hashes, head);
            if difference == Divergence::Synced {
                if local.marks.merge(remote_marks) != local.marks {
                    apply_confirmed_marks(group, data_dir, &saves_dir, &link.local_id, &local.hashes, remote_marks)?;
                }
                state.upsert_link(sync_point(&remote, &link.local_id, head));
                save_sync_state(data_dir, &state)?;
                return Ok(PullResult { status: "up_to_date".into(), save_id: remote.id, local_id: link.local_id,
                    version_id: Some(head.id.clone()), backup_id: None, conflict: None });
            }
            // Bulk sync pulls only remote-ahead bundles. A manual pull of a
            // local-ahead copy, any concurrent divergence, or remote absence
            // of a present local sidecar requires explicit player review.
            if difference != Divergence::RemoteAhead || removal_review(&local.hashes, head) {
                let conflict = build_conflict(&remote.group, &remote.id, snapshot_side(&link.local_id, local), remote_marks, head);
                return Ok(PullResult { status: "conflict".into(), save_id: remote.id, local_id: link.local_id,
                    version_id: Some(head.id.clone()), backup_id: None, conflict: Some(conflict) });
            }
            // Fetch everything before touching local files. Revalidate exact
            // local and remote bundles and the link after the network round.
            let bytes = get_blob(data_dir, base_url, "sav", &head.sav_sha256)?;
            validate_downloaded_save(group, &bytes)?;
            let sidecars = download_sidecars(data_dir, base_url, head)?;
            let latest = get_remote_save(data_dir, base_url, remote_id)?;
            if latest.group != group || latest.id != remote.id || !latest.head.as_ref().is_some_and(|h| h.id == head.id && h.seq == head.seq && remote_hashes(h) == remote_hashes(head)) {
                return Err(api_err("cloud.errors.conflictChanged", "Cloud version changed during download"));
            }
            let current = read_local_snapshot(group, &saves_dir, &link.local_id)?;
            if current.hashes != local.hashes { return Err(api_err("cloud.errors.conflictChanged", "Local bundle changed during download")); }
            state = load_sync_state(data_dir);
            if state.link_for_remote(remote_id) != Some(&link) || state.link_for_local(group, &link.local_id) != Some(&link) { return Err(api_err("cloud.errors.conflictChanged", "Cloud link changed during download")); }
            let (backup_id, backup_anchor) = backup_verified_bundle(group, &backups_dir, &saves_dir, &link.local_id, &current.hashes, current.marks)?;
            let final_remote = get_remote_save(data_dir, base_url, remote_id)?;
            let final_head = final_remote.head.as_ref().filter(|h| h.id == head.id && h.seq == head.seq && remote_hashes(h) == remote_hashes(head))
                .filter(|_| final_remote.group == group && final_remote.id == remote.id)
                .ok_or_else(|| api_err("cloud.errors.conflictChanged", "Cloud version changed before applying download"))?;
            let final_local = read_local_snapshot(group, &saves_dir, &link.local_id)?;
            if final_local.hashes != current.hashes { return Err(api_err("cloud.errors.conflictChanged", "Local bundle changed before applying download")); }
            state = load_sync_state(data_dir);
            if state.link_for_remote(remote_id) != Some(&link) || state.link_for_local(group, &link.local_id) != Some(&link) { return Err(api_err("cloud.errors.conflictChanged", "Cloud link changed before applying download")); }
            write_prepared_save(group, &saves_dir, &link.local_id, &bytes, &sidecars, final_local.marks.merge(remote_marks).merge(super::conflict::remote_marks(&final_remote, final_head)), Some((&final_local.hashes, &backup_anchor)), false)?;
            state.upsert_link(sync_point(&remote, &link.local_id, head));
            save_sync_state(data_dir, &state)?;
            return Ok(PullResult { status: "downloaded".into(), save_id: remote.id, local_id: link.local_id,
                version_id: Some(head.id.clone()), backup_id, conflict: None });
        }
    }

    // Fresh download onto this device: download & verify first, then choose a local slot/folder.
    let sav_bytes = get_blob(data_dir, base_url, "sav", &head.sav_sha256)?;
    validate_downloaded_save(group, &sav_bytes)?;
    let sidecars = download_sidecars(data_dir, base_url, head)?;
    std::fs::create_dir_all(&saves_dir).map_err(|e| {
        api_err_with("cloud.errors.storageFailed", &[("detail", e.to_string())], &e.to_string())
    })?;

    let (local_id, backup_id) = if is_3ds_group(group) {
        let local_id = choose_3ds_local_id(data_dir, &saves_dir, &state, &remote, preferred_local_id)?;
        let backup_id = if saves_dir.join(&local_id).is_dir() {
            backups::backup_dir(&backups_dir, &saves_dir, &local_id)?
        } else {
            None
        };
        (local_id, backup_id)
    } else {
        let summary = saves::read(&sav_bytes);
        let base_hint = if !summary.player.is_empty() {
            saves::file_name_for(&summary.player)
        } else if !remote.label.is_empty() {
            saves::file_name_for(&remote.label)
        } else {
            "cloud".to_string()
        };
        (free_cloud_ds_name(&saves_dir, &base_hint)?, None)
    };

    write_prepared_save(group, &saves_dir, &local_id, &sav_bytes, &sidecars, remote_marks, None, false)?;
    state.upsert_link(SyncLink {
        group: remote.group.clone(),
        local_id: local_id.clone(),
        remote_id: remote.id.clone(),
        last_version_id: Some(head.id.clone()),
        last_sav_sha256: Some(head.sav_sha256.clone()),
        last_achievements_sha256: head.achievements_sha256.clone(),
        last_label_sha256: head.label_sha256.clone(),
        synced_at: now_ms(),
    });
    save_sync_state(data_dir, &state)?;
    Ok(PullResult {
        status: "downloaded".into(),
        save_id: remote.id,
        local_id,
        version_id: Some(head.id.clone()),
        backup_id,
        conflict: None,
    })
}

fn sync_point(remote: &RemoteSave, local_id: &str, head: &CloudVersion) -> SyncLink {
    SyncLink { group: remote.group.clone(), local_id: local_id.into(), remote_id: remote.id.clone(), last_version_id: Some(head.id.clone()), last_sav_sha256: Some(head.sav_sha256.clone()), last_achievements_sha256: head.achievements_sha256.clone(), last_label_sha256: head.label_sha256.clone(), synced_at: now_ms() }
}

/// Avoid an orphaned sidecar taking a fresh download's name.
fn free_cloud_ds_name(dir: &Path, base: &str) -> Result<String, String> {
    let base = if base.is_empty() { "save" } else { base };
    (1..=10000).map(|n| format!("{base}-{n}.sav")).find(|name| {
        let file = dir.join(name);
        let (ach, label) = sidecar_paths("ie2-eu", dir, name);
        [file.clone(), ach, label, saves::marks_of(&file)].iter().all(|p| p.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound))
    }).ok_or_else(|| api_err_with("cloud.errors.storageFailed", &[("detail", "no_free_name".into())], "Could not choose a free local save name"))
}

pub(super) fn validate_downloaded_save(group: &str, sav_bytes: &[u8]) -> Result<(), String> {
    if sav_bytes.len() != saves::SAVE_SIZE {
        return Err(api_err_with(
            "cloud.errors.invalidFile",
            &[("detail", "bad_size".into())],
            "Downloaded cloud save has unexpected size",
        ));
    }
    if is_3ds_group(group) {
        let summary = saves::read_ie3(sav_bytes);
        if !summary.valid || summary.empty || summary.unknown {
            return Err(api_err_with(
                "cloud.errors.invalidFile",
                &[("detail", "invalid_save".into())],
                "Downloaded IE3 3DS cloud save is empty or invalid",
            ));
        }
        validate_ie3_cloud_container(sav_bytes)?;
    }
    Ok(())
}

/// Download every sidecar before the first local write, so an unavailable blob never leaves
/// the save replaced with its associated files still on the previous version.
pub(super) struct DownloadedSidecars {
    pub(super) achievements: Option<Vec<u8>>,
    pub(super) label: Option<Vec<u8>>,
}

pub(super) fn download_sidecars(data_dir: &Path, base_url: &str, head: &CloudVersion) -> Result<DownloadedSidecars, String> {
    let achievements = head.achievements_sha256.as_deref()
        .map(|sha| get_blob(data_dir, base_url, "achievements", sha)).transpose()?;
    let label = head.label_sha256.as_deref()
        .map(|sha| get_blob(data_dir, base_url, "label", sha)).transpose()?;
    Ok(DownloadedSidecars { achievements, label })
}

/// A mark-only response is still a local write. Use the same verified
/// transaction instead of truncating the marks file if a disk write fails.
pub(super) fn apply_confirmed_marks(group: &str, data_dir: &Path, saves_dir: &Path, id: &str, expected: &BundleHashes, marks: saves::Marks) -> Result<(), String> {
    let bundle = read_local_bundle(group, saves_dir, id)?;
    if bundle.hashes() != *expected { return Err(api_err("cloud.errors.conflictChanged", "Local bundle changed before applying cloud marks")); }
    if bundle.marks.merge(marks) == bundle.marks { return Ok(()); }
    let (_, anchor) = backup_verified_bundle(group, &data_dir.join("backups"), saves_dir, id, expected, bundle.marks)?;
    let sidecars = DownloadedSidecars { achievements: bundle.achievements.map(|(b, _)| b), label: bundle.label.map(|(b, _)| b) };
    write_prepared_save(group, saves_dir, id, &bundle.sav_bytes, &sidecars, marks, Some((expected, &anchor)), false)
}

/// Installs a checked, already downloaded version without any further network requests.
#[allow(clippy::too_many_arguments)]
pub(super) fn write_prepared_save(
    group: &str,
    saves_dir: &Path,
    local_id: &str,
    sav_bytes: &[u8],
    sidecars: &DownloadedSidecars,
    remote_marks: saves::Marks,
    reviewed: Option<(&BundleHashes, &Path)>,
    explicit_absence: bool,
) -> Result<(), String> {
    use super::transaction::{self, Change};
    let target = saves_dir.join(local_id);
    let target_dat = if is_3ds_group(group) {
        // Replace the exact existing .dat (including the older folder-root layout).
        find_ie3_dat_file(&target, local_id).unwrap_or_else(|| target.join("save").join(ie3_target_filename(&target, local_id)))
    } else { target.clone() };
    let (ach_path, label_path) = sidecar_paths(group, saves_dir, local_id);
    let (expected, anchor) = match reviewed {
        Some((hashes, anchor)) => {
            let (Some(dir), Some(id)) = (anchor.parent(), anchor.file_name().and_then(|n| n.to_str())) else { return Err(api_err("cloud.errors.conflictChanged", "Invalid safety copy")); };
            if !backups::complete_bundle_backup(anchor) || !read_local_snapshot(group, dir, id).is_ok_and(|s| s.hashes == *hashes) {
                return Err(api_err("cloud.errors.conflictChanged", "Complete safety copy changed before applying cloud version"));
            }
            (hashes.clone(), Some(anchor))
        }
        None => (BundleHashes::default(), None),
    };
    if (!explicit_absence || anchor.is_none()) && ((sidecars.achievements.is_none() && expected.achievements.is_some()) || (sidecars.label.is_none() && expected.label.is_some())) {
        return Err(api_err("cloud.errors.conflictChanged", "Existing local sidecar needs explicit review before applying an absent remote sidecar"));
    }
    let sav_changed = expected.sav.as_deref() != Some(sha256_hex(sav_bytes).as_str());
    let mut changes = vec![
        Change { target: target_dat, expected_old: expected.sav, new_bytes: Some(sav_bytes.to_vec()) },
        Change { target: ach_path, expected_old: expected.achievements, new_bytes: sidecars.achievements.clone() },
        Change { target: label_path, expected_old: expected.label, new_bytes: sidecars.label.clone() },
    ];
    // Permanent marks join the same transaction. Preserve local-only keys such
    // as the randomizer seed, and never replace an unreadable marks file.
    let marks_path = saves::marks_of(&target);
    let raw = transaction::optional_file(&marks_path).map_err(|e| api_err_with("cloud.errors.storageFailed", &[("detail", e.to_string())], "Could not read local marks"))?;
    let current_marks = saves::read_marks(&target);
    let merged = current_marks.merge(remote_marks);
    let imported = |bytes: &[u8]| serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|v| v.get(crate::migrate::IMPORTED_SHA).is_some());
    // Another save takes the place of an imported one, which can then be imported again.
    let forget = sav_changed && raw.as_deref().is_some_and(imported);
    if merged != current_marks || forget {
        let mut map: serde_json::Map<String, serde_json::Value> = match raw.as_deref() {
            Some(bytes) => serde_json::from_slice(bytes).map_err(|e| api_err_with("cloud.errors.storageFailed", &[("detail", e.to_string())], "Could not preserve local marks"))?,
            None => serde_json::Map::new(),
        };
        if forget { map.remove(crate::migrate::IMPORTED_SHA); }
        map.insert("modified".into(), merged.modified.into()); map.insert("imported".into(), merged.imported.into());
        let bytes = serde_json::to_vec_pretty(&map).map_err(|e| api_err_with("cloud.errors.storageFailed", &[("detail", e.to_string())], "Could not prepare marks"))?;
        changes.push(Change { target: marks_path, expected_old: raw.as_deref().map(sha256_hex), new_bytes: Some(bytes) });
    }
    // All changed files are staged and verified before the first active file
    // moves. The old generation remains in the verified backup/recovery log.
    transaction::apply(saves_dir, changes, anchor)?;
    if sav_changed {
        // These are generated engine consistency markers, not syncable parts
        // of the player bundle. Clear them only after a complete publish.
        if is_3ds_group(group) { strip_3ds_secure_values(&target); }
        else { crate::saves::sav_replaced(&target); }
    }
    Ok(())
}
