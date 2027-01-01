//! A structured desktop runtime folder, without migrating the player's data.
//!
//! The old IE_RECOMP_DIR layout placed prepared binaries, packs, libraries and
//! per-edition art at the root. The optional organised layout keeps the existing
//! settings, saves, mods, backups and cartridge copies exactly where they are.
//! We copy recognised generated files only. A copy has a start marker and an
//! atomic activation marker; until activation the launcher reads the old layout.
//! Existing destinations are never overwritten, even after an interrupted copy.
use crate::{cartridge::Version, paths::Paths};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use rand_core06::RngCore;
use std::path::{Path, PathBuf};

#[path = "runtime_audit.rs"]
mod runtime_audit;
pub use runtime_audit::{snapshot as audit_runtime, RuntimeAudit};

pub const LAYOUT_VAR: &str = "IE_RECOMP_LAYOUT";
const START: &str = ".ie-recomp-copy-v1";
const READY: &str = ".ie-recomp-layout-ready-v1";
const MAGIC: &[u8] = b"IE Recomp: verified layout copy v1\n";
const TEMP_PREFIX: &str = ".ie-recomp-copy-tmp-v1-";

fn linked(meta: &fs::Metadata) -> bool {
    if meta.file_type().is_symlink() { return true; }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // A junction or another reparse point is not a normal runtime directory/file.
        if meta.file_attributes() & 0x400 != 0 { return true; }
    }
    false
}

fn regular(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !linked(&m))
}

fn directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !linked(&m))
}

fn marked(dir: &Path) -> bool {
    directory(dir) && regular(&dir.join(START)) && fs::metadata(dir.join(START)).is_ok_and(|m| m.len() == MAGIC.len() as u64)
        && fs::read(dir.join(START)).is_ok_and(|b| b == MAGIC)
}

/// The ready marker is only published after every required copy is verified.
pub fn copy_ready(dir: &Path) -> bool {
    marked(dir) && regular(&dir.join(READY)) && fs::metadata(dir.join(READY)).is_ok_and(|m| m.len() == 0)
}

/// Readers must also reject a damaged marker, not mistake a partly copied icon
/// for a new non-migrated extraction. A normal prepared directory has neither marker.
pub fn copy_in_progress(dir: &Path) -> bool {
    directory(dir) && !copy_ready(dir)
        && (dir.join(START).symlink_metadata().is_ok() || dir.join(READY).symlink_metadata().is_ok())
}

pub fn organised(root: &Path) -> bool {
    copy_ready(&root.join("game"))
}

fn requested() -> bool {
    std::env::var_os(LAYOUT_VAR).is_some_and(|v| v == "organized")
}

pub fn select_paths(root: PathBuf, want_organised: bool) -> Paths {
    if want_organised && organised(&root) { Paths::catalog(root) } else { Paths::single(root) }
}

pub fn override_paths(root: PathBuf) -> Paths {
    select_paths(root, requested())
}

/// Status of an explicitly overridden desktop directory, not of a normal
/// installation. Use the same marker and opt-in as Paths selects, not whether
/// an arbitrary game/ directory happens to exist.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OverrideLayoutStatus { Organised, Legacy, Incomplete, Refused }

impl OverrideLayoutStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Organised => "organized",
            Self::Legacy => "legacy",
            Self::Incomplete => "incomplete",
            Self::Refused => "refused",
        }
    }
}

pub fn override_layout_status(root: &Path, want_organised: bool) -> OverrideLayoutStatus {
    if !want_organised { return OverrideLayoutStatus::Legacy; }
    if organised(root) { OverrideLayoutStatus::Organised }
    else if copy_in_progress(&root.join("game")) { OverrideLayoutStatus::Incomplete }
    else { OverrideLayoutStatus::Refused }
}

/// No status is shown for the standard desktop layout; only an explicit
/// IE_RECOMP_DIR uses this optional migration and can fall back to the old one.
pub fn override_status() -> Option<OverrideLayoutStatus> {
    let root = std::env::var_os("IE_RECOMP_DIR").map(PathBuf::from)?;
    Some(override_layout_status(&root, requested()))
}

fn create_marker(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut f = OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(contents)?;
    f.sync_all()
}

/// Reserve the destination, or resume a copy that this implementation started.
/// A pre-existing unmarked directory/file, even an empty one, is a conflict.
fn begin(dir: &Path) -> Result<bool, String> {
    if copy_ready(dir) {
        return Ok(false);
    }
    // Only the exact marker proves this implementation reserved the directory.
    // Other marker shapes remain a conflict, even though readers treat them as incomplete.
    if marked(dir) && copy_in_progress(dir) {
        return Ok(true);
    }
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        if !directory(parent) {
            return Err("Copy destination parent is not a regular directory".into());
        }
    }
    fs::create_dir(dir).map_err(|e| format!("Destination already present or unavailable: {e}"))?;
    create_marker(&dir.join(START), MAGIC).map_err(|e| e.to_string())?;
    Ok(true)
}

fn finish(dir: &Path) -> Result<(), String> {
    // All file contents and permissions have been synced. Publishing an empty
    // marker with create_new is atomic, and cannot replace another file.
    #[cfg(unix)]
    File::open(dir).and_then(|f| f.sync_all()).map_err(|e| e.to_string())?;
    if let Err(e) = create_marker(&dir.join(READY), b"") {
        if !copy_ready(dir) { return Err(e.to_string()); }
    }
    // The verified files are durable before the marker. If this last directory
    // sync is unsupported, the worst case after power loss is the old layout.
    #[cfg(unix)]
    let _ = File::open(dir).and_then(|f| f.sync_all());
    Ok(())
}

fn same_file(a: &Path, b: &Path) -> Result<bool, String> {
    if !regular(a) || !regular(b) {
        return Ok(false);
    }
    let a_meta = fs::metadata(a).map_err(|e| e.to_string())?;
    let b_meta = fs::metadata(b).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // An identical resumed binary without its executable bits is not usable.
        if a_meta.permissions().mode() & 0o111 != b_meta.permissions().mode() & 0o111 { return Ok(false); }
    }
    Ok(a_meta.len() == b_meta.len() && crate::updates::sha256_file(a)? == crate::updates::sha256_file(b)?)
}

/// A source symlink may be one of the runtime's SDL library aliases. Only a
/// regular file within the chosen source root may be dereferenced. In
/// particular we never traverse a linked directory or read outside that root.
fn source_file(source: &Path, source_root: &Path) -> Result<PathBuf, String> {
    let resolved = source.canonicalize().map_err(|e| e.to_string())?;
    if !resolved.starts_with(source_root) || !regular(&resolved) {
        return Err("Copy source is outside the runtime directory or is not a regular file".into());
    }
    let meta = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if linked(&meta) {
        if !meta.file_type().is_symlink() { return Err("Unexpected runtime reparse point".into()); }
        let library = |p: &Path| p.file_name().and_then(|n| n.to_str()).is_some_and(shared_library);
        let same_dir = source.parent().and_then(|p| p.canonicalize().ok()).as_deref() == resolved.parent();
        if !same_dir || !library(source) || !library(&resolved) {
            return Err("Only an adjacent runtime library alias may be copied".into());
        }
    }
    Ok(resolved)
}

/// A private staging file is never a player's original. Remove only the staging
/// name created by this invocation, not any existing destination or source.
struct TempFile(PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
}

fn temp_file(dir: &Path) -> Result<(TempFile, File), String> {
    let mut random = [0u8; 16];
    rand_core06::OsRng.try_fill_bytes(&mut random).map_err(|e| e.to_string())?;
    let name = format!("{TEMP_PREFIX}{}", random.iter().map(|b| format!("{b:02x}")).collect::<String>());
    let path = dir.join(name);
    let output = OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
    Ok((TempFile(path), output))
}

fn copy_checked(source: &Path, to: &Path, source_root: &Path) -> Result<(), String> {
    let source = source_file(source, source_root)?;
    // A resumed operation can reuse verified files only. A differing file is a
    // conflict, never an invitation to erase or overwrite it.
    if fs::symlink_metadata(to).is_ok() {
        return if same_file(&source, to)? { Ok(()) } else { Err("Destination contains different data".into()) };
    }
    let original = fs::metadata(&source).map_err(|e| e.to_string())?;
    let mut input = File::open(&source).map_err(|e| e.to_string())?;
    let parent = to.parent().ok_or("Missing destination parent")?;
    let (temp, mut output) = temp_file(parent)?;
    io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
    output.set_permissions(original.permissions()).map_err(|e| e.to_string())?;
    output.sync_all().map_err(|e| e.to_string())?;
    drop(output);
    if !same_file(&source, &temp.0)? {
        return Err("Copy verification failed".into());
    }
    // A hard link publishes a fully verified file without clobbering a name
    // someone created while the copy ran. It is not a link to the OLD file.
    match fs::hard_link(&temp.0, to) {
        Ok(()) => Ok(()),
        Err(_) if fs::symlink_metadata(to).is_ok() => {
            if same_file(&source, to)? { Ok(()) } else { Err("Destination contains different data".into()) }
        }
        // Some drives (e.g. FAT) cannot create hard links. The exclusive
        // destination remains unpublished until the whole runtime is verified.
        Err(_) => {
            let mut input = File::open(&temp.0).map_err(|e| e.to_string())?;
            let mut output = OpenOptions::new().write(true).create_new(true).open(to).map_err(|e| e.to_string())?;
            io::copy(&mut input, &mut output).map_err(|e| e.to_string())?;
            output.set_permissions(original.permissions()).map_err(|e| e.to_string())?;
            output.sync_all().map_err(|e| e.to_string())?;
            drop(output);
            if same_file(&source, to)? { Ok(()) } else { Err("Copy verification failed".into()) }
        }
    }
}

fn internal(name: &std::ffi::OsStr) -> bool {
    name == START || name == READY || name.to_string_lossy().starts_with(TEMP_PREFIX)
}

fn child_names(dir: &Path) -> Result<BTreeSet<std::ffi::OsString>, String> {
    if !directory(dir) { return Err("Expected a regular directory".into()); }
    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let mut names = BTreeSet::new();
    for entry in entries {
        let name = entry.file_name();
        // Runtime/illustration folders never contain repository or tool metadata.
        // Do not descend into an accidental checkout, even within a recognised folder.
        if matches!(name.to_string_lossy().to_ascii_lowercase().as_str(), ".git" | ".gitmodules" | ".hg" | ".svn" | ".codex" | ".agents") {
            return Err("Unexpected repository metadata in generated directory".into());
        }
        if !internal(&name) { names.insert(name); }
    }
    Ok(names)
}

fn copy_entry(source: &Path, to: &Path, source_root: &Path, depth: usize) -> Result<(), String> {
    if depth > 12 {
        return Err("Generated directory nested too deeply".into());
    }
    let meta = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if meta.is_dir() && !linked(&meta) {
        if fs::symlink_metadata(to).is_err() {
            fs::create_dir(to).map_err(|e| e.to_string())?;
        }
        if !directory(to) {
            return Err("Destination is not a regular directory".into());
        }
        let names = child_names(source)?;
        for name in &names {
            copy_entry(&source.join(name), &to.join(name), source_root, depth + 1)?;
        }
        if child_names(to)? != names {
            return Err("Destination has files not present in the source".into());
        }
        #[cfg(unix)]
        File::open(to).and_then(|f| f.sync_all()).map_err(|e| e.to_string())?;
        Ok(())
    } else {
        copy_checked(source, to, source_root)
    }
}

/// A final whole-tree check ensures source content did not change earlier in a
/// long copy. No destination is written during this check.
fn verify_entry(source: &Path, to: &Path, source_root: &Path, depth: usize) -> Result<(), String> {
    if depth > 12 { return Err("Generated directory nested too deeply".into()); }
    let meta = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if meta.is_dir() && !linked(&meta) {
        let names = child_names(source)?;
        if !directory(to) || child_names(to)? != names {
            return Err("Directory changed while being copied".into());
        }
        for name in names {
            verify_entry(&source.join(&name), &to.join(name), source_root, depth + 1)?;
        }
    } else if !same_file(&source_file(source, source_root)?, to)? {
        return Err("Source changed during copy; keeping the old layout".into());
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn available_space(path: &Path) -> io::Result<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(free) }
}

#[cfg(unix)]
pub(crate) fn available_space(path: &Path) -> io::Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut info = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    let ok = unsafe { libc::statvfs(path.as_ptr(), info.as_mut_ptr()) };
    if ok != 0 { return Err(io::Error::last_os_error()); }
    let info = unsafe { info.assume_init() };
    Ok((info.f_bavail as u64).saturating_mul(info.f_frsize as u64))
}

#[cfg(not(any(windows, unix)))]
pub(crate) fn available_space(_path: &Path) -> io::Result<u64> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "Available storage unknown"))
}

fn copy_budget(source: &Path, dest: &Path, source_root: &Path, depth: usize, total: &mut u64, largest: &mut u64) -> Result<(), String> {
    if depth > 12 { return Err("Generated directory nested too deeply".into()); }
    let meta = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if meta.is_dir() && !linked(&meta) {
        for name in child_names(source)? {
            copy_budget(&source.join(&name), &dest.join(name), source_root, depth + 1, total, largest)?;
        }
    } else {
        let source = source_file(source, source_root)?;
        if fs::symlink_metadata(dest).is_err() {
            let size = fs::metadata(source).map_err(|e| e.to_string())?.len();
            *total = total.saturating_add(size);
            *largest = (*largest).max(size);
        }
    }
    Ok(())
}

fn check_space(root: &Path, entries: &[(PathBuf, PathBuf)], source_root: &Path) -> Result<(), String> {
    let (mut total, mut largest) = (0, 0);
    for (from, to) in entries {
        copy_budget(from, to, source_root, 0, &mut total, &mut largest)?;
    }
    // Preserve a small safety margin for saves/logs. The largest extra file
    // also covers filesystems that need an extra checked copy instead of linking.
    let needed = total.saturating_add(largest).saturating_add(64 * 1024 * 1024);
    let free = available_space(root).map_err(|_| "Cannot determine available storage; not changing layout")?;
    if free < needed {
        return Err(format!("Not enough free storage for a verified copy (need at least {} MiB)", needed.div_ceil(1024 * 1024)));
    }
    Ok(())
}

fn safe_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn engine_names(names: &mut BTreeSet<String>, name: &str) {
    if safe_name(name) {
        names.insert(name.to_string());
        names.insert(format!("{name}.exe"));
        names.insert(format!("achievements-{name}"));
    }
}

/// Read the old DS kit's own filenames without opening the SDK or changing
/// the launcher's global version table. A newer kit may use another stem.
fn kit_names(names: &mut BTreeSet<String>, kit: &Path) {
    if !directory(kit) { return; }
    let mut manifests = vec![kit.join("game.txt")];
    let games = kit.join("games");
    if directory(&games) {
        for entry in fs::read_dir(games).into_iter().flatten().flatten() {
            if directory(&entry.path()) { manifests.push(entry.path().join("game.txt")); }
        }
    }
    for path in manifests {
        if !regular(&path) || !fs::metadata(&path).is_ok_and(|m| m.len() <= 256 * 1024) { continue; }
        let Ok(text) = fs::read_to_string(path) else { continue };
        let value = |key: &str| text.lines().find_map(|line| line.split_once('=').filter(|(k, _)| k.trim() == key).map(|(_, v)| v.trim())).unwrap_or("");
        engine_names(names, value("game"));
        engine_names(names, value("stem"));
        for edition in value("versions").split(',') {
            if let Some((code, stem)) = edition.trim().split_once(':') {
                if code.len() == 4 && code.bytes().all(|b| b.is_ascii_alphanumeric()) && safe_name(stem) {
                    names.insert(format!("{stem}.pak"));
                }
            }
        }
    }
}

/// Names generated by this launcher, not arbitrary binaries at a user's root.
/// Include older version stems as well, so the existing name migration can run
/// on the copy once the organised layout becomes active.
fn runtime_names(versions: &[Version]) -> BTreeSet<String> {
    let mut names = BTreeSet::from(["clockwork".into(), "clockwork.exe".into(), "boej".into(), "boej.exe".into(),
        "SDL3.dll".into(), "libSDL3.so".into(), "libSDL3.so.0".into(), "libSDL3.dylib".into(),
        "libgcc_s_seh-1.dll".into(), "libstdc++-6.dll".into(), "libwinpthread-1.dll".into(),
        "achievements".into(), "achievements-ie3".into()]);
    for v in versions {
        engine_names(&mut names, v.game);
        engine_names(&mut names, v.config);
        for stem in [v.stem, v.old_stem] {
            if !safe_name(stem) { continue; }
            if v.is_3ds() { names.insert(format!("3ds-{stem}")); }
            else { names.insert(format!("{stem}.pak")); }
        }
    }
    names
}

/// The legacy game may still be running in another process. A non-truncating
/// open is only a sharing check; no data is written to the source file.
fn in_use(path: &Path) -> bool {
    if !regular(path) { return false; }
    OpenOptions::new().write(true).open(path).err().and_then(|e| e.raw_os_error())
        .is_some_and(|code| code == if cfg!(windows) { 32 } else { 26 })
}

fn shared_library(name: &str) -> bool {
    let s = name.to_ascii_lowercase();
    s.ends_with(".dll") || s.ends_with(".dylib") || s.ends_with(".so") || s.contains(".so.")
}

/// The 3DS runtime copies its shared libraries out of the verified local kit.
/// Match these names rather than sweeping unrelated DLLs from the player's root.
fn kit_libraries(kit: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    if !directory(kit) { return names; }
    let Ok(kit_root) = kit.canonicalize() else { return names; };
    for sub in ["", "lib", "sdl3/lib", "bin"] {
        let from = kit.join(sub);
        if !directory(&from) || (sub == "sdl3/lib" && !directory(&kit.join("sdl3"))) { continue; }
        for item in fs::read_dir(from).into_iter().flatten().flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if shared_library(&name) && source_file(&item.path(), &kit_root).is_ok() {
                names.insert(name);
            }
        }
    }
    names
}

/// Copy prepared runtime files only. A rejected/incomplete migration cannot
/// change saves, settings, mods, original cartridges or selected versions.
pub fn prepare_runtime(root: &Path, versions: &[Version], external_kit: Option<&Path>, external_3ds: Option<&Path>) -> Result<bool, String> {
    if !directory(root) {
        return Err("The selected development directory is not available".into());
    }
    let dest = root.join("game");
    if copy_ready(&dest) {
        return Ok(false);
    }
    let root_real = root.canonicalize().map_err(|e| e.to_string())?;
    let mut names = runtime_names(versions);
    kit_names(&mut names, &root.join("kit"));
    if let Some(kit) = external_kit { kit_names(&mut names, kit); }
    for kit in [Some(root.join("kit")), Some(root.join("kit-3ds")), external_kit.map(Path::to_path_buf), external_3ds.map(Path::to_path_buf)].into_iter().flatten() {
        names.extend(kit_libraries(&kit));
    }
    let known = |n: &str| names.contains(n) || (cfg!(windows) && names.iter().any(|name| name.eq_ignore_ascii_case(n)));
    let root_entries = fs::read_dir(root).map_err(|e| e.to_string())?.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let existing_runtime = root_entries.iter().any(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        !shared_library(&n) && known(&n)
    });
    let mut actual = BTreeSet::new();
    for e in root_entries {
        let n = e.file_name().to_string_lossy().into_owned();
        let lower = n.to_ascii_lowercase();
        let sdl = (lower.starts_with("libsdl3") || lower.starts_with("sdl3")) && shared_library(&n);
        if !known(&n) && !sdl {
            if existing_runtime && shared_library(&n) {
                // An unrecognised legacy dependency might belong to the older
                // runtime. Do not silently activate a potentially unusable copy.
                return Err(format!("Unrecognised legacy runtime library {n}; keeping the old layout"));
            }
            continue;
        }
        let folder = (lower == "achievements" || lower.starts_with("achievements-") || lower.starts_with("3ds-")) && !shared_library(&n);
        let source = e.path();
        let meta = fs::symlink_metadata(&source).map_err(|e| format!("Cannot inspect runtime source: {e}"))?;
        if meta.is_dir() != folder {
            return Err(format!("Unexpected source type for {n}; keeping the old layout"));
        }
        if !folder && in_use(&source) {
            return Err("A legacy game is still in use; close it before changing layout".into());
        }
        // Keep the actual filesystem spelling (including Windows case) so the
        // directory check cannot count the same file twice.
        actual.insert(e.file_name());
    }
    let entries: Vec<_> = actual.iter().map(|name| (root.join(name), dest.join(name))).collect();
    check_space(root, &entries, &root_real)?;
    if !begin(&dest)? { return Ok(false); }
    // The window only opens afterwards: the terminal says what is being waited for.
    if !actual.is_empty() {
        eprintln!("[startup] First start with the organised folder: the prepared games are copied to {} and checked. The window opens at the end; do not close.", dest.display());
    }
    for (i, name) in actual.iter().enumerate() {
        eprintln!("[startup] Copy {}/{}: {}", i + 1, actual.len(), name.to_string_lossy());
        copy_entry(&root.join(name), &dest.join(name), &root_real, 0).map_err(|e| format!("Cannot copy {}: {e}", name.to_string_lossy()))?;
    }
    if child_names(&dest)? != actual {
        return Err("The runtime destination contains additional files; no layout change made".into());
    }
    for (i, name) in actual.iter().enumerate() {
        eprintln!("[startup] Check {}/{}: {}", i + 1, actual.len(), name.to_string_lossy());
        verify_entry(&root.join(name), &dest.join(name), &root_real, 0).map_err(|e| format!("Cannot verify {}: {e}", name.to_string_lossy()))?;
    }
    finish(&dest)?;
    Ok(true)
}

/// Initialisation is called before the window or CLI chooses a version.
/// Without the opt-in flag the original IE_RECOMP_DIR behaviour is untouched.
pub fn prepare_requested() {
    if !requested() { return; }
    let Some(root) = std::env::var_os("IE_RECOMP_DIR").map(PathBuf::from) else { return };
    let legacy = Paths::single(root.clone());
    if !directory(&root) || organised(&root) { return; }
    // Read the old local kit's metadata before the development download might
    // replace it, so any custom executable names are included in the migration.
    let kit = crate::prepare::sdk_dir(&legacy);
    let kit3ds = crate::prepare_3ds::sdk_dir(&legacy);
    match prepare_runtime(&root, crate::cartridge::versions(), Some(&kit), Some(&kit3ds)) {
        Ok(true) => crate::paths::startup_log(&legacy, "Organised runtime activated (verified copies; existing files kept)."),
        Ok(false) => {},
        Err(e) => crate::paths::startup_log(&legacy, &format!("Organised runtime not activated; keeping the old layout: {e}")),
    }
}

/// The preferred art directory of a version. If a grouped copy is incomplete
/// or conflicted, continue reading its existing legacy directory.
pub fn art_path(paths: &Paths, v: &Version) -> PathBuf {
    let target = paths.grouped_art_of(v);
    let legacy = paths.legacy_art_of(v);
    let older = paths.old_art_of(v);
    let has_grouped_art = copy_ready(&target) || (directory(&target) && !copy_in_progress(&target)
        && (crate::art::ready(&target).is_some() || crate::art::icon(&target).is_some()));
    if has_grouped_art {
        return target;
    }
    if directory(&legacy) && !copy_in_progress(&legacy) {
        return legacy;
    }
    if directory(&older) && !copy_in_progress(&older) {
        return older;
    }
    // Opening the new artwork directory in Settings can create it before the
    // first extraction. An empty non-migration directory is safe to use.
    if directory(&target) && !copy_in_progress(&target) && child_names(&target).is_ok_and(|n| n.is_empty()) {
        return target;
    }
    // A conflicting pre-existing grouped directory/file is not a write target.
    if fs::symlink_metadata(&target).is_ok() { legacy } else { target }
}

/// Copy the previously generated art into its edition's card directory. No
/// cartridge contents are accessed; all original paths remain available.
pub fn copy_artwork(paths: &Paths, v: &Version) -> Result<Option<String>, String> {
    if paths.single { return Ok(None); } // legacy single-folder and Android remain as they were
    let dest = paths.grouped_art_of(v);
    if fs::symlink_metadata(&paths.local).is_err() { return Ok(None); }
    if !directory(&paths.local) { return Err("Local data directory is not a regular directory".into()); }
    if copy_ready(&dest) || (directory(&dest) && !copy_in_progress(&dest) && (crate::art::ready(&dest).is_some() || crate::art::icon(&dest).is_some())) { return Ok(None); }
    let legacy = paths.legacy_art_of(v);
    let older = paths.old_art_of(v);
    let Some(source) = [legacy, older].into_iter().find(|p| directory(p)) else {
        return Ok(None);
    };
    let source_root = source.canonicalize().map_err(|e| e.to_string())?;
    check_space(&paths.local, &[(source.clone(), dest.clone())], &source_root)?;
    if !begin(&dest)? { return Ok(None); }
    copy_entry(&source, &dest, &source_root, 0)?;
    verify_entry(&source, &dest, &source_root, 0)?;
    finish(&dest)?;
    Ok(Some(format!("{} -> {} (verified copy; original kept)", source.display(), dest.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cartridge, game, prepare};

    // Entirely synthetic fixture. No user cartridge, game file or save is read.
    fn temp() -> PathBuf {
        let mut bytes = [0u8; 16];
        rand_core06::OsRng.try_fill_bytes(&mut bytes).unwrap();
        let p = std::env::temp_dir().join(format!("ie-layout-test-{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()));
        fs::create_dir(&p).unwrap();
        p
    }

    fn file(root: &Path, name: &str, data: &[u8]) {
        let p = root.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, data).unwrap();
    }

    #[test]
    fn old_runtime_is_copied_and_real_read_paths_use_the_new_runtime() {
        let root = temp();
        let v = cartridge::version_of("BEEF").unwrap();
        let legacy = Paths::single(root.clone());
        let exe = game::exe_of(&legacy.game(), v);
        fs::write(&exe, b"synthetic executable").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
        }
        file(&root, "ie2firestorm.pak", b"synthetic pack");
        file(&root, "SDL3.dll", b"synthetic runtime");
        file(&root, "libcustom.so.1", b"synthetic dependency");
        file(&root, "kit-3ds/lib/libcustom.so.1", b"expected kit dependency");
        file(&root, "achievements/achievements.json", b"synthetic achievement catalog");
        file(&root, "3ds-ie3ogre/ie3_eur.so", b"synthetic module");
        file(&root, "saves/mark-1.sav", b"test save, keep");
        file(&root, "mods/mine/mod.ini", b"test mod, keep");
        file(&root, "backups/mark-1/one.sav", b"test backup, keep");
        file(&root, "launcher.json", b"test settings, keep");
        file(&root, "cartridge/ie2firestorm.nds", b"not a real cartridge");
        file(&root, "unrelated.exe", b"not generated by launcher");
        file(&root, "game.version", b"existing stamp");
        file(&root, "kit/game.txt", b"game=custom-variant\nstem=custom-runner\nversions=ABCD:custom-edition\n");
        file(&root, "custom-runner.exe", b"synthetic custom runtime");
        file(&root, "custom-edition.pak", b"synthetic custom pack");
        file(&root, "art-ie2firestorm/a00.png", b"synthetic picture");

        assert_eq!(select_paths(root.clone(), true), legacy);
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).unwrap());
        let structured = select_paths(root.clone(), true);
        assert!(!structured.single);
        assert_eq!(structured.data, legacy.data);
        assert_eq!(structured.saves(), legacy.saves());
        assert_eq!(structured.mods(), legacy.mods());
        assert_eq!(structured.backups(), legacy.backups());
        assert_eq!(structured.cartridge(), legacy.cartridge());
        assert_eq!(structured.shots, legacy.shots);
        let prepared = prepare::exe_of(&structured, None, v);
        assert_eq!(fs::read(&prepared).unwrap(), b"synthetic executable");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&prepared).unwrap().permissions().mode() & 0o777, 0o755);
        }
        assert_eq!(fs::read(prepare::pak(&structured, v)).unwrap(), b"synthetic pack");
        assert!(prepare::has_cartridge(&structured, v));
        assert_eq!(fs::read(root.join("game/SDL3.dll")).unwrap(), b"synthetic runtime");
        assert_eq!(fs::read(root.join("game/libcustom.so.1")).unwrap(), b"synthetic dependency");
        assert_eq!(fs::read(root.join("game/achievements/achievements.json")).unwrap(), b"synthetic achievement catalog");
        assert_eq!(fs::read(root.join("game/3ds-ie3ogre/ie3_eur.so")).unwrap(), b"synthetic module");
        assert_eq!(fs::read(root.join("game/custom-runner.exe")).unwrap(), b"synthetic custom runtime");
        assert_eq!(fs::read(root.join("game/custom-edition.pak")).unwrap(), b"synthetic custom pack");
        assert!(!root.join("game/unrelated.exe").exists());
        assert!(!root.join("game/saves").exists());
        assert_eq!(fs::read(root.join("saves/mark-1.sav")).unwrap(), b"test save, keep");
        assert_eq!(fs::read(&exe).unwrap(), b"synthetic executable");
        assert_eq!(fs::read(root.join("ie2firestorm.pak")).unwrap(), b"synthetic pack");
        assert!(!prepare_runtime(&root, cartridge::versions(), None, None).unwrap(), "idempotent");

        assert!(copy_artwork(&structured, v).unwrap().is_some());
        assert_eq!(structured.art_of(v), root.join("artwork/ie2firestorm"));
        assert_eq!(fs::read(structured.art_of(v).join("a00.png")).unwrap(), b"synthetic picture");
        assert_eq!(fs::read(root.join("art-ie2firestorm/a00.png")).unwrap(), b"synthetic picture");
        assert!(copy_artwork(&structured, v).unwrap().is_none());

        // Rollback selects the original runtime without affecting either copy.
        let rollback = select_paths(root.clone(), false);
        assert_eq!(rollback.game(), root);
        assert_eq!(fs::read(game::exe_of(&rollback.game(), v)).unwrap(), b"synthetic executable");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fresh_directory_uses_the_grouped_layout() {
        let root = temp();
        file(&root, "saves/player.sav", b"synthetic data");
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).unwrap());
        let p = select_paths(root.clone(), true);
        assert_eq!(p.game(), root.join("game"));
        assert_eq!(p.art_of(cartridge::version_of("BEEF").unwrap()), root.join("artwork/ie2firestorm"));
        assert_eq!(fs::read(p.saves().join("player.sav")).unwrap(), b"synthetic data");
        let v = cartridge::version_of("BEEF").unwrap();
        let exe = prepare::exe_of(&p, None, v);
        let pack = prepare::pak(&p, v);
        fs::write(&exe, b"first prepared executable").unwrap();
        fs::write(&pack, b"first prepared pack").unwrap();
        assert_eq!(fs::read(prepare::exe_of(&p, None, v)).unwrap(), b"first prepared executable");
        assert_eq!(fs::read(prepare::pak(&p, v)).unwrap(), b"first prepared pack");
        assert!(!root.join(exe.file_name().unwrap()).exists() && !root.join(pack.file_name().unwrap()).exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn external_3ds_library_is_recognised_but_an_unknown_dependency_is_not() {
        let root = temp();
        let kit = temp();
        file(&root, "clockwork.exe", b"synthetic executable");
        file(&root, "external.dll", b"synthetic dependency");
        file(&kit, "lib/external.dll", b"kit dependency");
        assert!(prepare_runtime(&root, cartridge::versions(), None, Some(&kit)).unwrap());
        assert_eq!(fs::read(root.join("game/external.dll")).unwrap(), b"synthetic dependency");
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&kit).unwrap();

        let root = temp();
        file(&root, "clockwork.exe", b"synthetic executable");
        file(&root, "unknown.dll", b"preserve unknown");
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
        assert!(!organised(&root));
        assert_eq!(fs::read(root.join("unknown.dll")).unwrap(), b"preserve unknown");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn destination_conflict_does_not_activate_or_overwrite() {
        let root = temp();
        file(&root, "ie2firestorm.pak", b"source");
        file(&root, "game/ie2firestorm.pak", b"existing");
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
        assert!(!organised(&root));
        assert!(select_paths(root.clone(), true).single);
        assert_eq!(fs::read(root.join("ie2firestorm.pak")).unwrap(), b"source");
        assert_eq!(fs::read(root.join("game/ie2firestorm.pak")).unwrap(), b"existing");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn resumes_verified_files_but_never_overwrites_a_different_copy() {
        let root = temp();
        file(&root, "ie2firestorm.pak", b"one");
        file(&root, "ie2blizzard.pak", b"two");
        let dest = root.join("game");
        assert!(begin(&dest).unwrap());
        file(&root, "game/ie2firestorm.pak", b"one");
        assert!(copy_in_progress(&dest));
        assert!(select_paths(root.clone(), true).single);
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).unwrap());
        assert_eq!(fs::read(dest.join("ie2blizzard.pak")).unwrap(), b"two");
        fs::remove_dir_all(&root).unwrap();

        let root = temp();
        file(&root, "ie2firestorm.pak", b"one");
        let dest = root.join("game");
        assert!(begin(&dest).unwrap());
        file(&root, "game/ie2firestorm.pak", b"different");
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
        assert!(copy_in_progress(&dest));
        assert_eq!(fs::read(dest.join("ie2firestorm.pak")).unwrap(), b"different");
        assert_eq!(fs::read(root.join("ie2firestorm.pak")).unwrap(), b"one");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_source_changed_during_copy_is_detected_before_activation() {
        let root = temp();
        file(&root, "ie2firestorm.pak", b"before");
        let target = root.join("game");
        assert!(begin(&target).unwrap());
        let source_root = root.canonicalize().unwrap();
        copy_entry(&root.join("ie2firestorm.pak"), &target.join("ie2firestorm.pak"), &source_root, 0).unwrap();
        file(&root, "ie2firestorm.pak", b"after");
        assert!(verify_entry(&root.join("ie2firestorm.pak"), &target.join("ie2firestorm.pak"), &source_root, 0).is_err());
        assert!(!organised(&root));
        assert_eq!(fs::read(root.join("ie2firestorm.pak")).unwrap(), b"after");
        assert_eq!(fs::read(target.join("ie2firestorm.pak")).unwrap(), b"before");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn unexpected_files_in_an_interrupted_destination_never_activate_it() {
        let root = temp();
        file(&root, "ie2firestorm.pak", b"source");
        let target = root.join("game");
        assert!(begin(&target).unwrap());
        file(&root, "game/notes.txt", b"added by the player");
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
        assert!(copy_in_progress(&target));
        assert_eq!(fs::read(target.join("notes.txt")).unwrap(), b"added by the player");
        assert_eq!(fs::read(root.join("ie2firestorm.pak")).unwrap(), b"source");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn incomplete_art_and_conflicts_keep_the_existing_artwork() {
        let root = temp();
        let p = Paths::catalog(root.clone());
        let v = cartridge::version_of("BEEF").unwrap();
        file(&root, "art-ie2firestorm/a00.png", b"original");
        let target = p.grouped_art_of(v);
        assert!(begin(&target).unwrap());
        file(&root, "artwork/ie2firestorm/a00.png", b"conflict");
        assert!(copy_artwork(&p, v).is_err());
        assert_eq!(p.art_of(v), p.legacy_art_of(v));
        assert_eq!(fs::read(p.art_of(v).join("a00.png")).unwrap(), b"original");
        assert_eq!(fs::read(target.join("a00.png")).unwrap(), b"conflict");
        fs::remove_dir_all(&root).unwrap();

        let root = temp();
        let p = Paths::catalog(root.clone());
        file(&root, "artwork/ie2firestorm/notes.txt", b"unrelated folder");
        file(&root, "art-ie2firestorm/a00.png", b"existing art");
        assert!(copy_artwork(&p, v).is_err());
        assert_eq!(p.art_of(v), p.legacy_art_of(v));
        assert_eq!(fs::read(p.grouped_art_of(v).join("notes.txt")).unwrap(), b"unrelated folder");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn unmarked_directory_or_invalid_marker_keeps_the_old_paths() {
        for marker in ["", "partial"] {
            let root = temp();
            let dest = root.join("game");
            fs::create_dir(&dest).unwrap();
            if !marker.is_empty() { file(&dest, START, marker.as_bytes()); }
            assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
            assert!(select_paths(root.clone(), true).single);
            fs::remove_dir_all(&root).unwrap();
        }
        let root = temp();
        let dest = root.join("game");
        assert!(begin(&dest).unwrap());
        file(&dest, READY, b"not a valid ready marker");
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
        assert!(!organised(&root));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn override_status_reports_the_same_layout_as_readers() {
        let root = temp();
        assert_eq!(override_layout_status(&root, false), OverrideLayoutStatus::Legacy);
        // Requested but not activated (e.g. unavailable source or free space).
        assert_eq!(override_layout_status(&root, true), OverrideLayoutStatus::Refused);
        assert!(select_paths(root.clone(), true).single);
        let target = root.join("game");
        fs::create_dir(&target).unwrap();
        // An arbitrary unmarked folder is not a successful migration.
        assert_eq!(override_layout_status(&root, true), OverrideLayoutStatus::Refused);
        assert!(select_paths(root.clone(), true).single);
        fs::remove_dir(&target).unwrap(); // synthetic empty test directory only
        assert!(begin(&target).unwrap());
        assert_eq!(override_layout_status(&root, true), OverrideLayoutStatus::Incomplete);
        assert!(select_paths(root.clone(), true).single);
        finish(&target).unwrap();
        assert_eq!(override_layout_status(&root, true), OverrideLayoutStatus::Organised);
        assert!(!select_paths(root.clone(), true).single);
        // Explicit legacy selection still reads the root even when a verified
        // alternative exists. The status must describe the active selection.
        assert_eq!(override_layout_status(&root, false), OverrideLayoutStatus::Legacy);
        assert!(select_paths(root.clone(), false).single);
        fs::remove_dir_all(&root).unwrap();

        let root = temp();
        file(&root, "game/.ie-recomp-copy-v1", b"partial marker");
        assert_eq!(override_layout_status(&root, true), OverrideLayoutStatus::Incomplete);
        assert!(select_paths(root.clone(), true).single);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn corrupted_art_marker_never_selects_the_partly_copied_icon() {
        let root = temp();
        let p = Paths::catalog(root.clone());
        let v = cartridge::version_of("BEEF").unwrap();
        let target = p.grouped_art_of(v);
        file(&root, "art-ie2firestorm/a00.png", b"legacy original");
        fs::create_dir_all(&target).unwrap();
        file(&target, START, b"partial marker");
        file(&target, "icon.png", b"partial icon");
        assert!(copy_in_progress(&target));
        assert_eq!(p.art_of(v), p.legacy_art_of(v));
        assert!(copy_artwork(&p, v).is_err());
        assert_eq!(fs::read(target.join("icon.png")).unwrap(), b"partial icon");
        assert_eq!(fs::read(p.legacy_art_of(v).join("a00.png")).unwrap(), b"legacy original");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn ignores_root_checkout_but_refuses_nested_metadata_without_copying() {
        let root = temp();
        file(&root, ".git/config", b"synthetic configuration");
        file(&root, "ie2firestorm.pak", b"synthetic pack");
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).unwrap());
        assert!(!root.join("game/.git").exists());
        fs::remove_dir_all(&root).unwrap();

        let root = temp();
        file(&root, "3ds-ie3ogre/.git/config", b"synthetic configuration");
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
        assert!(!organised(&root));
        assert!(!root.join("game/3ds-ie3ogre/.git").exists());
        assert_eq!(fs::read(root.join("3ds-ie3ogre/.git/config")).unwrap(), b"synthetic configuration");
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn identical_resumed_binary_with_wrong_permissions_does_not_activate() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp();
        file(&root, "ie2", b"synthetic runtime");
        fs::set_permissions(root.join("ie2"), fs::Permissions::from_mode(0o755)).unwrap();
        let dest = root.join("game");
        assert!(begin(&dest).unwrap());
        file(&dest, "ie2", b"synthetic runtime");
        fs::set_permissions(dest.join("ie2"), fs::Permissions::from_mode(0o644)).unwrap();
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
        assert!(select_paths(root.clone(), true).single);
        assert_eq!(fs::metadata(dest.join("ie2")).unwrap().permissions().mode() & 0o777, 0o644);
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn only_a_local_runtime_library_alias_is_dereferenced() {
        use std::os::unix::fs::symlink;
        let root = temp();
        let outside = temp();
        file(&outside, "private.txt", b"synthetic private file");
        symlink(outside.join("private.txt"), root.join("SDL3.dll")).unwrap();
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).is_err());
        assert!(!organised(&root));
        assert_eq!(fs::read(outside.join("private.txt")).unwrap(), b"synthetic private file");
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();

        let root = temp();
        file(&root, "libSDL3.so.0.1", b"synthetic library");
        symlink("libSDL3.so.0.1", root.join("libSDL3.so.0")).unwrap();
        assert!(prepare_runtime(&root, cartridge::versions(), None, None).unwrap());
        assert_eq!(fs::read(root.join("game/libSDL3.so.0")).unwrap(), b"synthetic library");
        assert!(regular(&root.join("game/libSDL3.so.0")));
        assert!(fs::symlink_metadata(root.join("libSDL3.so.0")).unwrap().file_type().is_symlink());
        fs::remove_dir_all(&root).unwrap();
    }
}
