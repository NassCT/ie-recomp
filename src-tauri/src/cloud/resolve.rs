//! Settling a conflict: keep this one, the other, or both.

use super::*;

use super::review_guard::{reviewed_head_matches, reviewed_link_matches, reviewed_sha_matches};

fn changed_conflict() -> String {
    api_err("cloud.errors.conflictChanged", "One of the saves changed after the conflict was shown. Refresh and compare again")
}

fn reviewed_link(state: &SyncState, conflict: &SyncConflict) -> Result<SyncLink, String> {
    let expected = (conflict.group.as_str(), conflict.local_id.as_str(), conflict.save_id.as_str());
    if !reviewed_link_matches(state.links.iter().map(|l| (l.group.as_str(), l.local_id.as_str(), l.remote_id.as_str())), expected) {
        return Err(changed_conflict());
    }
    state.link_for_remote(&conflict.save_id).cloned().ok_or_else(changed_conflict)
}

fn current_state(data_dir: &Path, conflict: &SyncConflict, original_link: &SyncLink) -> Result<SyncState, String> {
    let state = load_sync_state(data_dir);
    if reviewed_link(&state, conflict)? != *original_link { return Err(changed_conflict()); }
    Ok(state)
}

fn reviewed_local_hashes(conflict: &SyncConflict) -> BundleHashes { BundleHashes { sav: Some(conflict.local_sha256.clone()), achievements: conflict.local_achievements_sha256.clone(), label: conflict.local_label_sha256.clone() } }
fn reviewed_bundle_matches(conflict: &SyncConflict, actual: &BundleHashes) -> bool {
    conflict.review_bundle && actual.sav.as_deref().is_some_and(|s| reviewed_sha_matches(&conflict.local_sha256, s))
        && actual.achievements == conflict.local_achievements_sha256 && actual.label == conflict.local_label_sha256
}
fn current_local(saves_dir: &Path, conflict: &SyncConflict) -> Result<saves::Marks, String> {
    let local = read_local_snapshot(&conflict.group, saves_dir, &conflict.local_id).map_err(|_| changed_conflict())?;
    if !reviewed_bundle_matches(conflict, &local.hashes) { return Err(changed_conflict()); }
    // A damaged reviewed copy may still be replaced by its valid cloud version. But a valid
    // save belonging to a different game group must never be treated as this conflict.
    if local.summary.valid && !local.summary.unknown && group_for_save_code(&local.summary.code) != Some(conflict.group.as_str()) { return Err(changed_conflict()); }
    Ok(local.marks)
}

fn current_remote(data_dir: &Path, base_url: &str, conflict: &SyncConflict) -> Result<RemoteSave, String> {
    let remote = get_remote_save(data_dir, base_url, &conflict.save_id)?;
    if remote.id != conflict.save_id || remote.group != conflict.group { return Err(changed_conflict()); }
    let head = remote.head.as_ref().ok_or_else(changed_conflict)?;
    if !conflict.review_bundle || head.achievements_sha256 != conflict.remote_achievements_sha256 || head.label_sha256 != conflict.remote_label_sha256
        || (!head.save_id.is_empty() && head.save_id != remote.id) || !reviewed_head_matches(
        (&conflict.remote_version, &conflict.remote_sha256, conflict.remote_seq),
        (&head.id, &head.sav_sha256, head.seq),
    ) { return Err(changed_conflict()); }
    Ok(remote)
}

fn remote_marks(remote: &RemoteSave, head: &CloudVersion) -> saves::Marks {
    saves::Marks { modified: remote.modified || head.modified, imported: remote.imported || head.imported }
}

/// Explicitly resolves the exact conflict the player reviewed, preserving backups and permanent
/// origin marks. A changed local file, remote head or link needs a new review, not a new guess.
pub fn resolve_conflict(
    data_dir: &Path,
    base_url: &str,
    conflict: &SyncConflict,
    choice: ConflictChoice,
) -> Result<ResolveResult, String> {
    if !valid_group(&conflict.group) {
        return Err(api_err("cloud.errors.unsupportedGame", "Cloud saves are available for European IE1, IE2, and IE3 saves"));
    }
    if !valid_path_id(&conflict.save_id) {
        return Err(api_err("cloud.errors.badSaveId", "Invalid cloud save identifier"));
    }
    if !saves::valid_name(&conflict.local_id) {
        return Err(api_err("cloud.errors.invalidLocalSave", "Invalid local save file name"));
    }
    let saves_dir = data_dir.join("saves");
    let backups_dir = data_dir.join("backups");
    let local_path = saves_dir.join(&conflict.local_id);
    let initial_link = reviewed_link(&load_sync_state(data_dir), conflict)?;
    current_local(&saves_dir, conflict)?;
    let remote = current_remote(data_dir, base_url, conflict)?;
    let head = remote.head.as_ref().ok_or_else(changed_conflict)?;
    let reviewed_marks = conflict.remote_marks.merge(conflict.local_marks).merge(remote_marks(&remote, head));

    match choice {
        ConflictChoice::KeepLocal => {
            let bundle = read_local_bundle(&conflict.group, &saves_dir, &conflict.local_id)?;
            if !reviewed_bundle_matches(conflict, &bundle.hashes())
                || group_for_save_code(&bundle.summary.code) != Some(conflict.group.as_str()) {
                return Err(changed_conflict());
            }
            current_state(data_dir, conflict, &initial_link)?;
            upload_bundle_blobs(data_dir, base_url, &bundle)?;
            // Uploading blobs cannot replace a head. Recheck the local file and link before the
            // optimistic version creation, which itself refuses a changed remote base version.
            let latest = current_remote(data_dir, base_url, conflict)?;
            let latest_head = latest.head.as_ref().ok_or_else(changed_conflict)?;
            if latest_head.achievements_sha256 != head.achievements_sha256 || latest_head.label_sha256 != head.label_sha256 { return Err(changed_conflict()); }
            let marks = bundle.marks.merge(reviewed_marks).merge(remote_marks(&latest, latest_head)).merge(current_local(&saves_dir, conflict)?);
            current_state(data_dir, conflict, &initial_link)?;
            let payload = VersionPayload {
                base_version: Some(head.id.clone()), sav_sha256: bundle.sav_sha256.clone(),
                achievements_sha256: bundle.achievements.as_ref().map(|(_, h)| h.clone()),
                label_sha256: bundle.label.as_ref().map(|(_, h)| h.clone()),
                modified: marks.modified, imported: marks.imported, conflict: false,
            };
            let idem = idempotency_key(&conflict.save_id, &payload);
            let outcome = post_version(data_dir, base_url, &conflict.save_id, &payload, Some(&idem))?;
            let PostVersionOutcome::Created(ver) = outcome else { return Err(changed_conflict()); };
            if (!ver.save_id.is_empty() && ver.save_id != conflict.save_id) || !valid_path_id(&ver.id)
                || !reviewed_sha_matches(&bundle.sav_sha256, &ver.sav_sha256) {
                return Err(api_err("account.errors.badResponse", "Cloud version response did not match the reviewed save"));
            }
            let mut state = current_state(data_dir, conflict, &initial_link)?;
            let final_marks = marks.merge(saves::Marks { modified: ver.modified, imported: ver.imported });
            let local_still_reviewed = current_local(&saves_dir, conflict).is_ok();
            if local_still_reviewed && !final_marks.is_empty() { saves::write_marks(&local_path, final_marks)?; }
            state.upsert_link(SyncLink {
                group: conflict.group.clone(), local_id: conflict.local_id.clone(), remote_id: conflict.save_id.clone(),
                last_version_id: Some(ver.id.clone()), last_sav_sha256: Some(ver.sav_sha256.clone()),
                last_achievements_sha256: ver.achievements_sha256.clone(), last_label_sha256: ver.label_sha256.clone(), synced_at: now_ms(),
            });
            save_sync_state(data_dir, &state)?;
            // The chosen bytes reached the cloud. A newer local copy remains untouched and
            // local-ahead against this new sync point; refresh instead of claiming it was sent.
            if !local_still_reviewed { return Err(changed_conflict()); }
            Ok(ResolveResult { strategy: choice, save_id: conflict.save_id.clone(), local_id: conflict.local_id.clone(),
                kept_copy_id: None, backup_id: None, version_id: Some(ver.id) })
        }
        ConflictChoice::KeepRemote | ConflictChoice::KeepBoth => {
            // Download precisely the immutable version shown by the conflict. All network reads,
            // including the sidecars, must succeed before any local file is replaced.
            let bytes = get_blob(data_dir, base_url, "sav", &head.sav_sha256)?;
            validate_downloaded_save(&conflict.group, &bytes)?;
            let summary = saves::read(&bytes);
            if !summary.valid || summary.empty || summary.unknown || group_for_save_code(&summary.code) != Some(conflict.group.as_str()) {
                return Err(api_err("cloud.errors.wrongGroup", "The downloaded save does not match the reviewed game group"));
            }
            let sidecars = download_sidecars(data_dir, base_url, head)?;
            // Confirm all three identities again after the network reads, before backup or duplicate.
            let checked = current_remote(data_dir, base_url, conflict)?;
            let checked_head = checked.head.as_ref().ok_or_else(changed_conflict)?;
            if checked_head.achievements_sha256 != head.achievements_sha256 || checked_head.label_sha256 != head.label_sha256 {
                return Err(changed_conflict());
            }
            current_local(&saves_dir, conflict)?;
            current_state(data_dir, conflict, &initial_link)?;
            // Confirm the complete local safety copy before attempting even a best-effort
            // non-head cloud history snapshot. Failure leaves files and cloud untouched.
            let (backup_id, backup_anchor) = backup_verified_bundle(&conflict.group, &backups_dir, &saves_dir, &conflict.local_id, &reviewed_local_hashes(conflict), current_local(&saves_dir, conflict)?)?;
            preserve_local_conflict_snapshot(data_dir, base_url, &saves_dir, conflict);
            // Snapshot upload is best-effort; do not overwrite if the head or local file changed meanwhile.
            let latest = current_remote(data_dir, base_url, conflict)?;
            let latest_head = latest.head.as_ref().ok_or_else(changed_conflict)?;
            if latest_head.achievements_sha256 != head.achievements_sha256 || latest_head.label_sha256 != head.label_sha256 {
                return Err(changed_conflict());
            }
            current_local(&saves_dir, conflict)?;
            current_state(data_dir, conflict, &initial_link)?;
            let kept_copy_id = if choice == ConflictChoice::KeepBoth {
                let copy = duplicate_local_save(&conflict.group, &saves_dir, &conflict.local_id)?;
                let snapshot = read_local_snapshot(&conflict.group, &saves_dir, &copy).map_err(|_| changed_conflict())?;
                if !snapshot.hashes.sav.as_deref().is_some_and(|s| reviewed_sha_matches(&conflict.local_sha256, s)) || snapshot.hashes.achievements != conflict.local_achievements_sha256
                    || (is_3ds_group(&conflict.group) && snapshot.hashes.label != conflict.local_label_sha256) { return Err(changed_conflict()); }
                // DS duplicates intentionally get a new copy number; the
                // exact original label remains in the verified backup.
                Some(copy)
            } else { None };
            // Revalidate after copies, immediately before installing the already verified bytes.
            // Even a concurrent external edit cannot be silently replaced by an old dialog.
            let final_remote = current_remote(data_dir, base_url, conflict)?;
            let final_head = final_remote.head.as_ref().ok_or_else(changed_conflict)?;
            if final_head.achievements_sha256 != head.achievements_sha256 || final_head.label_sha256 != head.label_sha256 {
                return Err(changed_conflict());
            }
            let local_marks = current_local(&saves_dir, conflict)?;
            let mut state = current_state(data_dir, conflict, &initial_link)?;
            let marks = reviewed_marks.merge(local_marks).merge(remote_marks(&final_remote, final_head));
            let moved = retain_absent_sidecars(&conflict.group, &saves_dir, &conflict.local_id, &sidecars, &backup_anchor)?;
            if let Err(e) = write_prepared_save(&conflict.group, &saves_dir, &conflict.local_id, &bytes, &sidecars, marks) {
                rollback_retained_sidecars(&moved);
                return Err(e);
            }
            state.upsert_link(SyncLink {
                group: conflict.group.clone(), local_id: conflict.local_id.clone(), remote_id: conflict.save_id.clone(),
                last_version_id: Some(head.id.clone()), last_sav_sha256: Some(head.sav_sha256.clone()),
                last_achievements_sha256: head.achievements_sha256.clone(), last_label_sha256: head.label_sha256.clone(), synced_at: now_ms(),
            });
            save_sync_state(data_dir, &state)?;
            Ok(ResolveResult { strategy: choice, save_id: conflict.save_id.clone(), local_id: conflict.local_id.clone(), kept_copy_id, backup_id, version_id: Some(head.id.clone()) })
        }
    }
}

/// Records the superseded local copy in cloud history with `conflict: true` (non-head, nothing lost).
pub(super) fn preserve_local_conflict_snapshot(
    data_dir: &Path,
    base_url: &str,
    saves_dir: &Path,
    conflict: &SyncConflict,
) {
    let Ok(bundle) = read_local_bundle(&conflict.group, saves_dir, &conflict.local_id) else {
        return;
    };
    if !reviewed_bundle_matches(conflict, &bundle.hashes())
        || group_for_save_code(&bundle.summary.code) != Some(conflict.group.as_str())
        || upload_bundle_blobs(data_dir, base_url, &bundle).is_err() {
        return;
    }
    // A recovery copy is non-head history. A reviewed save has a head already; no base keeps
    // this safety snapshot independent of the current head even if another device advances it.
    let base_version: Option<String> = None;
    let marks = bundle.marks.merge(conflict.remote_marks);
    let payload = VersionPayload {
        base_version,
        sav_sha256: bundle.sav_sha256,
        achievements_sha256: bundle.achievements.map(|(_, h)| h),
        label_sha256: bundle.label.map(|(_, h)| h),
        modified: marks.modified,
        imported: marks.imported,
        conflict: true,
    };
    let idem = idempotency_key(&conflict.save_id, &payload);
    let _ = post_version(data_dir, base_url, &conflict.save_id, &payload, Some(&idem));
}
