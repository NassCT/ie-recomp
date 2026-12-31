//! Recoverable publication of a complete local save bundle (cloud or explicit backup restore). All new bytes are
//! staged before the first active file moves. Originals are moved into a
//! durable journal, not deleted. A failed publication is rolled back only
//! when the on-disk bytes still match the journal's exact identities.
use super::{api_err_with, sha256_hex};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs::{self, File, OpenOptions}, io::{self, Read, Write}, path::{Component, Path, PathBuf}};

const ROOT: &str = ".cloud-apply-recovery";
const JOURNAL: &str = "journal.json";
const MAX_ENTRIES: usize = 4;
// Cloud SAV/DAT and achievements are at most 64 KiB. Marks have
// the same generous cap, despite normally being a tiny JSON object.
const MAX_BUNDLE_FILE: usize = 64 * 1024;
// Local safety copies may preserve a padded or damaged imported save up to
// the launcher's normal 4 MiB import limit, unlike cloud protocol blobs.
const MAX_LOCAL_FILE: usize = 4 * 1024 * 1024;
const MAX_JOURNAL: usize = 32 * 1024;
const COMMITTED: &str = "committed";
const ROLLED_BACK: &str = "rolled-back";

pub(super) struct Change { pub target: PathBuf, pub expected_old: Option<String>, pub new_bytes: Option<Vec<u8>> }

/// The backup restore path provides exact snapshot bytes or an already
/// verified private 3DS staging folder. It uses the same durable journal and
/// recovery gate as cloud writes; cloud protocol limits remain unchanged.
pub(crate) struct RestoreChange { pub target: PathBuf, pub expected_old: Option<String>, pub content: RestoreContent }
pub(crate) enum RestoreContent {
    File(Option<Vec<u8>>),
    Directory { staged: PathBuf, sha256: String },
    /// A verified identical primary only needs an identity guard; do not
    /// duplicate or replace its directory when restoring metadata alone.
    KeepDirectory { sha256: String },
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum EntryKind { #[default] CloudFile, LocalFile, LocalDirectory }
impl EntryKind {
    fn is_cloud(&self) -> bool { *self == Self::CloudFile }
    fn limit(self) -> usize { if self == Self::CloudFile { MAX_BUNDLE_FILE } else { MAX_LOCAL_FILE } }
}

struct PlannedChange { target: PathBuf, expected_old: Option<String>, kind: EntryKind, content: RestoreContent }
impl From<Change> for PlannedChange {
    fn from(change: Change) -> Self { Self { target: change.target, expected_old: change.expected_old, kind: EntryKind::CloudFile, content: RestoreContent::File(change.new_bytes) } }
}
impl From<RestoreChange> for PlannedChange {
    fn from(change: RestoreChange) -> Self {
        let kind = match &change.content { RestoreContent::File(_) => EntryKind::LocalFile, RestoreContent::Directory { .. } | RestoreContent::KeepDirectory { .. } => EntryKind::LocalDirectory };
        Self { target: change.target, expected_old: change.expected_old, kind, content: change.content }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    target: PathBuf,
    old_sha: Option<String>,
    new_sha: Option<String>,
    // Existing v1 cloud journals omit this field. v2 records local file or
    // whole-directory identity and can be recovered by the same launcher.
    #[serde(default, skip_serializing_if = "EntryKind::is_cloud")]
    kind: EntryKind,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Guard {
    target: PathBuf,
    sha: Option<String>,
    #[serde(default, skip_serializing_if = "EntryKind::is_cloud")]
    kind: EntryKind,
}
#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    version: u8,
    entries: Vec<Entry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    guards: Vec<Guard>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step { Before(usize), OriginalMoved(usize), Installed(usize) }

fn invalid(msg: &str) -> io::Error { io::Error::other(msg.to_string()) }
fn was_missing(path: &Path) -> bool { path.symlink_metadata().is_err_and(|e| e.kind() == io::ErrorKind::NotFound) }
/// Check length before allocating, then read no more than limit + 1 even
/// if the file grows between metadata and open. Oversize data is left intact.
pub(super) fn optional_file_bounded(path: &Path, limit: usize) -> io::Result<Option<Vec<u8>>> {
    let m = match path.symlink_metadata() {
        Ok(m) if m.file_type().is_file() => m,
        Ok(_) => return Err(invalid("Cloud bundle target is not a regular file")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if m.len() > limit as u64 { return Err(invalid("Cloud recovery file exceeds its size limit")); }
    let f = File::open(path)?;
    if !f.metadata()?.is_file() || f.metadata()?.len() > limit as u64 {
        return Err(invalid("Cloud recovery file exceeds its size limit or is not regular"));
    }
    let mut bytes = Vec::with_capacity(m.len() as usize);
    f.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit { return Err(invalid("Cloud recovery file exceeds its size limit")); }
    Ok(Some(bytes))
}
pub(super) fn optional_file(path: &Path) -> io::Result<Option<Vec<u8>>> { optional_file_bounded(path, MAX_BUNDLE_FILE) }
fn hash_entry(path: &Path, kind: EntryKind) -> io::Result<Option<String>> {
    if kind == EntryKind::LocalDirectory {
        match path.symlink_metadata() {
            Ok(m) if m.file_type().is_dir() => crate::backups::restore_directory_identity(path).map(Some),
            Ok(_) => Err(invalid("Restore directory target is not a regular directory")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    } else { optional_file_bounded(path, kind.limit()).map(|v| v.as_deref().map(sha256_hex)) }
}
pub(crate) fn restore_identity(path: &Path, directory: bool) -> io::Result<Option<String>> {
    hash_entry(path, if directory { EntryKind::LocalDirectory } else { EntryKind::LocalFile })
}
fn durable_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = OpenOptions::new().create_new(true).write(true).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}
/// The journal and the phase markers appear whole or not at all: a power loss or a full disk while
/// writing leaves only the `.part` file, which nothing reads and the next attempt writes again.
fn durable_replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let part = path.with_extension("part");
    if !was_missing(&part) {
        if !part.symlink_metadata()?.file_type().is_file() { return Err(invalid("Invalid cloud recovery part file")); }
        fs::remove_file(&part)?;
    }
    durable_write(&part, bytes)?;
    fs::rename(&part, path)?;
    // Windows has no directory to flush (sync_dir): flushing the file writes its new name too.
    // The file is in place: one that something else holds open there is not a failure.
    if let Ok(file) = fs::OpenOptions::new().write(true).open(path) { file.sync_all()?; }
    Ok(())
}
fn sync_dir(path: &Path) -> io::Result<()> {
    // Windows does not expose a portable directory fsync. Journal and staged
    // files themselves are still flushed; native rename is used on that host.
    #[cfg(unix)] { File::open(path)?.sync_all()?; }
    let _ = path;
    Ok(())
}
fn regular_dir(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(m) if m.file_type().is_dir() => Ok(()),
        Ok(_) => Err(invalid("Cloud recovery directory is not a regular directory")),
        Err(e) => Err(e),
    }
}
fn ensure_dir(path: &Path) -> io::Result<()> {
    if was_missing(path) { fs::create_dir(path)?; if let Some(parent) = path.parent() { sync_dir(parent)?; } }
    regular_dir(path)
}

/// Only files in an actual save bundle can occur in an app-owned recovery
/// journal. A corrupt or externally changed journal must not name arbitrary
/// files in the player's data folder, nor traverse symlinks.
fn relative_target(path: &Path, kind: EntryKind) -> io::Result<Vec<String>> {
    let parts: Option<Vec<_>> = path.components().map(|c| match c { Component::Normal(s) => s.to_str().filter(|s| crate::saves::valid_name(s)).map(String::from), _ => None }).collect();
    let parts = parts.ok_or_else(|| invalid("Invalid cloud recovery path"))?;
    let local_file = |file: &str| [".sav", ".achievements.json", ".label.json", ".marks.json"].iter().any(|ext| file.ends_with(ext));
    let allowed = match (kind, parts.as_slice()) {
        (EntryKind::LocalDirectory, [folder]) => crate::saves_3ds::version_of_id(folder).is_some(),
        (EntryKind::LocalFile | EntryKind::CloudFile, [file]) => local_file(file),
        (EntryKind::CloudFile, [_, file]) => file == "achievements.json" || ["ina3O_save.dat", "ina3B_save.dat", "ina3S_save.dat"].contains(&file.as_str()),
        (EntryKind::CloudFile, [_, folder, file]) => folder == "save" && ["ina3O_save.dat", "ina3B_save.dat", "ina3S_save.dat"].contains(&file.as_str()),
        _ => false,
    };
    if !allowed { return Err(invalid("Unexpected cloud bundle recovery target")); }
    Ok(parts)
}
fn target_path(root: &Path, relative: &Path, kind: EntryKind, create_parents: bool) -> io::Result<PathBuf> {
    let parts = relative_target(relative, kind)?;
    regular_dir(root)?;
    let mut p = root.to_path_buf();
    for component in &parts[..parts.len()-1] {
        p.push(component);
        if create_parents { ensure_dir(&p)?; }
        else if !was_missing(&p) { regular_dir(&p)?; }
    }
    p.push(parts.last().unwrap());
    Ok(p)
}
fn validate_journal(journal: &Journal) -> io::Result<()> {
    if ![1, 2].contains(&journal.version) || journal.entries.is_empty() || journal.entries.len() + journal.guards.len() > MAX_ENTRIES { return Err(invalid("Invalid save recovery journal")); }
    let mut seen = BTreeSet::new();
    let valid_sha = |sha: &Option<String>| sha.as_ref().is_none_or(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    let valid_kind = |kind: EntryKind| (journal.version == 1) == kind.is_cloud();
    let paths: Vec<_> = journal.entries.iter().map(|e| (&e.target, e.kind)).chain(journal.guards.iter().map(|g| (&g.target, g.kind))).collect();
    for (path, kind) in &paths {
        relative_target(path, *kind)?;
        if !valid_kind(*kind) || !seen.insert(path.to_string_lossy().to_ascii_lowercase()) { return Err(invalid("Invalid or repeated save recovery target")); }
        if paths.iter().any(|(other, _)| other != path && (other.starts_with(path) || path.starts_with(other))) {
            return Err(invalid("Overlapping save recovery targets"));
        }
    }
    for entry in &journal.entries {
        if !valid_sha(&entry.old_sha) || !valid_sha(&entry.new_sha) || entry.old_sha == entry.new_sha || (entry.kind == EntryKind::LocalDirectory && entry.new_sha.is_none()) { return Err(invalid("Invalid save recovery entry")); }
    }
    for guard in &journal.guards {
        if !valid_sha(&guard.sha) { return Err(invalid("Invalid unchanged save recovery guard")); }
    }
    Ok(())
}
fn stage_name(dir: &Path, kind: &str, i: usize) -> PathBuf { dir.join(format!("{kind}-{i}.bin")) }
fn move_synced(from: &Path, to: &Path) -> io::Result<()> {
    if !was_missing(to) { return Err(invalid("Cloud recovery destination already exists")); }
    fs::rename(from, to)?;
    sync_dir(from.parent().ok_or_else(|| invalid("Missing source parent"))?)?;
    sync_dir(to.parent().ok_or_else(|| invalid("Missing destination parent"))?)
}

/// The lock is also taken during recovery, so another launcher cannot roll
/// back a transaction still being published by its owner process.
fn recovery_lock(saves: &Path, create: bool) -> io::Result<Option<(PathBuf, File)>> {
    let root = saves.join(ROOT);
    if was_missing(&root) { if !create { return Ok(None); } regular_dir(saves)?; ensure_dir(&root)?; }
    regular_dir(&root)?;
    let lock = root.join("lock");
    if !was_missing(&lock) && !lock.symlink_metadata()?.file_type().is_file() { return Err(invalid("Invalid cloud recovery lock")); }
    let f = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(lock)?;
    f.lock()?;
    Ok(Some((root, f)))
}
fn marker(dir: &Path, name: &str) -> io::Result<bool> {
    let Some(bytes) = optional_file_bounded(&dir.join(name), name.len())? else { return Ok(false); };
    // Cut while it was written (before durable_replace): the phase was not reached. The journal
    // is still there and rolls back, with the exact identities of the files.
    Ok(bytes == name.as_bytes())
}
fn finish_marker(dir: &Path, name: &str) -> io::Result<()> {
    durable_replace(&dir.join(name), name.as_bytes())?;
    sync_dir(dir)
}
fn fresh_dir(root: &Path) -> io::Result<PathBuf> {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    for n in 0..10000 {
        let dir = root.join(format!("txn-{}-{stamp}-{n}", std::process::id()));
        match fs::create_dir(&dir) { Ok(()) => { sync_dir(root)?; return Ok(dir); }, Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (), Err(e) => return Err(e) }
    }
    Err(invalid("No free cloud recovery transaction directory"))
}
#[cfg(test)]
fn prepare(saves: &Path, root: &Path, changes: Vec<Change>) -> io::Result<Option<(PathBuf, Journal)>> {
    prepare_plan(saves, root, changes.into_iter().map(Into::into).collect())
}

fn staged_folder(saves: &Path, staged: &Path) -> io::Result<()> {
    let rel = staged.strip_prefix(saves).map_err(|_| invalid("Restore staging is outside saves"))?;
    if rel.components().count() != 1 || !rel.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.') && n.contains(".restoring-")) {
        return Err(invalid("Restore staging is not a private restore directory"));
    }
    regular_dir(staged)
}

fn prepare_plan(saves: &Path, root: &Path, changes: Vec<PlannedChange>) -> io::Result<Option<(PathBuf, Journal)>> {
    if changes.len() > MAX_ENTRIES { return Err(invalid("Too many save bundle files")); }
    let mut entries = Vec::new(); let mut guards = Vec::new(); let mut contents = Vec::new(); let mut seen = BTreeSet::new();
    for change in changes {
        let relative = change.target.strip_prefix(saves).map_err(|_| invalid("Save target outside saves"))?.to_path_buf();
        if !seen.insert(relative.to_string_lossy().to_ascii_lowercase()) { return Err(invalid("Repeated save target")); }
        let target = target_path(saves, &relative, change.kind, false)?;
        let old_sha = hash_entry(&target, change.kind)?;
        if old_sha != change.expected_old { return Err(invalid("Local file changed before save transaction")); }
        let new_sha = match &change.content {
            RestoreContent::File(bytes) => {
                if bytes.as_ref().is_some_and(|b| b.len() > change.kind.limit()) { return Err(invalid("Staged file exceeds its save size limit")); }
                bytes.as_deref().map(sha256_hex)
            },
            RestoreContent::KeepDirectory { sha256 } => {
                if change.kind != EntryKind::LocalDirectory || old_sha.as_deref() != Some(sha256.as_str()) { return Err(invalid("Unchanged restore directory no longer matches")); }
                Some(sha256.clone())
            },
            RestoreContent::Directory { staged, sha256 } => {
                if change.kind != EntryKind::LocalDirectory { return Err(invalid("Unexpected restore directory")); }
                staged_folder(saves, staged)?;
                if hash_entry(staged, change.kind)?.as_deref() != Some(sha256.as_str()) { return Err(invalid("Verified restore directory changed before staging")); }
                Some(sha256.clone())
            },
        };
        if old_sha != new_sha { entries.push(Entry { target: relative, old_sha, new_sha, kind: change.kind }); contents.push(change.content); }
        else { guards.push(Guard { target: relative, sha: old_sha, kind: change.kind }); }
    }
    if entries.is_empty() { return Ok(None); }
    let version = if entries.iter().all(|e| e.kind.is_cloud()) { 1 } else { 2 };
    let journal = Journal { version, entries, guards };
    validate_journal(&journal)?;
    let dir = fresh_dir(root)?;
    for (i, content) in contents.into_iter().enumerate() {
        let target = stage_name(&dir, "new", i);
        match content {
            RestoreContent::File(Some(bytes)) => durable_write(&target, &bytes)?,
            RestoreContent::File(None) => (),
            RestoreContent::KeepDirectory { .. } => return Err(invalid("Unexpected unchanged restore entry")),
            RestoreContent::Directory { staged, sha256 } => {
                crate::backups::sync_restore_directory(&staged)?;
                if hash_entry(&staged, EntryKind::LocalDirectory)?.as_deref() != Some(sha256.as_str()) { return Err(invalid("Verified restore directory changed before publication")); }
                move_synced(&staged, &target)?;
                if hash_entry(&target, EntryKind::LocalDirectory)?.as_deref() != Some(sha256.as_str()) { return Err(invalid("Staged restore directory could not be verified")); }
            },
        }
    }
    // The complete immutable plan and staged bytes are durable before the
    // first original leaves its active location.
    durable_replace(&dir.join(JOURNAL), &serde_json::to_vec_pretty(&journal).map_err(io::Error::other)?)?;
    sync_dir(&dir)?;
    Ok(Some((dir, journal)))
}
fn publish_entry(saves: &Path, dir: &Path, i: usize, entry: &Entry, hook: &mut impl FnMut(Step) -> io::Result<()>) -> io::Result<()> {
    hook(Step::Before(i))?;
    let target = target_path(saves, &entry.target, entry.kind, true)?;
    if hash_entry(&target, entry.kind)? != entry.old_sha { return Err(invalid("Local file changed during cloud transaction")); }
    let staged = stage_name(dir, "new", i);
    if hash_entry(&staged, entry.kind)? != entry.new_sha { return Err(invalid("Staged cloud file could not be verified")); }
    if entry.old_sha.is_some() { move_synced(&target, &stage_name(dir, "old", i))?; }
    hook(Step::OriginalMoved(i))?;
    if entry.new_sha.is_some() { move_synced(&staged, &target)?; }
    hook(Step::Installed(i))?;
    Ok(())
}
fn verify_guards(saves: &Path, journal: &Journal) -> io::Result<()> {
    for guard in &journal.guards {
        let target = target_path(saves, &guard.target, guard.kind, false)?;
        if hash_entry(&target, guard.kind)? != guard.sha { return Err(invalid("Unchanged save file changed during transaction")); }
    }
    Ok(())
}

fn verify_published(saves: &Path, journal: &Journal) -> io::Result<()> {
    verify_guards(saves, journal)?;
    for entry in &journal.entries {
        let target = target_path(saves, &entry.target, entry.kind, false)?;
        if hash_entry(&target, entry.kind)? != entry.new_sha { return Err(invalid("Published save generation changed before commit")); }
    }
    Ok(())
}

fn retain_failed_new(target: &Path, dir: &Path, i: usize) -> io::Result<()> {
    let name = (0..10000).map(|n| stage_name(dir, &format!("rollback-new-{n}"), i)).find(|p| was_missing(p)).ok_or_else(|| invalid("No free cloud recovery file"))?;
    move_synced(target, &name)
}
fn rollback_entry(saves: &Path, dir: &Path, i: usize, entry: &Entry) -> io::Result<()> {
    let target = target_path(saves, &entry.target, entry.kind, false)?;
    let old = stage_name(dir, "old", i);
    let old_hash = hash_entry(&old, entry.kind)?;
    let current = hash_entry(&target, entry.kind)?;
    if old_hash.is_some() && old_hash != entry.old_sha { return Err(invalid("Cloud recovery original checksum differs")); }
    if current == entry.old_sha { return Ok(()); } // not published, or already restored exactly
    if entry.old_sha.is_some() {
        if old_hash != entry.old_sha { return Err(invalid("Original cloud recovery file is missing")); }
        if current.is_some() {
            if current != entry.new_sha { return Err(invalid("Local file changed externally during cloud recovery")); }
            retain_failed_new(&target, dir, i)?;
        }
        let restored = target_path(saves, &entry.target, entry.kind, true)?;
        move_synced(&old, &restored)?;
    } else {
        if current.is_none() { return Ok(()); }
        if current != entry.new_sha { return Err(invalid("Unexpected file during cloud recovery")); }
        retain_failed_new(&target, dir, i)?;
    }
    Ok(())
}
fn rollback(saves: &Path, dir: &Path, journal: &Journal) -> io::Result<()> {
    validate_journal(journal)?;
    let mut first_error = None;
    // Restore every still-identifiable file, even if a different one has
    // changed externally. Leave the journal pending until all are safe.
    for (i, entry) in journal.entries.iter().enumerate().rev() {
        if let Err(e) = rollback_entry(saves, dir, i, entry) { if first_error.is_none() { first_error = Some(e); } }
    }
    if let Some(e) = first_error { return Err(e); }
    finish_marker(dir, ROLLED_BACK)
}
fn read_journal(dir: &Path) -> io::Result<Option<Journal>> {
    let path = dir.join(JOURNAL);
    let read = optional_file_bounded(&path, MAX_JOURNAL)?.map(|bytes| serde_json::from_slice::<Journal>(&bytes));
    let journal = match read {
        Some(Ok(journal)) => journal,
        // Whole JSON that is not our journal: someone else's change, not a cut write.
        Some(Err(e)) if e.is_data() => return Err(io::Error::other(e)),
        // Missing or cut. Preparation only writes new files before the journal is durable, so
        // nothing has moved: the attempt is abandoned. If any original is here, refuse to guess.
        None | Some(Err(_)) => {
            for entry in fs::read_dir(dir)? { 
                let name = entry?.file_name();
                if ["old-", "rollback-new-"].iter().any(|p| name.to_string_lossy().starts_with(p)) { return Err(invalid("Cloud recovery journal is missing or damaged")); } }
            return Ok(None);
        }
    };
    validate_journal(&journal)?;
    Ok(Some(journal))
}
fn inspect_pending(saves: &Path, root: &Path, recover: bool) -> io::Result<()> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_name().to_string_lossy().starts_with("txn-") { continue; }
        let path = entry.path();
        regular_dir(&path)?;
        let committed = marker(&path, COMMITTED)?;
        let rolled_back = marker(&path, ROLLED_BACK)?;
        if committed && rolled_back { return Err(invalid("Conflicting cloud recovery phase markers")); }
        if committed || rolled_back { continue; }
        if let Some(journal) = read_journal(&path)? {
            if !recover { return Err(invalid("A cloud bundle application was interrupted")); }
            rollback(saves, &path, &journal)?;
        }
    }
    Ok(())
}
fn recovery_error(e: io::Error) -> String { crate::error::fail("backups.recoveryPending").detail(e).into() }

/// Read-only cloud views report a pending transaction rather than automatically
/// mutating files while a game could be running.
pub(super) fn check_pending(saves: &Path) -> Result<(), String> {
    if let Some((root, _lock)) = recovery_lock(saves, false).map_err(recovery_error)? { inspect_pending(saves, &root, false).map_err(recovery_error)?; }
    Ok(())
}
/// Called only under the caller's game/cloud operation reservation.
pub(super) fn recover_pending(saves: &Path) -> Result<(), String> {
    if let Some((root, _lock)) = recovery_lock(saves, false).map_err(recovery_error)? { inspect_pending(saves, &root, true).map_err(recovery_error)?; }
    Ok(())
}

fn archive(dir: &Path, anchor: Option<&Path>) {
    // The complete normal backup already protects old data. Retain the actual
    // moved originals and journal alongside it; if moving this archive fails,
    // the committed/rolled-back recovery directory remains intact in saves.
    let Some(anchor) = anchor.filter(|p| crate::backups::complete_bundle_backup(p)) else { return; };
    let retained = anchor.with_extension("retained");
    if ensure_dir(&retained).is_ok() && retained.parent().is_some_and(|parent| sync_dir(parent).is_ok()) { if let Some(name) = dir.file_name() { let _ = move_synced(dir, &retained.join(name)); } }
}
fn apply_plan_with_hook(saves: &Path, changes: Vec<PlannedChange>, anchor: Option<&Path>, restore: bool, mut hook: impl FnMut(Step) -> io::Result<()>) -> Result<(), String> {
    let local_error = |e: io::Error| if restore { crate::error::fail("backups.restoreFailed").detail(e).into() } else { api_err_with("cloud.errors.storageFailed", &[("detail", e.to_string())], "Could not publish complete cloud save files") };
    let (root, _lock) = recovery_lock(saves, true).map_err(local_error)?.ok_or_else(|| local_error(invalid("Missing cloud recovery lock")))?;
    inspect_pending(saves, &root, true).map_err(recovery_error)?;
    let Some((dir, journal)) = prepare_plan(saves, &root, changes).map_err(local_error)? else { return Ok(()); };
    let publication = (|| {
        verify_guards(saves, &journal)?;
        for (i, entry) in journal.entries.iter().enumerate() { publish_entry(saves, &dir, i, entry, &mut hook)?; }
        verify_published(saves, &journal)?;
        finish_marker(&dir, COMMITTED)
    })();
    if let Err(e) = publication {
        // The commit marker is written only after every file is installed.
        // If a valid marker exists despite a directory-flush error, do not
        // roll back a fully published generation; leave it for inspection.
        if marker(&dir, COMMITTED).map_err(recovery_error)? { return Err(local_error(e)); }
        rollback(saves, &dir, &journal).map_err(recovery_error)?;
        archive(&dir, anchor);
        return Err(local_error(e));
    }
    archive(&dir, anchor);
    Ok(())
}
fn apply_with_hook(saves: &Path, changes: Vec<Change>, anchor: Option<&Path>, hook: impl FnMut(Step) -> io::Result<()>) -> Result<(), String> {
    apply_plan_with_hook(saves, changes.into_iter().map(Into::into).collect(), anchor, false, hook)
}
#[cfg(test)]
thread_local! { static RESTORE_FAULT: std::cell::Cell<Option<Step>> = const { std::cell::Cell::new(None) }; }

/// Test-only fault at the real backup restore entry point, isolated to the
/// current test thread. Production restores use the same path without a hook.
#[cfg(test)]
pub(crate) fn with_restore_failure_after_original_move<T>(index: usize, run: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset { fn drop(&mut self) { RESTORE_FAULT.with(|f| f.set(None)); } }
    let _reset = Reset;
    RESTORE_FAULT.with(|f| f.set(Some(Step::OriginalMoved(index))));
    run()
}

pub(crate) fn apply_restore(saves: &Path, changes: Vec<RestoreChange>, anchor: Option<&Path>) -> Result<(), String> {
    apply_plan_with_hook(saves, changes.into_iter().map(Into::into).collect(), anchor, true, |step| {
        #[cfg(test)]
        if RESTORE_FAULT.with(|f| f.get() == Some(step)) { return Err(invalid("Injected local restore disk failure")); }
        let _ = step;
        Ok(())
    })
}
pub(super) fn apply(saves: &Path, changes: Vec<Change>, anchor: Option<&Path>) -> Result<(), String> {
    apply_with_hook(saves, changes, anchor, |_| Ok(()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture { dir: PathBuf }
    impl Fixture {
        fn new() -> Self {
            static ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!("ie-cloud-transaction-{}-{}", std::process::id(), ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("a.sav"), b"old-save").unwrap();
            fs::write(dir.join("a.achievements.json"), b"old-achievements").unwrap();
            fs::write(dir.join("a.label.json"), b"old-label").unwrap();
            Self { dir }
        }
        fn changes(&self) -> Vec<Change> {
            [("a.sav", b"old-save".as_slice(), Some(b"new-save".as_slice())), ("a.achievements.json", b"old-achievements".as_slice(), Some(b"new-achievements".as_slice())), ("a.label.json", b"old-label".as_slice(), None)]
                .into_iter().map(|(name, old, new)| Change { target: self.dir.join(name), expected_old: Some(sha256_hex(old)), new_bytes: new.map(<[u8]>::to_vec) }).collect()
        }
        fn unchanged(&self) {
            assert_eq!(fs::read(self.dir.join("a.sav")).unwrap(), b"old-save");
            assert_eq!(fs::read(self.dir.join("a.achievements.json")).unwrap(), b"old-achievements");
            assert_eq!(fs::read(self.dir.join("a.label.json")).unwrap(), b"old-label");
        }
    }
    impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.dir); } }

    #[test]
    fn disk_failure_between_files_or_halfway_through_rename_rolls_back_whole_active_bundle() {
        for fault in [Step::Before(1), Step::OriginalMoved(1), Step::Installed(1), Step::Installed(2)] {
            let f = Fixture::new();
            assert!(apply_with_hook(&f.dir, f.changes(), None, |s| if s == fault { Err(invalid("injected disk error")) } else { Ok(()) }).is_err());
            f.unchanged();
            check_pending(&f.dir).unwrap();
        }
    }

    #[test]
    fn interrupted_process_recovers_exact_old_files_before_next_use() {
        let f = Fixture::new();
        let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
        let (dir, journal) = prepare(&f.dir, &root, f.changes()).unwrap().unwrap();
        publish_entry(&f.dir, &dir, 0, &journal.entries[0], &mut |_| Ok(())).unwrap();
        assert_eq!(fs::read(f.dir.join("a.sav")).unwrap(), b"new-save");
        drop(lock); // process exit before commit marker: the journal is durable
        assert!(check_pending(&f.dir).is_err());
        recover_pending(&f.dir).unwrap();
        f.unchanged();
        assert!(marker(&dir, ROLLED_BACK).unwrap());
        recover_pending(&f.dir).unwrap();
    }

    #[test]
    fn a_journal_cut_by_a_power_loss_before_any_move_never_blocks_the_game() {
        for torn in [&b""[..], &b"{\n  \"version\": 1,\n  \"entr"[..], &[0u8; 64][..]] {
            let f = Fixture::new();
            let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
            let (dir, _) = prepare(&f.dir, &root, f.changes()).unwrap().unwrap();
            fs::write(dir.join(JOURNAL), torn).unwrap();
            drop(lock);
            check_pending(&f.dir).unwrap();
            recover_pending(&f.dir).unwrap();
            f.unchanged();
            apply(&f.dir, f.changes(), None).unwrap();
            assert_eq!(fs::read(f.dir.join("a.sav")).unwrap(), b"new-save");
        }
    }

    #[test]
    fn a_cut_journal_beside_moved_originals_is_still_refused() {
        let f = Fixture::new();
        let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
        let (dir, journal) = prepare(&f.dir, &root, f.changes()).unwrap().unwrap();
        publish_entry(&f.dir, &dir, 0, &journal.entries[0], &mut |_| Ok(())).unwrap();
        fs::write(dir.join(JOURNAL), b"{").unwrap();
        drop(lock);
        assert!(recover_pending(&f.dir).is_err());
        assert_eq!(fs::read(stage_name(&dir, "old", 0)).unwrap(), b"old-save");
    }

    #[test]
    fn a_damaged_journal_beside_a_file_set_aside_is_refused() {
        let f = Fixture::new();
        let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
        let (dir, _) = prepare(&f.dir, &root, f.changes()).unwrap().unwrap();
        fs::write(dir.join("rollback-new-0-0.bin"), b"new-save").unwrap();
        fs::write(dir.join(JOURNAL), b"{").unwrap();
        drop(lock);
        assert!(recover_pending(&f.dir).is_err());
    }

    #[test]
    fn a_cut_phase_marker_counts_as_not_written_and_recovery_finishes() {
        for torn in [&b""[..], &b"comm"[..], &[0u8; 9][..]] {
            let f = Fixture::new();
            let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
            let (dir, journal) = prepare(&f.dir, &root, f.changes()).unwrap().unwrap();
            for (i, entry) in journal.entries.iter().enumerate() { publish_entry(&f.dir, &dir, i, entry, &mut |_| Ok(())).unwrap(); }
            fs::write(dir.join(COMMITTED), torn).unwrap();
            fs::write(dir.join(ROLLED_BACK), &torn[..torn.len().min(4)]).unwrap();
            drop(lock);
            assert!(check_pending(&f.dir).is_err()); // recovery still to do, by recover_pending
            recover_pending(&f.dir).unwrap();
            f.unchanged();
            check_pending(&f.dir).unwrap();
        }
    }

    #[test]
    fn recovery_never_overwrites_an_external_edit_and_original_is_retained() {
        let f = Fixture::new();
        let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
        let (dir, journal) = prepare(&f.dir, &root, f.changes()).unwrap().unwrap();
        publish_entry(&f.dir, &dir, 0, &journal.entries[0], &mut |_| Ok(())).unwrap();
        fs::write(f.dir.join("a.sav"), b"external-newer-file").unwrap();
        drop(lock);
        assert!(recover_pending(&f.dir).is_err());
        assert_eq!(fs::read(f.dir.join("a.sav")).unwrap(), b"external-newer-file");
        assert_eq!(fs::read(stage_name(&dir, "old", 0)).unwrap(), b"old-save");
        assert!(check_pending(&f.dir).is_err());
    }

    #[test]
    fn completed_bundle_is_not_rolled_back_and_absent_original_is_preserved() {
        let f = Fixture::new();
        apply(&f.dir, f.changes(), None).unwrap();
        recover_pending(&f.dir).unwrap();
        assert_eq!(fs::read(f.dir.join("a.sav")).unwrap(), b"new-save");
        assert_eq!(fs::read(f.dir.join("a.achievements.json")).unwrap(), b"new-achievements");
        assert!(!f.dir.join("a.label.json").exists());
        let dir = fs::read_dir(f.dir.join(ROOT)).unwrap().flatten().find(|e| e.file_type().unwrap().is_dir()).unwrap().path();
        assert!(marker(&dir, COMMITTED).unwrap());
        assert_eq!(fs::read(stage_name(&dir, "old", 2)).unwrap(), b"old-label");
    }

    #[test]
    fn unexpected_targets_and_duplicate_paths_are_refused_before_any_file_moves() {
        let f = Fixture::new();
        for target in [f.dir.join("../foreign.sav"), f.dir.join("account.json"), f.dir.join(".hidden/a.sav")] {
            assert!(apply(&f.dir, vec![Change { target, expected_old: None, new_bytes: Some(b"new".to_vec()) }], None).is_err());
            f.unchanged();
        }
        let mut dup = f.changes();
        dup.push(Change { target: f.dir.join("a.sav"), expected_old: Some(sha256_hex(b"old-save")), new_bytes: Some(b"other".to_vec()) });
        assert!(apply(&f.dir, dup, None).is_err()); f.unchanged();
    }

    #[test]
    fn oversized_external_file_and_journal_are_refused_without_altering_bytes() {
        let f = Fixture::new();
        let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
        let (dir, journal) = prepare(&f.dir, &root, f.changes()).unwrap().unwrap();
        publish_entry(&f.dir, &dir, 0, &journal.entries[0], &mut |_| Ok(())).unwrap();
        let active = f.dir.join("a.sav");
        File::options().write(true).open(&active).unwrap().set_len(64 * 1024 * 1024).unwrap();
        drop(lock);
        assert!(recover_pending(&f.dir).is_err());
        assert_eq!(fs::metadata(&active).unwrap().len(), 64 * 1024 * 1024);
        assert_eq!(fs::read(stage_name(&dir, "old", 0)).unwrap(), b"old-save");
        let path = dir.join(JOURNAL);
        File::options().write(true).open(&path).unwrap().set_len(64 * 1024 * 1024).unwrap();
        assert!(check_pending(&f.dir).is_err());
        assert_eq!(fs::metadata(path).unwrap().len(), 64 * 1024 * 1024);
    }

    #[test]
    fn local_directory_crash_rolls_back_the_physical_folder_and_empty_directories() {
        let f = Fixture::new();
        let active = f.dir.join("ie3ogre");
        let staged = f.dir.join(".ie3ogre.restoring-test");
        fs::create_dir_all(active.join("save")).unwrap();
        fs::create_dir_all(active.join("empty-original")).unwrap();
        fs::create_dir_all(staged.join("save")).unwrap();
        fs::write(active.join("save/ina3O_save.dat"), b"original-folder").unwrap();
        fs::write(staged.join("save/ina3O_save.dat"), b"replacement-folder").unwrap();
        let change = RestoreChange { target: active.clone(), expected_old: restore_identity(&active, true).unwrap(), content: RestoreContent::Directory { sha256: restore_identity(&staged, true).unwrap().unwrap(), staged } };
        let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
        let (dir, journal) = prepare_plan(&f.dir, &root, vec![change.into()]).unwrap().unwrap();
        assert_eq!(journal.version, 2);
        assert_eq!(journal.entries[0].kind, EntryKind::LocalDirectory);
        publish_entry(&f.dir, &dir, 0, &journal.entries[0], &mut |_| Ok(())).unwrap();
        assert_eq!(fs::read(active.join("save/ina3O_save.dat")).unwrap(), b"replacement-folder");
        assert_eq!(fs::read(stage_name(&dir, "old", 0).join("save/ina3O_save.dat")).unwrap(), b"original-folder");
        drop(lock);
        assert!(check_pending(&f.dir).is_err());
        recover_pending(&f.dir).unwrap();
        assert_eq!(fs::read(active.join("save/ina3O_save.dat")).unwrap(), b"original-folder");
        assert!(active.join("empty-original").is_dir());
        assert!(marker(&dir, ROLLED_BACK).unwrap());
    }

    #[test]
    fn local_directory_recovery_refuses_an_external_new_file_and_retains_original() {
        let f = Fixture::new();
        let active = f.dir.join("ie3ogre");
        let staged = f.dir.join(".ie3ogre.restoring-test");
        fs::create_dir_all(active.join("save")).unwrap();
        fs::create_dir_all(staged.join("save")).unwrap();
        fs::write(active.join("save/ina3O_save.dat"), b"original").unwrap();
        fs::write(staged.join("save/ina3O_save.dat"), b"replacement").unwrap();
        let change = RestoreChange { target: active.clone(), expected_old: restore_identity(&active, true).unwrap(), content: RestoreContent::Directory { sha256: restore_identity(&staged, true).unwrap().unwrap(), staged } };
        let (root, lock) = recovery_lock(&f.dir, true).unwrap().unwrap();
        let (dir, journal) = prepare_plan(&f.dir, &root, vec![change.into()]).unwrap().unwrap();
        publish_entry(&f.dir, &dir, 0, &journal.entries[0], &mut |_| Ok(())).unwrap();
        fs::write(active.join("save/external.dat"), b"external-new-file").unwrap();
        drop(lock);
        assert!(recover_pending(&f.dir).is_err());
        assert_eq!(fs::read(active.join("save/external.dat")).unwrap(), b"external-new-file");
        assert_eq!(fs::read(stage_name(&dir, "old", 0).join("save/ina3O_save.dat")).unwrap(), b"original");
        assert!(check_pending(&f.dir).is_err());
    }

    #[test]
    fn final_commit_rechecks_installed_and_unchanged_files_without_overwriting_external_edits() {
        let f = Fixture::new();
        let changes = vec![
            RestoreChange { target: f.dir.join("a.sav"), expected_old: Some(sha256_hex(b"old-save")), content: RestoreContent::File(Some(b"new-save".to_vec())) },
            RestoreChange { target: f.dir.join("a.achievements.json"), expected_old: Some(sha256_hex(b"old-achievements")), content: RestoreContent::File(Some(b"old-achievements".to_vec())) },
            RestoreChange { target: f.dir.join("a.label.json"), expected_old: Some(sha256_hex(b"old-label")), content: RestoreContent::File(Some(b"new-label".to_vec())) },
        ];
        let result = apply_plan_with_hook(&f.dir, changes.into_iter().map(Into::into).collect(), None, true, |step| {
            if step == Step::Installed(0) { fs::write(f.dir.join("a.achievements.json"), b"external-achievements")?; }
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(fs::read(f.dir.join("a.sav")).unwrap(), b"old-save");
        assert_eq!(fs::read(f.dir.join("a.label.json")).unwrap(), b"old-label");
        assert_eq!(fs::read(f.dir.join("a.achievements.json")).unwrap(), b"external-achievements");
        check_pending(&f.dir).unwrap();
    }

    #[test]
    fn local_restore_limit_does_not_expand_cloud_protocol_files() {
        let f = Fixture::new();
        let active = f.dir.join("a.sav");
        let bytes = vec![1; 300 * 1024];
        assert!(apply(&f.dir, vec![Change { target: active.clone(), expected_old: Some(sha256_hex(b"old-save")), new_bytes: Some(bytes.clone()) }], None).is_err());
        assert_eq!(fs::read(&active).unwrap(), b"old-save");
        apply_restore(&f.dir, vec![RestoreChange { target: active.clone(), expected_old: Some(sha256_hex(b"old-save")), content: RestoreContent::File(Some(bytes.clone())) }], None).unwrap();
        assert_eq!(fs::read(active).unwrap(), bytes);
    }
}
