//! Recoverable publication of a complete local cloud bundle. All new bytes are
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
const MAX_JOURNAL: usize = 32 * 1024;
const COMMITTED: &str = "committed";
const ROLLED_BACK: &str = "rolled-back";

pub(super) struct Change { pub target: PathBuf, pub expected_old: Option<String>, pub new_bytes: Option<Vec<u8>> }
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry { target: PathBuf, old_sha: Option<String>, new_sha: Option<String> }
#[derive(Debug, Serialize, Deserialize)]
struct Journal { version: u8, entries: Vec<Entry> }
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
fn hash_file(path: &Path) -> io::Result<Option<String>> { optional_file(path).map(|v| v.as_deref().map(sha256_hex)) }
fn durable_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = OpenOptions::new().create_new(true).write(true).open(path)?;
    f.write_all(bytes)?;
    f.sync_all()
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
fn relative_target(path: &Path) -> io::Result<Vec<String>> {
    let parts: Option<Vec<_>> = path.components().map(|c| match c { Component::Normal(s) => s.to_str().filter(|s| crate::saves::valid_name(s)).map(String::from), _ => None }).collect();
    let parts = parts.ok_or_else(|| invalid("Invalid cloud recovery path"))?;
    let allowed = match parts.as_slice() {
        [file] => [".sav", ".achievements.json", ".label.json", ".marks.json"].iter().any(|ext| file.ends_with(ext)),
        [_, file] => file == "achievements.json" || ["ina3O_save.dat", "ina3B_save.dat", "ina3S_save.dat"].contains(&file.as_str()),
        [_, folder, file] => folder == "save" && ["ina3O_save.dat", "ina3B_save.dat", "ina3S_save.dat"].contains(&file.as_str()),
        _ => false,
    };
    if !allowed { return Err(invalid("Unexpected cloud bundle recovery target")); }
    Ok(parts)
}
fn target_path(root: &Path, relative: &Path, create_parents: bool) -> io::Result<PathBuf> {
    let parts = relative_target(relative)?;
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
    if journal.version != 1 || journal.entries.is_empty() || journal.entries.len() > MAX_ENTRIES { return Err(invalid("Invalid cloud recovery journal")); }
    let mut seen = BTreeSet::new();
    for entry in &journal.entries {
        relative_target(&entry.target)?;
        let valid_sha = |sha: &Option<String>| sha.as_ref().is_none_or(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()));
        if !seen.insert(entry.target.to_string_lossy().to_ascii_lowercase()) || !valid_sha(&entry.old_sha) || !valid_sha(&entry.new_sha) || entry.old_sha == entry.new_sha {
            return Err(invalid("Invalid or repeated cloud recovery entry"));
        }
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
    if bytes != name.as_bytes() { return Err(invalid("Invalid cloud recovery phase marker")); }
    Ok(true)
}
fn finish_marker(dir: &Path, name: &str) -> io::Result<()> {
    durable_write(&dir.join(name), name.as_bytes())?;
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
fn prepare(saves: &Path, root: &Path, changes: Vec<Change>) -> io::Result<Option<(PathBuf, Journal)>> {
    if changes.len() > MAX_ENTRIES { return Err(invalid("Too many cloud bundle files")); }
    let mut entries = Vec::new(); let mut new_bytes = Vec::new();
    for change in changes {
        let relative = change.target.strip_prefix(saves).map_err(|_| invalid("Cloud target outside saves"))?.to_path_buf();
        let target = target_path(saves, &relative, false)?;
        let old_sha = hash_file(&target)?;
        if old_sha != change.expected_old { return Err(invalid("Local file changed before cloud transaction")); }
        if change.new_bytes.as_ref().is_some_and(|b| b.len() > MAX_BUNDLE_FILE) { return Err(invalid("Staged cloud file exceeds its size limit")); }
        let new_sha = change.new_bytes.as_deref().map(sha256_hex);
        if old_sha != new_sha { entries.push(Entry { target: relative, old_sha, new_sha }); new_bytes.push(change.new_bytes); }
    }
    if entries.is_empty() { return Ok(None); }
    let journal = Journal { version: 1, entries };
    validate_journal(&journal)?;
    let dir = fresh_dir(root)?;
    for (i, bytes) in new_bytes.into_iter().enumerate() {
        if let Some(bytes) = bytes { durable_write(&stage_name(&dir, "new", i), &bytes)?; }
    }
    // The complete immutable plan and staged bytes are durable before the
    // first original leaves its active location.
    durable_write(&dir.join(JOURNAL), &serde_json::to_vec_pretty(&journal).map_err(io::Error::other)?)?;
    sync_dir(&dir)?;
    Ok(Some((dir, journal)))
}
fn publish_entry(saves: &Path, dir: &Path, i: usize, entry: &Entry, hook: &mut impl FnMut(Step) -> io::Result<()>) -> io::Result<()> {
    hook(Step::Before(i))?;
    let target = target_path(saves, &entry.target, true)?;
    if hash_file(&target)? != entry.old_sha { return Err(invalid("Local file changed during cloud transaction")); }
    let staged = stage_name(dir, "new", i);
    if hash_file(&staged)? != entry.new_sha { return Err(invalid("Staged cloud file could not be verified")); }
    if entry.old_sha.is_some() { move_synced(&target, &stage_name(dir, "old", i))?; }
    hook(Step::OriginalMoved(i))?;
    if entry.new_sha.is_some() { move_synced(&staged, &target)?; }
    hook(Step::Installed(i))?;
    Ok(())
}
fn retain_failed_new(target: &Path, dir: &Path, i: usize) -> io::Result<()> {
    let name = (0..10000).map(|n| stage_name(dir, &format!("rollback-new-{n}"), i)).find(|p| was_missing(p)).ok_or_else(|| invalid("No free cloud recovery file"))?;
    move_synced(target, &name)
}
fn rollback_entry(saves: &Path, dir: &Path, i: usize, entry: &Entry) -> io::Result<()> {
    let target = target_path(saves, &entry.target, false)?;
    let old = stage_name(dir, "old", i);
    let old_hash = hash_file(&old)?;
    let current = hash_file(&target)?;
    if old_hash.is_some() && old_hash != entry.old_sha { return Err(invalid("Cloud recovery original checksum differs")); }
    if current == entry.old_sha { return Ok(()); } // not published, or already restored exactly
    if entry.old_sha.is_some() {
        if old_hash != entry.old_sha { return Err(invalid("Original cloud recovery file is missing")); }
        if current.is_some() {
            if current != entry.new_sha { return Err(invalid("Local file changed externally during cloud recovery")); }
            retain_failed_new(&target, dir, i)?;
        }
        let restored = target_path(saves, &entry.target, true)?;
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
    let Some(bytes) = optional_file_bounded(&path, MAX_JOURNAL)? else {
        // Preparation only writes new files before the journal. If any
        // original exists without a valid journal, refuse to guess.
        for entry in fs::read_dir(dir)? { if entry?.file_name().to_string_lossy().starts_with("old-") { return Err(invalid("Cloud recovery journal is missing")); } }
        return Ok(None);
    };
    let journal: Journal = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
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
fn recovery_error(e: io::Error) -> String { api_err_with("cloud.errors.applyRecovery", &[("detail", e.to_string())], "Cloud save recovery is pending; original files have been retained") }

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
fn apply_with_hook(saves: &Path, changes: Vec<Change>, anchor: Option<&Path>, mut hook: impl FnMut(Step) -> io::Result<()>) -> Result<(), String> {
    let local_error = |e: io::Error| api_err_with("cloud.errors.storageFailed", &[("detail", e.to_string())], "Could not publish complete cloud save files");
    let (root, _lock) = recovery_lock(saves, true).map_err(local_error)?.ok_or_else(|| local_error(invalid("Missing cloud recovery lock")))?;
    inspect_pending(saves, &root, true).map_err(recovery_error)?;
    let Some((dir, journal)) = prepare(saves, &root, changes).map_err(local_error)? else { return Ok(()); };
    let publication = (|| {
        for (i, entry) in journal.entries.iter().enumerate() { publish_entry(saves, &dir, i, entry, &mut hook)?; }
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
}
