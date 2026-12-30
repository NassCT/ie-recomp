//! Which side changed since the last sync.

use super::*;

/// The local side of a conflict: which save, its hash, time, summary and marks.
pub(super) struct LocalSide<'a> {
    pub(super) id: &'a str,
    pub(super) hashes: BundleHashes,
    pub(super) mtime: u64,
    pub(super) summary: Option<ConflictSummary>,
    pub(super) marks: saves::Marks,
}

pub(super) fn build_conflict(
    group: &str,
    save_id: &str,
    local: LocalSide<'_>,
    remote_marks: saves::Marks,
    head: &CloudVersion,
) -> SyncConflict {
    let LocalSide { id: local_id, hashes, mtime: local_mtime, summary: local_summary, marks: local_marks } = local;
    SyncConflict {
        save_id: save_id.to_string(),
        local_id: local_id.to_string(),
        group: group.to_string(),
        local_sha256: hashes.sav.unwrap_or_default(),
        remote_sha256: head.sav_sha256.clone(),
        review_bundle: true,
        local_achievements_sha256: hashes.achievements,
        remote_achievements_sha256: head.achievements_sha256.clone(),
        local_label_sha256: hashes.label,
        remote_label_sha256: head.label_sha256.clone(),
        local_modified: local_mtime,
        remote_modified: head.created_at.clone(),
        remote_version: head.id.clone(),
        remote_seq: head.seq,
        local_marks,
        remote_marks: remote_marks.merge(saves::Marks {
            modified: head.modified,
            imported: head.imported,
        }),
        local_summary,
        remote_summary: head.summary.clone(),
    }
}

pub(super) fn base_hashes(link: &SyncLink) -> BundleHashes { BundleHashes { sav: link.last_sav_sha256.clone(), achievements: link.last_achievements_sha256.clone(), label: link.last_label_sha256.clone() } }
pub(super) fn remote_hashes(head: &CloudVersion) -> BundleHashes { BundleHashes { sav: Some(head.sav_sha256.clone()), achievements: head.achievements_sha256.clone(), label: head.label_sha256.clone() } }
pub(super) fn divergence(link: &SyncLink, local: &BundleHashes, head: &CloudVersion) -> Divergence { super::bundle_compare::compare(&base_hashes(link), local, &remote_hashes(head)) }
pub(super) fn removal_review(local: &BundleHashes, head: &CloudVersion) -> bool { super::bundle_compare::needs_removal_review(local, &remote_hashes(head)) }
pub(super) fn remote_marks(remote: &RemoteSave, head: &CloudVersion) -> saves::Marks {
    saves::Marks { modified: remote.modified || head.modified, imported: remote.imported || head.imported }
}
pub(super) fn snapshot_side<'a>(id: &'a str, local: LocalSnapshot) -> LocalSide<'a> {
    LocalSide { id, hashes: local.hashes, mtime: local.mtime, summary: (local.summary.valid && !local.summary.empty && !local.summary.unknown).then(|| ConflictSummary::from_local(&local.summary)), marks: local.marks }
}

pub(super) fn classify_linked_save(saves_dir: &Path, remote: &RemoteSave, link: &SyncLink) -> (&'static str, Option<SyncConflict>) {
    let Some(head) = &remote.head else { return ("local_ahead", None); };
    // An unreadable/invalid local sidecar cannot be silently interpreted as
    // absent, nor overwritten by an automatic download.
    let Ok(local) = read_local_snapshot(&remote.group, saves_dir, &link.local_id) else { return ("local_ahead", None); };
    match divergence(link, &local.hashes, head) {
        Divergence::Conflict => ("conflict", Some(build_conflict(&remote.group, &remote.id, snapshot_side(&link.local_id, local), remote_marks(remote, head), head))),
        Divergence::LocalAhead => ("local_ahead", None),
        Divergence::RemoteAhead if removal_review(&local.hashes, head) => ("conflict", Some(build_conflict(&remote.group, &remote.id, snapshot_side(&link.local_id, local), remote_marks(remote, head), head))),
        Divergence::RemoteAhead => ("remote_ahead", None),
        Divergence::Synced => {
            let remote = remote_marks(remote, head);
            let merged = local.marks.merge(remote);
            if merged != remote { ("local_ahead", None) }
            else if merged != local.marks { ("remote_ahead", None) }
            else { ("synced", None) }
        }
    }
}
