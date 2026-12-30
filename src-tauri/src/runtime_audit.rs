//! Read-only inventory of executable-looking entries immediately at the
//! player's desktop roots. This is not a migration or a cleanup tool.
//!
//! Only launcher-recognised runtime names can be compared with the current
//! game folder. Other executable names are counted, never opened or returned.
//! Exact comparisons are bounded and non-following; a missing, linked, busy
//! or changed file is not evidence that an original can safely be removed.
use super::{directory, linked, runtime_names, safe_name};
use crate::paths::Paths;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs::{self, File, Metadata, OpenOptions}, io::{self, Read}, path::Path, time::{Duration, Instant}};

const MAX_ENTRIES: usize = 2048;
const MAX_BYTES: u64 = 512 * 1024 * 1024;
const MAX_TIME: Duration = Duration::from_secs(3);

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RootRuntimeAudit {
    pub role: &'static str,
    pub active: bool,
    pub absent: bool,
    pub known: usize,
    pub other: usize,
    pub bytes: u64,
    pub matching: usize,
    pub different: usize,
    pub missing_copy: usize,
    pub unchecked: usize,
    pub partial: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeAudit {
    pub layout: &'static str,
    pub game_folder_present: bool,
    pub roots: Vec<RootRuntimeAudit>,
}

struct Budget { entries: usize, bytes: u64, deadline: Instant }
impl Budget {
    fn new() -> Self { Self { entries: MAX_ENTRIES, bytes: MAX_BYTES, deadline: Instant::now() + MAX_TIME } }
    fn time(&self) -> bool { Instant::now() < self.deadline }
    fn entry(&mut self) -> bool {
        if self.entries == 0 || !self.time() { return false; }
        self.entries -= 1;
        true
    }
}

fn known_names() -> BTreeSet<String> {
    // Same built-in executable identities as the layout planner; this audit
    // deliberately does not open a custom kit or infer arbitrary filenames.
    runtime_names(crate::cartridge::versions()).into_iter()
        .filter(|n| n.ends_with(".exe") || (safe_name(n) && !n.starts_with("achievements") && !n.starts_with("3ds-"))).collect()
}

fn known(name: &str, names: &BTreeSet<String>) -> bool {
    names.contains(name) || (cfg!(windows) && names.iter().any(|n| n.eq_ignore_ascii_case(name)))
}

fn looks_executable(name: &str, meta: &Metadata) -> bool {
    if name.to_ascii_lowercase().ends_with(".exe") { return !meta.file_type().is_dir() || linked(meta); }
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        // Unix root entries carrying execute bits may be a player's script or
        // another program. Count them only as unmanaged if not recognised.
        if meta.file_type().is_file() && meta.permissions().mode() & 0o111 != 0 { return true; }
    }
    false
}

fn open_regular_read(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)] {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC);
    }
    #[cfg(windows)] {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: do not follow the final entry if it
        // was replaced after the directory scan.
        options.custom_flags(0x0020_0000);
    }
    options.open(path)
}

fn regular_metadata(path: &Path) -> io::Result<Metadata> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.file_type().is_file() || linked(&meta) { return Err(io::Error::other("Not a regular runtime file")); }
    Ok(meta)
}

fn stable(a: &Metadata, b: &Metadata) -> bool {
    a.len() == b.len() && a.modified().ok().zip(b.modified().ok()).is_some_and(|(a, b)| a == b)
}

fn contained(path: &Path, root: &Path) -> bool {
    path.canonicalize().is_ok_and(|p| p.parent() == Some(root))
}

fn checked_digest(path: &Path, root: &Path, before: &Metadata, budget: &mut Budget) -> Option<[u8; 32]> {
    if !budget.time() || before.len() > budget.bytes || !contained(path, root) { return None; }
    let mut file = open_regular_read(path).ok()?;
    let opened = file.metadata().ok()?;
    if !opened.file_type().is_file() || linked(&opened) || !stable(before, &opened) { return None; }
    let mut sha = Sha256::new();
    let mut read = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        if !budget.time() { return None; }
        // Read at most one byte past the original length so a growing file
        // cannot turn the audit into an unbounded read.
        let cap = buffer.len().min(before.len().saturating_sub(read).saturating_add(1) as usize);
        let n = file.read(&mut buffer[..cap]).ok()?;
        if n == 0 { break; }
        read = read.saturating_add(n as u64);
        budget.bytes = budget.bytes.saturating_sub(n as u64);
        if read > before.len() { return None; }
        sha.update(&buffer[..n]);
    }
    if read != before.len() || !stable(before, &file.metadata().ok()?) || !contained(path, root) || !stable(before, &regular_metadata(path).ok()?) { return None; }
    Some(sha.finalize().into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Comparison { Matching, Different, Missing, Unchecked }

fn compare(source: &Path, source_root: &Path, active_dir: &Path, active_root: Option<&Path>, source_meta: &Metadata, budget: &mut Budget) -> Comparison {
    let Some(name) = source.file_name() else { return Comparison::Unchecked; };
    let Some(active_root) = active_root else {
        return if active_dir.symlink_metadata().is_err_and(|e| e.kind() == io::ErrorKind::NotFound) { Comparison::Missing } else { Comparison::Unchecked };
    };
    let target = active_dir.join(name);
    let target_meta = match regular_metadata(&target) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Comparison::Missing,
        Err(_) => return Comparison::Unchecked,
    };
    if !contained(source, source_root) || !contained(&target, active_root) { return Comparison::Unchecked; }
    if source_meta.len() != target_meta.len() { return Comparison::Different; }
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        if source_meta.permissions().mode() & 0o111 != target_meta.permissions().mode() & 0o111 { return Comparison::Different; }
    }
    if source_meta.len().saturating_add(target_meta.len()) > budget.bytes { return Comparison::Unchecked; }
    let Some(a) = checked_digest(source, source_root, source_meta, budget) else { return Comparison::Unchecked; };
    let Some(b) = checked_digest(&target, active_root, &target_meta, budget) else { return Comparison::Unchecked; };
    // A copy changing while its counterpart was being read is not identical.
    if !regular_metadata(source).is_ok_and(|m| stable(source_meta, &m)) || !regular_metadata(&target).is_ok_and(|m| stable(&target_meta, &m)) { return Comparison::Unchecked; }
    if a == b { Comparison::Matching } else { Comparison::Different }
}

fn root_audit(root: &Path, role: &'static str, active_dir: &Path, active_root: Option<&Path>, names: &BTreeSet<String>, budget: &mut Budget) -> RootRuntimeAudit {
    let mut row = RootRuntimeAudit { role, active: root == active_dir, absent: false, known: 0, other: 0, bytes: 0, matching: 0, different: 0, missing_copy: 0, unchecked: 0, partial: false };
    let root_real = match fs::symlink_metadata(root) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => { row.absent = true; return row; },
        Ok(m) if m.file_type().is_dir() && !linked(&m) => root.canonicalize().ok(),
        _ => None,
    };
    let Some(root_real) = root_real else { row.partial = true; return row; };
    row.active |= active_root == Some(root_real.as_path());
    let Ok(entries) = fs::read_dir(root) else { row.partial = true; return row; };
    for entry in entries {
        if !budget.entry() { row.partial = true; break; }
        let Ok(entry) = entry else { row.partial = true; continue; };
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        let Ok(meta) = path.symlink_metadata() else { row.partial = true; continue; };
        if !known(&name, names) {
            if looks_executable(&name, &meta) { row.other += 1; }
            continue;
        }
        row.known += 1;
        if !meta.file_type().is_file() || linked(&meta) {
            row.unchecked += 1;
            row.partial = true;
            continue;
        }
        if let Some(total) = row.bytes.checked_add(meta.len()) { row.bytes = total; }
        else { row.bytes = u64::MAX; row.partial = true; }
        // These are already in the game's selected folder. Do not compare a
        // file with itself or call it an expendable duplicate.
        if row.active { continue; }
        match compare(&path, &root_real, active_dir, active_root, &meta, budget) {
            Comparison::Matching => row.matching += 1,
            Comparison::Different => row.different += 1,
            Comparison::Missing => row.missing_copy += 1,
            Comparison::Unchecked => { row.unchecked += 1; row.partial = true; },
        }
    }
    row
}

fn inspect(paths: &Paths, names: &BTreeSet<String>, budget: &mut Budget) -> RuntimeAudit {
    let active = paths.game();
    let active_root = directory(&active).then(|| active.canonicalize().ok()).flatten();
    let same_root = paths.data == paths.local || (directory(&paths.data) && directory(&paths.local) && paths.data.canonicalize().ok().zip(paths.local.canonicalize().ok()).is_some_and(|(a, b)| a == b));
    let roots = if same_root {
        vec![root_audit(&paths.data, "combined", &active, active_root.as_deref(), names, budget)]
    } else {
        vec![root_audit(&paths.data, "data", &active, active_root.as_deref(), names, budget), root_audit(&paths.local, "local", &active, active_root.as_deref(), names, budget)]
    };
    RuntimeAudit { layout: if paths.single { "flat" } else { "grouped" }, game_folder_present: active_root.is_some(), roots }
}

pub fn snapshot(paths: &Paths) -> RuntimeAudit { inspect(paths, &known_names(), &mut Budget::new()) }

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            static ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let p = std::env::temp_dir().join(format!("ie-runtime-audit-{}-{}", std::process::id(), ID.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
            fs::create_dir(&p).unwrap(); Self(p)
        }
        fn file(&self, name: &str, bytes: &[u8]) { let p = self.0.join(name); fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, bytes).unwrap(); }
    }
    impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    fn names() -> BTreeSet<String> { ["ie1.exe", "ie2.exe", "clockwork.exe"].into_iter().map(String::from).collect() }

    #[test]
    fn flat_root_is_active_not_a_cleanup_candidate() {
        let f = Fixture::new();
        f.file("ie1.exe", b"old runtime"); f.file("unrelated.exe", b"unmanaged"); f.file("saves/fixture.sav", b"save");
        let a = inspect(&Paths::single(f.0.clone()), &names(), &mut Budget::new());
        let row = &a.roots[0];
        assert_eq!(a.layout, "flat"); assert!(row.active); assert_eq!(row.known, 1); assert_eq!(row.other, 1);
        assert_eq!((row.matching, row.different, row.missing_copy, row.unchecked), (0,0,0,0));
        assert_eq!(fs::read(f.0.join("ie1.exe")).unwrap(), b"old runtime");
    }

    #[test]
    fn grouped_root_compares_only_known_binaries_and_preserves_every_original() {
        let f = Fixture::new();
        f.file("ie1.exe", b"same"); f.file("game/ie1.exe", b"same");
        f.file("ie2.exe", b"old"); f.file("game/ie2.exe", b"new");
        f.file("clockwork.exe", b"only original");
        f.file("unknown-secret.exe", b"never inspected"); f.file("game/unknown-secret.exe", b"ignored");
        f.file("saves/fixture.sav", b"original save");
        let a = inspect(&Paths::catalog(f.0.clone()), &names(), &mut Budget::new());
        let row = &a.roots[0];
        assert_eq!(a.layout, "grouped"); assert!(!row.active); assert_eq!(row.known, 3); assert_eq!(row.other, 1);
        assert_eq!((row.matching, row.different, row.missing_copy, row.unchecked), (1,1,1,0));
        assert_eq!(fs::read(f.0.join("ie2.exe")).unwrap(), b"old");
        assert_eq!(fs::read(f.0.join("saves/fixture.sav")).unwrap(), b"original save");
        assert!(!serde_json::to_string(&a).unwrap().contains("unknown-secret"));
    }

    #[test]
    fn separate_desktop_roots_and_bounded_comparison_are_explicit() {
        let f = Fixture::new();
        f.file("data/ie1.exe", b"same"); f.file("local/game/ie1.exe", b"same");
        f.file("local/ie2.exe", b"legacy");
        let paths = Paths { data: f.0.join("data"), local: f.0.join("local"), shots: f.0.join("shots"), single: false };
        let mut budget = Budget::new(); budget.bytes = 1;
        let a = inspect(&paths, &names(), &mut budget);
        assert_eq!(a.roots.iter().map(|r| r.role).collect::<Vec<_>>(), ["data", "local"]);
        assert_eq!(a.roots[0].unchecked, 1); assert!(a.roots[0].partial);
        assert_eq!(a.roots[1].missing_copy, 1);
        assert_eq!(fs::read(f.0.join("data/ie1.exe")).unwrap(), b"same");
    }

    #[cfg(unix)]
    #[test]
    fn linked_source_target_and_root_are_not_verified_or_traversed() {
        use std::os::unix::fs::symlink;
        let f = Fixture::new(); let external = Fixture::new();
        external.file("outside.exe", b"private outside");
        f.file("game/ie1.exe", b"same"); symlink(external.0.join("outside.exe"), f.0.join("ie1.exe")).unwrap();
        f.file("ie2.exe", b"same"); symlink(external.0.join("outside.exe"), f.0.join("game/ie2.exe")).unwrap();
        let a = inspect(&Paths::catalog(f.0.clone()), &names(), &mut Budget::new());
        assert_eq!(a.roots[0].unchecked, 2); assert_eq!(a.roots[0].matching, 0); assert!(a.roots[0].partial);
        symlink(&external.0, f.0.join("linked-root")).unwrap();
        let a = inspect(&Paths::single(f.0.join("linked-root")), &names(), &mut Budget::new());
        assert_eq!(a.roots[0].known, 0); assert!(a.roots[0].partial);
        assert_eq!(fs::read(external.0.join("outside.exe")).unwrap(), b"private outside");
    }
}
