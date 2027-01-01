//! Preparing the game on the player's machine (roadmap 2.3.e-6, decision record 0005), without
//! the C++ launcher: cartridge → data pack and code modules (once), then modules → `ntr-recomp`
//! → C++ → executable (again after each kit update).
//!
//! The kit (`sdk/`, next to the launcher) brings `ntr-recomp` (and `dsd` for older launchers), the C++ runtime, and on
//! Windows the compiler to download (`toolchain.txt`, checked by SHA-256). Everything built goes
//! into the player's local folder (`%LOCALAPPDATA%\IE Recomp`):
//!
//! ```text
//! cartridge/ie2firestorm.nds  the cartridge copy (ie2blizzard.nds for Tempête de Glace)
//! modules/                    the code extracted by `ntr-recomp extract` (arm9, arm9_overlays) and "ok"
//!                             (modules-ie1/ for IE1: each game has its own)
//! game/                       ie2(.exe), ie2firestorm.pak (and ie2blizzard.pak), SDL3, achievements/: the ready game
//!                             (ie1(.exe), ie1.pak and achievements-ie1/ next to them for IE1)
//! artwork/ie2firestorm/       pictures read from the cartridge (legacy single-folder: art-ie2firestorm/)
//! tools/                      the compiler (Windows)
//! build/                      the work in progress (erased at the end)
//! game.version                the kit and compiler that built game/ (game-ie1.version for IE1)
//! ```
//!
//! A kit may hold several games (`games=ie2fr,ie1` in its `game.txt`, `versions=` listing the
//! versions of all of them): each game's own files (`game.txt`, `manifest.tsv`, `dsprot.tsv`,
//! `code_variants.tsv`, `icon.ico`, `achievements/`) are in `games/<game>/`, and the version
//! played picks the game that is built (`Sdk::for_version`). The first game's files are also at
//! the top of the kit, where a kit of one game has them.

use crate::cartridge::{versions, Version};
use crate::error::{fail, write_failed};
use crate::patience;
use crate::object_cache::ObjectCache;
use crate::ready_engine::ReadyEngine;
use crate::{cartridge, game, paths::Paths, settings};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };
/// The kit and compiler that built the game (in the local folder).
const STAMP: &str = "game.version";

/// The kit: `IE_SDK_DIR` (development: a kit folder read in place, nothing else changes),
/// otherwise `kit/` in the local folder when `IE_RECOMP_DEV_KIT` gives a development kit
/// (installed there, updates.rs), otherwise `sdk/` next to the launcher if there is one,
/// otherwise the one the launcher downloaded (`kit/` in the local folder, updates.rs).
pub fn sdk_dir(paths: &Paths) -> PathBuf {
    if let Some(d) = std::env::var_os("IE_SDK_DIR") {
        return PathBuf::from(d);
    }
    if crate::updates::dev_kit_source().is_some() {
        return crate::updates::kit_dir(paths);
    }
    // The kit in the archive (catalog.rs): beside the launcher, or at the AppImage's root.
    crate::catalog::bundled_kit().unwrap_or_else(|| crate::updates::kit_dir(paths))
}

pub(crate) fn read(path: &Path) -> String {
    std::fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// "key=value" from a kit file (`toolchain.txt`, `game.txt`).
pub(crate) fn value(text: &str, key: &str) -> String {
    text.lines().find_map(|l| l.strip_prefix(&format!("{key}="))).map(|v| v.trim().to_string()).unwrap_or_default()
}

#[derive(Clone)]
pub struct Sdk {
    pub dir: PathBuf,
    /// The game's own files (manifest, DS Protect list, icon, achievements): `dir`, or
    /// `games/<game>/` in a kit of several games.
    pub files: PathBuf,
    /// The games of a kit of several games (`games=` in `game.txt`), the main one first.
    pub games: Vec<String>,
    pub version: String,
    /// The kit's game (`ie2fr`) and the name of its executable (`ie2`).
    pub game: String,
    pub stem: String,
    /// The executable's file name (without `.exe`): `stem`, or the game's own name when another
    /// game of the kit has the same stem (a region's game: `ie2en` beside `ie2fr`'s `ie2`).
    pub exe: String,
    /// The kit's game names the player's files after the version (`ie2firestorm.ini`,
    /// `versions=` in `game.txt`); older kits' read `ie2.ini` (rename.rs, `play`).
    pub version_files: bool,
    /// The game codes of the versions it plays (`versions=` in `game.txt`: `BEEF:ie2firestorm,...`);
    /// empty for older kits, which play IE2's two.
    pub codes: Vec<String>,
}

impl Sdk {
    /// The kit builds the game of this version: IE2's kit plays Tempête de Feu and de Glace, IE1's
    /// (`game=ie1`, `versions=YEEF:ie1`) plays IE1. A version of another game keeps its cartridge
    /// copy (the editor reads it) but waits for its own kit (`Readiness::NoGameKit`).
    pub fn supports(&self, v: &Version) -> bool {
        if self.codes.is_empty() {
            // Older kits play the French IE2 only.
            return v.config == versions()[0].config;
        }
        self.codes.iter().any(|c| c == v.code)
    }

    /// The kit as seen by the game of this version: in a kit of several games, that game's
    /// name, executable and files (`games/<game>/`); otherwise the kit itself.
    pub fn for_version(&self, v: &Version) -> Sdk {
        for g in &self.games {
            let files = self.dir.join("games").join(g);
            let Some(mut sub) = Sdk::read_game(self.dir.clone(), files, self.version.clone()) else { continue };
            if sub.codes.iter().any(|c| c == v.code) {
                sub.games = self.games.clone();
                // Two games of the kit named alike would build the same executable: the one that
                // is not the main game takes its own name.
                let clash = self.games.iter().filter(|o| *o != g).any(|o| value(&read(&self.dir.join("games").join(o).join("game.txt")), "stem") == sub.stem);
                if clash && !sub.is_main() {
                    sub.exe = sub.game.clone();
                }
                return sub;
            }
        }
        self.clone()
    }

    /// The kit's main game (the first one): it keeps the local folder's first names
    /// (`modules/`, `game.version`, `achievements/`).
    fn is_main(&self) -> bool {
        self.games.first().is_none_or(|g| *g == self.game)
    }

    /// `modules`, `game.version`: IE2's names; another game adds its own (`modules-ie1`).
    fn local_name(&self, base: &str) -> String {
        if self.game == "ie2fr" || self.game == "boej" { base.to_string() } else { format!("{base}-{}", self.game) }
    }

    /// The game's code modules, extracted from its cartridge.
    pub fn modules(&self, paths: &Paths) -> PathBuf {
        paths.local.join(self.local_name("modules"))
    }

    fn stamp_file(&self, paths: &Paths) -> PathBuf {
        let name = self.local_name("game");
        paths.local.join(if name == "game" { STAMP.to_string() } else { format!("{name}.version") })
    }

    /// The modules are there, and they are this game's ("ok" holds the kit version, then the
    /// game since kits of several games; older ones only the version).
    pub(crate) fn has_modules(&self, paths: &Paths) -> bool {
        let ok = read(&self.modules(paths).join("ok"));
        self.modules(paths).join("ok").is_file() && ok.split_whitespace().nth(1).is_none_or(|g| g == self.game)
    }

    /// The achievements' folder next to the executable: `achievements`, `achievements-ie1` for
    /// a game that is not the kit's main one (the game reads its own first).
    pub(crate) fn achievements_name(&self) -> String {
        if self.is_main() { "achievements".into() } else { format!("achievements-{}", self.exe) }
    }

    /// game.txt of a kit (or of one of its games, `games/<game>/game.txt`).
    fn read_game(dir: PathBuf, files: PathBuf, version: String) -> Option<Sdk> {
        let g = read(&files.join("game.txt"));
        if g.is_empty() && files != dir {
            return None;
        }
        let game = Some(value(&g, "game")).filter(|s| !s.is_empty()).unwrap_or_else(|| "ie2fr".into());
        let stem = Some(value(&g, "stem")).filter(|s| !s.is_empty()).unwrap_or_else(|| "ie2".into());
        let versions = value(&g, "versions");
        let version_files = !versions.is_empty();
        let codes = versions.split(',').filter_map(|e| e.split(':').next()).map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
        let games = value(&g, "games").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        let exe = stem.clone();
        Some(Sdk { dir, files, games, version, game, stem, exe, version_files, codes })
    }
}

impl Sdk {
    pub fn open(dir: PathBuf) -> Option<Sdk> {
        let version = read(&dir.join("version.txt"));
        if version.is_empty() {
            return None;
        }
        // The versions and dumps the kit knows (a region added by the engine, renamed files).
        cartridge::load_kit(&dir);
        Sdk::read_game(dir.clone(), dir, version)
    }
}

/// The compiler: llvm-mingw in `tools/` on Windows, the system's elsewhere.
struct Toolchain {
    dir: String,
    cxx: PathBuf,
}

fn toolchain(paths: &Paths, sdk: &Sdk) -> Toolchain {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    if let Some(cxx) = crate::linux_compiler::cxx(paths) {
        return Toolchain { dir: crate::linux_compiler::NAME.into(), cxx };
    }
    if cfg!(windows) {
        let dir = value(&read(&sdk.dir.join("toolchain.txt")), "dir");
        let cxx = paths.local.join("tools").join(&dir).join("bin").join("x86_64-w64-mingw32-clang++.exe");
        Toolchain { dir, cxx }
    } else {
        Toolchain { dir: String::new(), cxx: PathBuf::from(std::env::var("CXX").unwrap_or_else(|_| "c++".into())) }
    }
}

fn stamp(paths: &Paths, sdk: &Sdk) -> String {
    let tc = toolchain(paths, sdk);
    format!("{} {}", sdk.version, if tc.dir.is_empty() { tc.cxx.display().to_string() } else { tc.dir })
}

/// The game must be rebuilt (a new development kit, even with the same version number): the
/// stamp of the prepared game is removed, `readiness` then answers `NeedsBuild`.
pub fn forget_build(paths: &Paths) {
    let _ = std::fs::remove_file(paths.local.join(STAMP));
    // Every game's (game-ie1.version...).
    for e in std::fs::read_dir(&paths.local).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("game-") && name.ends_with(".version") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

pub fn game_exe(paths: &Paths, sdk: &Sdk) -> PathBuf {
    paths.game().join(format!("{}{EXE}", sdk.exe))
}

/// Whether the program `exe` runs, whoever started it: the system refuses to open a running program for writing. Asked again
/// for a second, as an antivirus may hold the file for a moment.
pub(crate) fn program_open(exe: &Path) -> bool {
    let busy = || {
        let e = std::fs::OpenOptions::new().write(true).open(exe).err()?.raw_os_error()?;
        Some(e == if cfg!(windows) { 32 } else { 26 }) // ERROR_SHARING_VIOLATION, ETXTBSY
    };
    (0..5).all(|n| {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        busy().unwrap_or(false)
    })
}

/// The executable that plays version `v`: its game's in the kit, `clockwork` for 3DS, else the series' name (`ie2`).
pub fn exe_of(paths: &Paths, sdk: Option<&Sdk>, v: &Version) -> PathBuf {
    if v.is_3ds() {
        return crate::prepare_3ds::clockwork_exe(paths);
    }
    match sdk.filter(|s| s.supports(v)) {
        Some(s) => game_exe(paths, &s.for_version(v)),
        None => game::exe_of(&paths.game(), v),
    }
}

#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Readiness {
    /// No kit next to the launcher (incomplete package).
    NoSdk,
    /// The cartridge is needed (first launch, or copy gone).
    NeedsCartridge,
    /// The cartridge is there; the game must be (re)built (first launch, kit update).
    NeedsBuild,
    Ready,
    /// The cartridge of another game than the kit's is there (IE1 with IE2's kit): it waits for
    /// that game's kit. The editor already reads it.
    NoGameKit,
}

/// A version's data pack: `game/ie2firestorm.pak`, `game/ie2blizzard.pak`.
pub fn pak(paths: &Paths, v: &Version) -> PathBuf {
    paths.game().join(format!("{}.pak", v.stem))
}

/// A version's copy of the cartridge: `cartridge/ie2firestorm.nds`, `cartridge/ie2blizzard.nds`.
pub fn cartridge_copy(paths: &Paths, v: &Version) -> PathBuf {
    paths.cartridge().join(cartridge::file(v))
}

/// Read-only source used by tables, artwork and editors. Mobile sources are
/// verified native private copies, never the desktop preparation destination.
pub fn cartridge_source(paths: &Paths, v: &Version) -> PathBuf {
    #[cfg(target_os = "android")]
    if let Some(path) = crate::mobile::cartridge_source(v) { return path; }
    cartridge_copy(paths, v)
}

/// Whether the player already gave this version's cartridge (or 3DS dump path).
pub fn has_cartridge(paths: &Paths, v: &Version) -> bool {
    if v.is_3ds() {
        crate::cartridge_3ds::has_dump(paths, v)
    } else {
        pak(paths, v).is_file() || cartridge_copy(paths, v).is_file()
    }
}

/// The version the launcher shows when it starts: the one chosen last (`saved_version`), else
/// the first one prepared or with a cartridge (Tempête de Feu for an older installation).
pub fn pick_version_with(paths: &Paths, saved_version: Option<&str>) -> &'static Version {
    let chosen = saved_version.and_then(cartridge::version_of);
    let has = |v: &&Version| has_cartridge(paths, v);
    chosen.filter(has).or_else(|| versions().iter().find(has)).unwrap_or(&versions()[0])
}

/// The version the launcher shows when it starts: the one chosen last (`launcher.json`), else
/// the first one prepared or with a cartridge (Tempête de Feu for an older installation).
pub fn pick_version(paths: &Paths) -> &'static Version {
    let conf = settings::load(&paths.data);
    pick_version_with(paths, conf.version.as_deref())
}

/// The version a cartridge given on the home page must be: the one shown, once another version
/// is installed. On a first installation, any version is welcome.
pub fn expected_version(paths: &Paths) -> Option<&'static Version> {
    expected_for(paths, game::version())
}

fn expected_for(paths: &Paths, current: &'static Version) -> Option<&'static Version> {
    let other = versions().iter().any(|v| v.code != current.code && has_cartridge(paths, v));
    other.then_some(current)
}

/// Plays this version from now on, updating an already-loaded settings struct and saving only when
/// the active version actually changes.
pub fn choose_version_with(paths: &Paths, v: &'static Version, conf: &mut settings::Settings) -> Result<(), String> {
    game::set_version(v);
    // A version chosen for the first time takes the controls already set for its game.
    if let Err(e) = crate::game_settings::seed_shared(&paths.data, v) {
        eprintln!("[settings] {e}");
    }
    if conf.version.as_deref() == Some(v.code) {
        return Ok(());
    }
    conf.version = Some(v.code.to_string());
    settings::save(&paths.data, conf)
}

/// Plays this version from now on, and remembers it for the next start.
pub fn choose_version(paths: &Paths, v: &'static Version) -> Result<(), String> {
    let mut conf = settings::load(&paths.data);
    choose_version_with(paths, v, &mut conf)
}

pub fn readiness(paths: &Paths, sdk: Option<&Sdk>) -> Readiness {
    readiness_of(paths, sdk, game::version())
}

/// Where a version stands. The executable is the same for every version: only the data pack
/// (and, to make it, the cartridge) is the version's own. 3DS versions delegate to `prepare_3ds`.
pub fn readiness_of(paths: &Paths, sdk: Option<&Sdk>, v: &Version) -> Readiness {
    if v.is_3ds() {
        let sdk3 = crate::prepare_3ds::Sdk3ds::open(crate::prepare_3ds::sdk_dir(paths));
        return crate::prepare_3ds::readiness_of(paths, sdk3.as_ref(), v);
    }
    let Some(sdk) = sdk else { return Readiness::NoSdk };
    if !sdk.supports(v) {
        return if cartridge_copy(paths, v).is_file() { Readiness::NoGameKit } else { Readiness::NeedsCartridge };
    }
    let sdk = &sdk.for_version(v);
    let has_data = pak(paths, v).is_file() && sdk.has_modules(paths);
    if !has_data && !cartridge_copy(paths, v).is_file() {
        return Readiness::NeedsCartridge;
    }
    if !has_data || !game_exe(paths, sdk).is_file() || read(&sdk.stamp_file(paths)) != stamp(paths, sdk) {
        return Readiness::NeedsBuild;
    }
    Readiness::Ready
}

/// Where the preparation stands, for the screen: a step (translated by the interface) and its
/// progress from 0 to 1 (negative: unknown).
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub step: &'static str,
    pub progress: f64,
    /// A detail: the number of files and cores during the compilation.
    pub detail: String,
}

pub type Report<'a> = &'a (dyn Fn(Step) + Sync);

pub(crate) fn step(report: Report, step: &'static str, progress: f64) {
    report(Step { step, progress, detail: String::new() });
}

/// Why a program did not finish well: it failed (its output), or the player cancelled.
pub(crate) enum Stop {
    Failed(String),
    Cancelled,
}

/// Never set: for the programs that cannot be cancelled.
static NEVER: AtomicBool = AtomicBool::new(false);

/// Runs a program; its output (stdout and stderr) on failure.
pub(crate) fn run(args: &[String]) -> Result<(), String> {
    run_or_cancel(args, &NEVER).map_err(|e| match e {
        Stop::Failed(out) => out,
        Stop::Cancelled => String::new(),
    })
}

const NOT_STARTED: &str = "could not start";

/// Runs a program, and stops it as soon as `cancel` is set (checked every 100 ms or sooner): a long step
/// (the code extraction, the translation, the compiler download) is not waited for.
pub(crate) fn run_or_cancel(args: &[String], cancel: &AtomicBool) -> Result<(), Stop> {
    use std::io::Read;
    if cancel.load(Ordering::SeqCst) {
        return Err(Stop::Cancelled);
    }
    let mut cmd = std::process::Command::new(&args[0]);
    crate::host_env::apply(&mut cmd);
    cmd.args(&args[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no flashing console. BELOW_NORMAL_PRIORITY_CLASS: all the cores work, and whatever else
        // the player does goes first.
        cmd.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    #[cfg(unix)]
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 10);
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|e| Stop::Failed(format!("{NOT_STARTED} {}: {e}", args[0])))?;
    // The output is read while the program runs (a full pipe would block it). Its end is the program's: seen at once,
    // where a clock asked every 100 ms lost seconds over the hundreds of files of a game.
    let (told, over) = std::sync::mpsc::channel::<()>();
    fn drain<R: Read + Send + 'static>(pipe: Option<R>, told: std::sync::mpsc::Sender<()>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut v);
            }
            drop(told);
            v
        })
    }
    let (out, err) = (drain(child.stdout.take(), told.clone()), drain(child.stderr.take(), told));
    let mut pause = 1; // ms, once its output is closed
    let status = loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Stop::Cancelled);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                // Disconnected: both pipes are closed, the program is ending (or works on without them).
                if over.recv_timeout(std::time::Duration::from_millis(100)) == Err(std::sync::mpsc::RecvTimeoutError::Disconnected) {
                    std::thread::sleep(std::time::Duration::from_millis(pause));
                    pause = (pause * 2).min(100);
                }
            }
            Err(e) => return Err(Stop::Failed(e.to_string())),
        }
    };
    if status.success() {
        return Ok(());
    }
    let (out, err) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    Err(Stop::Failed(format!("{}{}", String::from_utf8_lossy(&out), String::from_utf8_lossy(&err))))
}

/// The same, twice more when it fails: another program (an antivirus) may hold one of its files, or the memory be short,
/// for a moment. What fails for good only fails six seconds later.
pub(crate) fn run_again(args: &[String], cancel: &AtomicBool) -> Result<(), Stop> {
    again(cancel, || run_or_cancel(args, cancel))
}

fn again(cancel: &AtomicBool, mut it: impl FnMut() -> Result<(), Stop>) -> Result<(), Stop> {
    for wait in if cfg!(test) { [10, 10] } else { [1500, 4500] } {
        match it() {
            Err(Stop::Failed(_)) => {}
            done => return done,
        }
        if !patience::wait(std::time::Duration::from_millis(wait), cancel) {
            return Err(Stop::Cancelled);
        }
    }
    it()
}

/// Every file of a folder is on the disk for good.
fn settle_all(dir: &Path) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            settle_all(&e.path())?;
        } else {
            patience::settle(&e.path())?;
        }
    }
    Ok(())
}

/// The error of a cancelled preparation.
pub(crate) fn cancelled() -> String {
    fail("prepare.cancelled").into()
}

/// The preparation stopped because the player cancelled it (not because of a failure).
pub fn is_cancelled(error: &str) -> bool {
    error.contains("\"prepare.cancelled\"")
}

/// Room still free under which a failed preparation is put down to the disk.
const ROOM: usize = 64 << 20;

/// Whether the disk of `dir` is too full for `size` more bytes, tried for real: neither the system's messages (translated, on Windows) nor
/// the compiler's say it the same way everywhere.
fn disk_full(dir: &Path, size: usize) -> bool {
    let probe = dir.join("room.tmp");
    let block = vec![0x5Au8; 1 << 20];
    let tried = std::fs::File::create(&probe).and_then(|mut f| {
        (0..size.div_ceil(block.len())).try_for_each(|_| std::io::Write::write_all(&mut f, &block))?;
        f.sync_all()
    });
    let _ = std::fs::remove_file(&probe);
    tried.is_err_and(|e| matches!(e.kind(), std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded))
}

/// The end of a preparation that failed, whatever its step: when the disk is full it says so, instead of a compiler's
/// failure. The work folders and the files half written go: they would keep the disk full.
pub fn failed(paths: &Paths, error: String) -> String {
    failed_with(paths, error, disk_full(&paths.local, ROOM))
}

fn failed_with(paths: &Paths, error: String, full: bool) -> String {
    if is_cancelled(&error) {
        return error;
    }
    for work in ["build", "build-3ds"] {
        let _ = std::fs::remove_dir_all(paths.local.join(work));
    }
    if full {
        crate::object_cache::forget(&paths.local);
    }
    for dir in [paths.cartridge(), paths.game()] {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().extension().is_some_and(|x| x == "tmp") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    or_disk_full(paths, error, full)
}

/// The same for the Android module, whose work has its own folder.
pub(crate) fn module_failed(paths: &Paths, error: String) -> String {
    if is_cancelled(&error) {
        return error;
    }
    let full = disk_full(&paths.local, ROOM);
    if full {
        crate::object_cache::forget(&paths.local);
    }
    or_disk_full(paths, error, full)
}

fn or_disk_full(paths: &Paths, error: String, full: bool) -> String {
    // The file given is not a cartridge the launcher takes: true with any disk.
    let about_the_file = crate::error::code_of(&error).is_some_and(|c| c.starts_with("cartridge.") && !c.starts_with("cartridge.copy"));
    if !full || about_the_file {
        return error;
    }
    log(paths, &format!("[disk] full: {error}"));
    fail("prepare.diskFull").with("path", paths.local.display()).into()
}

/// Stops here when the player cancelled.
pub(crate) fn go_on(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::SeqCst) { Err(cancelled()) } else { Ok(()) }
}

pub(crate) fn s(p: &Path) -> String {
    p.display().to_string()
}

pub(crate) fn log(paths: &Paths, text: &str) {
    let dir = paths.data.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("preparation.log")) {
        use std::io::Write;
        let _ = writeln!(f, "{text}");
    }
}

/// A cartridge being added: its version, and whether the player had not given it before (then
/// a cancelled preparation takes it away again, `forget_cartridge`).
#[derive(Clone, Copy)]
struct Added {
    version: &'static Version,
    new: bool,
}

/// Cartridge → copy, data pack, code modules; the cartridge's version. `expected`: the version
/// whose cartridge is asked for (another one is refused before anything is copied). Checks
/// `cancel` between the steps; `added` says which version it touches as soon as it is known.
fn import_cartridge(paths: &Paths, sdk: &Sdk, from: &Path, expected: Option<&Version>, report: Report, cancel: &AtomicBool, added: &mut Option<Added>) -> Result<&'static Version, String> {
    step(report, "read", -1.0);
    let rom = std::fs::read(from).map_err(|e| fail("prepare.cartridgeReadFailed").detail(e))?;
    go_on(cancel)?;
    let checked = cartridge::check(&rom, &mut |p| step(report, "verify", p))?;
    go_on(cancel)?;
    let version = cartridge::version_of(&checked.code).ok_or_else(|| fail("cartridge.unknown").with("sha1", &checked.sha1))?;
    if let Some(want) = expected.filter(|w| w.code != version.code) {
        return Err(fail("cartridge.otherVersion").with("given", version.id).with("wanted", want.id).into());
    }
    // The version recognised from the dump (SHA-1, game code): the screen says which, before the
    // long steps, in particular when it is not the one the player added it for.
    report(Step { step: "detected", progress: 1.0, detail: version.code.to_string() });
    *added = Some(Added { version, new: !cartridge_copy(paths, version).is_file() && !pak(paths, version).is_file() });
    // In a kit of several games, the files of this cartridge's game.
    let sdk = &sdk.for_version(version);
    // Another version's code is made the first one's by "ntr-recomp extract" with the kit's
    // code_variants.tsv (the same executable): an older kit does not have it.
    let variants = sdk.files.join("code_variants.tsv");
    let supported = sdk.supports(version);
    if supported && !version.canonical && !variants.is_file() {
        return Err(fail("prepare.kitTooOld").into());
    }
    go_on(cancel)?;
    step(report, "copy", -1.0);
    let copy = cartridge::copy_in(&paths.cartridge(), from, &rom, version)?;
    cartridge::record_cached_meta(&paths.cartridge_meta(), &copy, cartridge::CartridgeMeta::from_version(version));
    go_on(cancel)?;
    cartridge::write_pak(&rom, &checked.sha1, &pak(paths, version), &mut |p| step(report, "pack", p))?;
    go_on(cancel)?;
    // The launcher's illustrations (art.rs), each version's own: a failure only leaves the gradients.
    if let Err(e) = crate::art::extract(&rom, &paths.art_of(version)) {
        log(paths, &format!("[art] {e}"));
    }
    drop(rom);
    // Another game's cartridge (IE1 with IE2's kit): kept, but its code is not this kit's game's,
    // so the modules of the kit's game stay as they are.
    if !supported {
        log(paths, &format!("[cartridge] {} ({}), {}: waits for its game's kit", version.code, checked.region, checked.sha1));
        return Ok(version);
    }

    step(report, "extract", -1.0);
    let extract = paths.local.join("build").join("extract");
    patience::clear(&extract).map_err(|e| write_failed(&extract, e))?;
    // Kits that carry dsprot.tsv have "ntr-recomp extract"; older ones only dsd.
    let dsprot = sdk.files.join("dsprot.tsv");
    let (tag, command) = if dsprot.is_file() {
        let recomp = sdk.dir.join("bin").join(format!("ntr-recomp{EXE}"));
        let mut args = vec![s(&recomp), "extract".into(), s(&copy), s(&extract), s(&dsprot)];
        if variants.is_file() {
            args.push(s(&variants));
        }
        ("ntr-recomp extract", args)
    } else {
        let dsd = sdk.dir.join("bin").join(format!("dsd{EXE}"));
        ("dsd", vec![s(&dsd), "rom".into(), "extract".into(), "--rom".into(), s(&copy), "--output-path".into(), s(&extract)])
    };
    run_again(&command, cancel).map_err(|e| match e {
        Stop::Cancelled => cancelled(),
        Stop::Failed(out) => {
            log(paths, &format!("[{tag}] {out}"));
            String::from(fail("prepare.extractFailed"))
        }
    })?;
    go_on(cancel)?;
    let modules = sdk.modules(paths);
    patience::clear(&modules).map_err(|e| write_failed(&modules, e))?;
    std::fs::create_dir_all(&modules).map_err(|e| write_failed(&modules, e))?;
    for part in ["arm9", "arm9_overlays"] {
        // On the disk before "ok" says so: the next preparations start from them.
        settle_all(&extract.join(part)).and_then(|()| patience::rename(&extract.join(part), &modules.join(part))).map_err(|e| write_failed(&modules, e))?;
    }
    let _ = std::fs::remove_dir_all(&extract); // the rest is already in the pack
    patience::write(&modules.join("ok"), format!("{} {}\n", sdk.version, sdk.game).as_bytes()).map_err(|e| write_failed(&modules, e))?;
    log(paths, &format!("[cartridge] {} ({}), {}", version.code, checked.region, checked.sha1));
    Ok(version)
}

/// Validated fields of `toolchain.txt` (Windows compiler download).
#[cfg(any(windows, test))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ToolchainSpec {
    pub dir: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Parses and validates `toolchain.txt`: refuses an empty or malformed expected SHA-256 (or an
/// unsafe directory / non-HTTPS URL) before any download or extraction starts.
#[cfg(any(windows, test))]
pub(crate) fn parse_toolchain_spec(spec: &str) -> Result<ToolchainSpec, String> {
    let dir = value(spec, "dir");
    let url = value(spec, "url");
    let sha256 = value(spec, "sha256").to_ascii_lowercase();
    let size: u64 = value(spec, "size").parse().unwrap_or(0);
    if dir.is_empty() || dir.contains(['/', '\\']) || dir == "." || dir == ".." {
        return Err(fail("prepare.compilerDownloadFailed").detail("invalid toolchain directory").into());
    }
    if !url.starts_with("https://") {
        return Err(fail("prepare.compilerDownloadFailed").detail("invalid toolchain URL").into());
    }
    if sha256.len() != 64 || !sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(fail("prepare.compilerDownloadFailed").detail("empty or invalid toolchain SHA-256").into());
    }
    Ok(ToolchainSpec { dir, url, sha256, size })
}

/// Windows: downloads once the compiler pinned in `toolchain.txt` and checks its SHA-256.
#[cfg(windows)]
fn ensure_toolchain(paths: &Paths, sdk: &Sdk, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    ensure_toolchain_from(paths, &sdk.dir.join("toolchain.txt"), report, cancel)
}

/// Downloads and unpacks the compiler without what a game does not use. False when this server does not give a part of a
/// file, or when the parts do not make a compiler: it is then downloaded whole. The parts already there are kept when
/// the network fails.
#[cfg(windows)]
fn toolchain_by_parts(
    paths: &Paths, tools: &Path, spec: &ToolchainSpec, size: u64, parts: &[crate::toolchain_parts::Part], report: Report, cancel: &AtomicBool,
) -> Result<bool, String> {
    let dir = tools.join("parts");
    std::fs::create_dir_all(&dir).map_err(|e| write_failed(&dir, e))?;
    let total: u64 = parts.iter().map(|p| p.to - p.from).sum();
    let mut before = 0;
    let give_up = |why: &str| {
        log(paths, &format!("[compiler] whole archive instead of its parts: {why}"));
        let _ = std::fs::remove_dir_all(&dir);
        Ok(false)
    };
    for p in parts {
        step(report, "download", before as f64 / total as f64);
        if !p.good(&dir) {
            let (file, length) = (p.file(&dir), p.to - p.from);
            let _ = std::fs::remove_file(&file);
            let done = AtomicBool::new(false);
            let result = std::thread::scope(|scope| {
                scope.spawn(|| {
                    while !done.load(Ordering::SeqCst) {
                        std::thread::sleep(std::time::Duration::from_millis(250));
                        if let Ok(m) = file.metadata() {
                            step(report, "download", (before + m.len().min(length)) as f64 / total as f64);
                        }
                    }
                });
                // More than asked for (--max-filesize): the server sends the whole file.
                let r = run_or_cancel(
                    &["curl.exe".into(), "-L".into(), "--fail".into(), "--silent".into(), "--show-error".into(), "--retry".into(), "3".into(),
                        "--connect-timeout".into(), "30".into(), "--speed-limit".into(), "1".into(), "--speed-time".into(), "60".into(),
                        "--max-filesize".into(), length.to_string(), "-r".into(), format!("{}-{}", p.from, p.to - 1),
                        "-o".into(), s(&file), spec.url.clone()],
                    cancel,
                );
                done.store(true, Ordering::SeqCst);
                r
            });
            match result {
                Ok(()) if p.good(&dir) => {}
                Ok(()) => return give_up("a part is not the one expected"),
                Err(Stop::Cancelled) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    return Err(cancelled());
                }
                // Refused (22), or not given by parts (33, 63): the whole archive may still pass.
                Err(Stop::Failed(out)) if ["(22)", "(33)", "(63)"].iter().any(|n| out.contains(&format!("curl: {n}"))) => return give_up(out.trim()),
                Err(Stop::Failed(out)) => return Err(fail("prepare.compilerDownloadFailed").detail(out.trim()).into()),
            }
        }
        before += p.to - p.from;
    }
    step(report, "installCompiler", -1.0);
    if let Err(e) = place_toolchain(tools, &spec.dir, cancel, |to| crate::toolchain_parts::unpack(&dir, size, parts, to, cancel))? {
        go_on(cancel)?;
        return give_up(&e);
    }
    let _ = patience::clear(&dir);
    Ok(true)
}

/// Unpacks the compiler beside, then puts it in its place: one unpacked halfway (the PC turned off, the disk full) would
/// look complete to the next preparation. `Ok(Err)`: it does not unpack.
#[cfg(windows)]
fn place_toolchain(tools: &Path, dir: &str, cancel: &AtomicBool, unpack: impl Fn(&Path) -> Result<usize, String>) -> Result<Result<(), String>, String> {
    let (fresh, place) = (tools.join("new"), tools.join(dir));
    patience::clear(&fresh).and_then(|()| std::fs::create_dir_all(&fresh)).map_err(|e| write_failed(&fresh, e))?;
    if let Err(e) = unpack(&fresh) {
        let _ = patience::clear(&fresh);
        go_on(cancel)?;
        return Ok(Err(e));
    }
    // The one there steps aside whole: taken away file by file, one still held would leave a compiler with holes.
    let old = tools.join("old");
    let placed = patience::clear(&old).and_then(|()| match patience::rename(&place, &old) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        done => done,
    });
    let placed = placed.and_then(|()| {
        patience::rename(&fresh.join(dir), &place).inspect_err(|_| {
            let _ = patience::rename(&old, &place);
        })
    });
    let _ = patience::clear(&fresh);
    if placed.is_ok() {
        let _ = patience::clear(&old);
    }
    placed.map_err(|e| write_failed(&place, e))?;
    Ok(Ok(()))
}

/// After a game that could not be built: whether the compiler was the cause (damaged by a power cut, a file taken away),
/// and it was installed again. One installed before anything was written down about it is, once, in doubt.
#[cfg(windows)]
pub(crate) fn toolchain_again(paths: &Paths, spec_path: &Path, error: &str, report: Report, cancel: &AtomicBool) -> Result<bool, String> {
    let blamed = ["prepare.compileFailed", "prepare.linkFailed", "prepare.compilerBlocked", "prepare.compilerMissing"];
    if !crate::error::code_of(error).is_some_and(|c| blamed.contains(&c.as_str())) {
        return Ok(false);
    }
    let Ok(spec) = parse_toolchain_spec(&read(spec_path)) else { return Ok(false) };
    let place = paths.local.join("tools").join(&spec.dir);
    let state = crate::toolchain_parts::whole(&place, cancel);
    go_on(cancel)?;
    let why = match &state {
        Some(Ok(())) => return Ok(false),
        Some(Err(e)) => e,
        None => "installed by an earlier launcher",
    };
    log(paths, &format!("[compiler] installed again: {why}"));
    // The one there goes only once the other is ready beside it.
    match install_toolchain(paths, &spec, report, cancel) {
        Ok(()) => Ok(true),
        // Only in doubt, and it cannot be replaced: what failed first is what to say.
        Err(e) if state.is_none() && !is_cancelled(&e) => {
            log(paths, &format!("[compiler] not installed again: {e}"));
            let tools = paths.local.join("tools");
            let _ = patience::clear(&tools.join("parts"));
            let _ = std::fs::remove_file(tools.join(format!("{}.zip.part", spec.dir)));
            Ok(false)
        }
        Err(e) => Err(e),
    }
}

#[cfg(windows)]
pub(crate) fn ensure_toolchain_from(paths: &Paths, spec_path: &Path, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    let parsed = parse_toolchain_spec(&read(spec_path))?;
    let place = paths.local.join("tools").join(&parsed.dir);
    // The .zip an earlier launcher left ("download.zip" up to 0.1.35): unpacking it was cut short.
    let cut_short = [format!("{}.zip", parsed.dir), "download.zip".into()].iter().any(|n| paths.local.join("tools").join(n).exists());
    if compilers(&place) && !cut_short {
        step(report, "installCompiler", -1.0);
        let Err(e) = crate::toolchain_parts::whole_once(&place, cancel) else { return go_on(cancel) };
        log(paths, &format!("[compiler] installed again: {e}"));
    }
    install_toolchain(paths, &parsed, report, cancel)
}

/// Both compilers are there: C++ for the DS games, C for the 3DS ones.
#[cfg(windows)]
fn compilers(place: &Path) -> bool {
    ["clang++.exe", "clang.exe"].iter().all(|n| place.join("bin").join(format!("x86_64-w64-mingw32-{n}")).is_file())
}

#[cfg(windows)]
fn install_toolchain(paths: &Paths, parsed: &ToolchainSpec, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    let place = paths.local.join("tools").join(&parsed.dir);
    let tools = paths.local.join("tools");
    // Each compiler its own: the two kits may pin different ones.
    let mut zip = tools.join(format!("{}.zip", parsed.dir));
    let sum = |p: &Path| -> String {
        use sha2::Digest;
        patience::patiently(|| std::fs::File::open(p))
            .ok()
            .and_then(|mut f| {
                let mut h = sha2::Sha256::new();
                std::io::copy(&mut f, &mut h).ok()?;
                Some(format!("{:x}", h.finalize()))
            })
            .unwrap_or_default()
    };
    // Up to 0.1.35 it was unpacked in place from this name: a whole one still there means a compiler cut short.
    let before = tools.join("download.zip");
    if before.exists() {
        if sum(&before) == parsed.sha256 {
            let _ = std::fs::rename(&before, &zip);
        } else {
            let _ = std::fs::remove_file(&before);
        }
    }
    std::fs::create_dir_all(&tools).map_err(|e| write_failed(&tools, e))?;
    // Another name than an earlier launcher's, which says the compiler there is not whole.
    if !zip.exists() {
        zip = tools.join(format!("{}.zip.part", parsed.dir));
    }
    // A whole archive begun by an earlier launcher goes on; else only the parts a game needs.
    if !zip.exists() {
        if let Some((size, parts)) = crate::toolchain_parts::of(&parsed.sha256) {
            if toolchain_by_parts(paths, &tools, parsed, size, &parts, report, cancel)? && compilers(&place) {
                return Ok(());
            }
        }
    }
    if sum(&zip) != parsed.sha256 {
        step(report, "download", 0.0);
        // A download cut short goes on from there; a whole file that is not the right one starts again.
        if zip.metadata().is_ok_and(|m| m.len() >= parsed.size) {
            let _ = std::fs::remove_file(&zip);
        }
        let done = AtomicBool::new(false);
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    if let (Ok(m), true) = (zip.metadata(), parsed.size > 0) {
                        step(report, "download", m.len() as f64 / parsed.size as f64);
                    }
                }
            });
            let r = run_or_cancel(
                &["curl.exe".into(), "-L".into(), "--fail".into(), "--silent".into(), "--show-error".into(), "--retry".into(), "3".into(),
                    // Nothing received for a minute: it stops, instead of waiting for ever.
                    "--connect-timeout".into(), "30".into(), "--speed-limit".into(), "1".into(), "--speed-time".into(), "60".into(),
                    "-C".into(), "-".into(), "-o".into(), s(&zip), parsed.url.clone()],
                cancel,
            );
            done.store(true, Ordering::SeqCst);
            r
        });
        result.map_err(|e| match e {
            Stop::Cancelled => {
                let _ = std::fs::remove_file(&zip);
                cancelled()
            }
            Stop::Failed(out) => fail("prepare.compilerDownloadFailed").detail(out.trim()).into(),
        })?;
        step(report, "verifyDownload", -1.0);
        if sum(&zip) != parsed.sha256 {
            let _ = std::fs::remove_file(&zip);
            return Err(fail("prepare.compilerDamaged").into());
        }
    }
    go_on(cancel)?;
    step(report, "installCompiler", -1.0);
    place_toolchain(&tools, &parsed.dir, cancel, |to| crate::toolchain_parts::unpack_whole(&zip, to, cancel))?
        .map_err(|e| fail("prepare.compilerExtractFailed").detail(e))?;
    let _ = std::fs::remove_file(&zip);
    if compilers(&place) { Ok(()) } else { Err(fail("prepare.compilerIncomplete").into()) }
}

/// The cores used: all of them, as what runs on them lets the rest of the PC go first (`run_or_cancel`); fewer
/// when the memory is short.
pub fn workers() -> usize {
    #[cfg(test)]
    if let Some(n) = std::env::var("IE_TEST_WORKERS").ok().and_then(|n| n.parse().ok()) {
        return n;
    }
    workers_for(std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2), memory())
}

/// A compiler takes up to 250 MB for the game's code and 570 MB for the engine's: 400 MB each, past what the system and
/// the player's other programs need.
fn workers_for(cores: usize, memory: Option<u64>) -> usize {
    let room = memory.map_or(cores, |m| (m.saturating_sub(2 << 30) / (400 << 20)) as usize);
    cores.min(room).max(1)
}

/// The memory of this PC, in bytes.
fn memory() -> Option<u64> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m.ullTotalPhys)
    }
    #[cfg(unix)]
    {
        let (pages, size) = unsafe { (libc::sysconf(libc::_SC_PHYS_PAGES), libc::sysconf(libc::_SC_PAGESIZE)) };
        (pages > 0 && size > 0).then(|| pages as u64 * size as u64)
    }
}

/// How long a file takes to compile, next to the others: the game's code is long but plain, a line of the engine costs
/// some nine times more, and reading the headers counts for the small ones.
fn weight(source: &Path) -> u64 {
    let size = source.metadata().map_or(0, |m| m.len());
    let game = source.parent().is_some_and(|d| d.ends_with("gen"));
    100_000 + size * if game { 1 } else { 9 }
}

pub(crate) fn cpp_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "cpp")).collect();
    v.sort();
    v
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()))?;
        } else {
            std::fs::copy(e.path(), to.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// Copies `from` to a temporary file next to `to` and renames it into place.
/// On macOS, overwriting a signed Mach-O binary or library in place can invalidate
/// the kernel's cached code signature on the existing inode; renaming replaces the
/// directory entry with a fresh inode instead.
pub(crate) fn copy_replace(from: &Path, to: &Path) -> std::io::Result<()> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Some(name) = to.file_name() else {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "destination has no file name"));
    };
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(name);
    tmp_name.push(format!(".{}.{seq}.tmp", std::process::id()));
    let tmp = to.with_file_name(tmp_name);
    let _ = std::fs::remove_file(&tmp);
    let result = patience::patiently(|| std::fs::copy(from, &tmp)).and_then(|_| patience::settle(&tmp)).and_then(|()| patience::rename(&tmp, to));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

fn copy_sdl3_libs(lib_dir: &Path, game: &Path) -> std::io::Result<()> {
    for e in std::fs::read_dir(lib_dir).into_iter().flatten().flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("libSDL3.so") || (name.starts_with("libSDL3") && name.ends_with(".dylib")) {
            copy_replace(&p, &game.join(e.file_name()))?;
        }
    }
    Ok(())
}

/// Runs the compiler commands (`jobs`: the command and its source file) on `workers()` cores,
/// the longest files first, so that no core ends up waiting for the last one. Reports the `compile` step: the part of the
/// work done, then how many files that is. A file that fails three times stops the others (in logs/preparation.log).
/// A file compiled by an earlier preparation, and still the same, comes from `kept`.
pub(crate) fn compile_jobs(paths: &Paths, jobs: &[(Vec<String>, PathBuf)], kept: Option<&ObjectCache>, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    let total = jobs.len();
    let threads = workers();
    // The files kept from before cost no time: the screen leaves them out of the pace.
    let detail = |n: usize| format!("{total}|{threads}|{}|{n}", kept.map_or(0, |k| k.taken()));
    report(Step { step: "compile", progress: 0.0, detail: detail(0) });
    let mut left: Vec<(u64, usize)> = jobs.iter().enumerate().map(|(i, j)| (weight(&j.1), i)).collect();
    left.sort_by_key(|&(w, i)| (std::cmp::Reverse(w), i));
    let all: u64 = left.iter().map(|o| o.0).sum();
    let finished = Mutex::new((0usize, 0u64));
    let done = |weight: u64| {
        let (n, part) = {
            let mut f = finished.lock().unwrap();
            *f = (f.0 + 1, f.1 + weight);
            *f
        };
        report(Step { step: "compile", progress: part as f64 / all as f64, detail: detail(n) });
    };
    let mut working = threads;
    let mut stumbled = false;
    while !left.is_empty() {
        let next = AtomicUsize::new(0);
        let failures: Mutex<Vec<(u64, usize)>> = Mutex::default();
        std::thread::scope(|scope| {
            for _ in 0..working {
                scope.spawn(|| loop {
                    if cancel.load(Ordering::SeqCst) || !failures.lock().unwrap().is_empty() {
                        return;
                    }
                    let Some(&(weight, i)) = left.get(next.fetch_add(1, Ordering::SeqCst)) else { return };
                    match compile_or_take(&jobs[i].0, &jobs[i].1, kept, cancel) {
                        Ok(()) => done(weight),
                        Err(Stop::Cancelled) => return,
                        Err(Stop::Failed(_)) => failures.lock().unwrap().push((weight, i)),
                    }
                });
            }
        });
        go_on(cancel)?;
        // Not enough memory for several at once, or a file held by an antivirus: again, alone and a little later.
        for (weight, i) in failures.into_inner().unwrap() {
            log(paths, &format!("[compile] again, alone: {}", jobs[i].1.display()));
            match again(cancel, || compile_or_take(&jobs[i].0, &jobs[i].1, kept, cancel)) {
                Ok(()) => done(weight),
                Err(Stop::Cancelled) => return Err(cancelled()),
                Err(Stop::Failed(out)) => {
                    log(paths, &format!("[compile] {}:\n{out}", jobs[i].1.display()));
                    let blocked = cfg!(windows) && out.starts_with(NOT_STARTED);
                    return Err(if blocked { fail("prepare.compilerBlocked").with("path", paths.local.join("tools").display()) } else { fail("prepare.compileFailed") }.into());
                }
            }
            // Once is an accident; twice, there are too many of them.
            if stumbled {
                working = (working / 2).max(1);
            }
            stumbled = true;
        }
        left.drain(..next.into_inner().min(left.len()));
    }
    go_on(cancel)?;
    if let Some(k) = kept {
        log(paths, &format!("[compile] {} of {total} files kept from before", k.taken()));
    }
    Ok(())
}

fn compile_or_take(command: &[String], source: &Path, kept: Option<&ObjectCache>, cancel: &AtomicBool) -> Result<(), Stop> {
    let object = command.iter().position(|a| a == "-o").and_then(|i| command.get(i + 1)).map(PathBuf::from);
    let (Some(kept), Some(object)) = (kept, object) else { return run_or_cancel(command, cancel) };
    let key = kept.key(command, source, &object, cancel)?;
    if key.as_ref().is_some_and(|k| kept.take(k, &object)) {
        return Ok(());
    }
    run_or_cancel(command, cancel)?;
    if let Some(k) = &key {
        kept.keep(k, &object);
    }
    Ok(())
}

/// Links the files `compile_jobs` left. When that fails with files kept from before among them, the
/// doubt is on those: they go, and everything is compiled again before the kit is said not to build.
pub(crate) fn link_objects(
    paths: &Paths, link: &[String], jobs: &[(Vec<String>, PathBuf)], kept: Option<&ObjectCache>, report: Report, cancel: &AtomicBool,
) -> Result<(), Stop> {
    match (run_again(link, cancel), kept) {
        (Err(Stop::Failed(out)), Some(k)) if k.taken() > 0 => {
            log(paths, &format!("[link] again, without the files kept from before: {out}"));
            k.forget();
            if compile_jobs(paths, jobs, None, report, cancel).is_err() {
                return Err(if cancel.load(Ordering::SeqCst) { Stop::Cancelled } else { Stop::Failed(out) });
            }
            step(report, "link", -1.0);
            run_or_cancel(link, cancel)
        }
        (result, _) => result,
    }
}

#[derive(Clone, Copy)]
enum LinkTarget {
    Windows,
    MacOs,
    Linux,
}

impl LinkTarget {
    fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// Linker arguments for the recompiled DS executable, matching `runtime/CMakeLists.txt` and
/// `game/CMakeLists.txt` (including Winsock2 and BCrypt for `online_bridge.cpp` on Windows).
fn link_args(cxx: &Path, output: &Path, rsp: &Path, sdk_dir: &Path, own_sdl: bool, target: LinkTarget) -> Vec<String> {
    let mut link = vec![s(cxx), "-o".into(), s(output), format!("@{}", s(rsp))];
    match target {
        LinkTarget::Windows => {
            link.extend([
                "-static".into(),
                s(&sdk_dir.join("sdl3/lib/libSDL3.dll.a")),
                "-lshell32".into(),
                "-lws2_32".into(),
                "-lbcrypt".into(),
                "-Wl,--disable-dynamicbase".into(),
                "-Wl,--large-address-aware".into(),
            ]);
        }
        LinkTarget::MacOs | LinkTarget::Linux => {
            // SDL3 next to the game: $ORIGIN on Linux, @executable_path on macOS.
            let here = if matches!(target, LinkTarget::MacOs) { "@executable_path" } else { "$ORIGIN" };
            if own_sdl {
                link.extend([format!("-L{}", s(&sdk_dir.join("sdl3/lib"))), format!("-Wl,-rpath,{here}")]);
            }
            link.extend(["-lSDL3".into(), "-pthread".into()]);
            if matches!(target, LinkTarget::Linux) {
                link.push("-ldl".into());
                // A fixed address for the savestates (game/CMakeLists.txt); Apple silicon only makes
                // position-independent programs, so a savestate there lasts as long as the game runs.
                link.push("-no-pie".into());
            }
        }
    }
    link
}

/// Modules → C++ → executable, in `game/`; once more when the compiler had to be repaired.
fn build(paths: &Paths, sdk: &Sdk, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    let result = build_ready(paths, sdk, report, cancel);
    #[cfg(windows)]
    if let Err(e) = &result {
        if toolchain_again(paths, &sdk.dir.join("toolchain.txt"), e, report, cancel)? {
            return build_ready(paths, sdk, report, cancel);
        }
    }
    result
}

/// With the kit's compiled engine when it is this compiler's;
/// if a game cannot be linked with it, everything is compiled here.
fn build_ready(paths: &Paths, sdk: &Sdk, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    let ready = if cfg!(windows) { ReadyEngine::open(&sdk.dir, &sdk.game) } else { None };
    let result = build_with(paths, sdk, ready.as_ref(), report, cancel);
    match &result {
        Err(e) if ready.is_some() && crate::error::code_of(e).as_deref() == Some("prepare.linkFailed") => {
            log(paths, "[link] again, without the kit's compiled engine");
            build_with(paths, sdk, None, report, cancel)
        }
        _ => result,
    }
}

fn build_with(paths: &Paths, sdk: &Sdk, ready: Option<&ReadyEngine>, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    let _work = crate::linux_compiler::ensure(paths, report, cancel)?;
    let tc = toolchain(paths, sdk);
    // Linux and macOS use the system's compiler: without one, say so plainly. On macOS, asking
    // for it opens Apple's window to install the Command Line Tools.
    if !cfg!(windows) && run(&[s(&tc.cxx), "--version".into()]).is_err() {
        log(paths, &format!("[compile] {} --version failed", tc.cxx.display()));
        return Err(fail("prepare.compilerMissing").into());
    }
    let work = paths.local.join("build");
    patience::clear(&work).map_err(|e| write_failed(&work, e))?;
    std::fs::create_dir_all(work.join("obj")).map_err(|e| write_failed(&work, e))?;

    // The manifest names the modules {modules}/…: they exist only on this PC.
    let modules = s(&sdk.modules(paths)).replace('\\', "/");
    let manifest = std::fs::read_to_string(sdk.files.join("manifest.tsv")).map_err(|e| fail("prepare.kitIncomplete").detail(e))?;
    std::fs::write(work.join("manifest.tsv"), manifest.replace("{modules}", &modules)).map_err(|e| write_failed(&work, e))?;
    go_on(cancel)?;
    step(report, "recompile", -1.0);
    let recomp = sdk.dir.join("bin").join(format!("ntr-recomp{EXE}"));
    run_again(&[s(&recomp), s(&work.join("manifest.tsv")), s(&work.join("gen"))], cancel).map_err(|e| match e {
        Stop::Cancelled => cancelled(),
        Stop::Failed(out) => {
            log(paths, &format!("[ntr-recomp] {out}"));
            String::from(fail("prepare.recompileFailed"))
        }
    })?;

    // Savestates restore stacks from another session: no canaries (they change at each launch)
    // and, at link time, a fixed address. Like game/CMakeLists.txt.
    let inc = |d: &str| format!("-I{}", s(&sdk.dir.join(d)));
    let mut common = vec![s(&tc.cxx), "-std=c++20".into(), "-fno-stack-protector".into(), inc("include"), inc("imgui")];
    let own_sdl = sdk.dir.join("sdl3").join("include").join("SDL3").join("SDL.h").is_file();
    if own_sdl {
        common.push(inc("sdl3/include"));
    }
    if sdk.game != "boej" {
        common.push(format!("-DNTR_KNOWN_DUMPS_HEADER=\"known_dumps_{}.h\"", sdk.game));
        common.push(format!("-DNTR_GAME_HEADER=\"game_{}.h\"", sdk.game));
    }
    common.push(format!("-DNTR_GAME_ID=\"{}\"", sdk.game));
    common.push(format!("-DNTR_ENGINE_VERSION=\"{}\"", sdk.version));
    let mut jobs: Vec<(Vec<String>, PathBuf)> = Vec::new();
    let mut objects: Vec<PathBuf> = Vec::new();
    let mut add = |source: PathBuf, name: String, flags: &[String]| {
        let obj = work.join("obj").join(format!("{name}.o"));
        let mut args = common.clone();
        args.extend_from_slice(flags);
        args.extend(["-c".into(), s(&source), "-o".into(), s(&obj)]);
        if let Some(made) = ready.and_then(|r| r.object(&args, &source)) {
            objects.push(made);
            return;
        }
        jobs.push((args, source));
        objects.push(obj);
    };
    // The generated code first: it is most of the work, so the cores stay busy until the end.
    let gen_flags = ["-O1".into(), "-w".into(), "-fno-strict-aliasing".into(), format!("-I{}", s(&work.join("gen")))];
    for f in cpp_files(&work.join("gen")) {
        let name = format!("gen_{}", f.file_stem().unwrap().to_string_lossy());
        add(f, name, &gen_flags);
    }
    let opt = ["-O2".into(), "-DNDEBUG".into()];
    for (dir, prefix) in [("runtime", "rt"), ("ui", "ui"), ("imgui", "imgui")] {
        for f in cpp_files(&sdk.dir.join(dir)) {
            let name = format!("{prefix}_{}", f.file_stem().unwrap().to_string_lossy());
            add(f, name, &opt);
        }
    }
    add(sdk.dir.join("game").join("main.cpp"), "main".into(), &opt);

    if ready.is_some() {
        log(paths, &format!("[compile] {} files of the engine came compiled with the kit", objects.len() - jobs.len()));
    }
    let kept = ObjectCache::open(&paths.local, &sdk.game, &tc.cxx);
    compile_jobs(paths, &jobs, kept.as_ref(), report, cancel)?;

    step(report, "link", -1.0);
    let game = paths.game();
    std::fs::create_dir_all(&game).map_err(|e| write_failed(&game, e))?;
    if cfg!(windows) {
        // The icon (game/icon.rc); without windres, the game simply has no icon.
        let windres = tc.cxx.with_file_name(format!("x86_64-w64-mingw32-windres{EXE}"));
        let icon = work.join("obj").join("icon.o");
        // A game of a kit of several games has its own icon (games/<game>/icon.ico).
        let mut rc = sdk.dir.join("game").join("icon.rc");
        let own = sdk.files.join("icon.ico");
        if sdk.files != sdk.dir && own.is_file() {
            rc = work.join("icon.rc");
            std::fs::write(&rc, format!("1 ICON \"{}\"\n", s(&own).replace('\\', "/"))).map_err(|e| write_failed(&rc, e))?;
        }
        if run_again(&[s(&windres), s(&rc), "-O".into(), "coff".into(), "-o".into(), s(&icon)], cancel).is_ok() {
            objects.push(icon);
        }
    }
    // The response file: forward slashes, as it reads backslashes as escapes.
    let rsp: String = objects.iter().map(|o| format!("\"{}\"\n", s(o).replace('\\', "/"))).collect();
    let rsp_path = work.join("objects.rsp");
    std::fs::write(&rsp_path, rsp).map_err(|e| write_failed(&rsp_path, e))?;
    let target = game_exe(paths, sdk);
    let tmp = target.with_extension("tmp");
    let link = link_args(&tc.cxx, &tmp, &rsp_path, &sdk.dir, own_sdl, LinkTarget::current());
    link_objects(paths, &link, &jobs, kept.as_ref(), report, cancel).map_err(|e| match e {
        Stop::Cancelled => {
            let _ = std::fs::remove_file(&tmp);
            cancelled()
        }
        Stop::Failed(out) => {
            let _ = std::fs::remove_file(&tmp);
            log(paths, &format!("[link] {out}"));
            String::from(fail("prepare.linkFailed"))
        }
    })?;
    let old = target.with_extension("old");
    let _ = std::fs::remove_file(&old);
    let had_old = target.exists();
    if had_old {
        if let Err(e) = patience::rename(&target, &old) {
            let _ = std::fs::remove_file(&tmp);
            return Err(fail("prepare.replaceFailed").detail(e).into());
        }
    }
    if let Err(e) = patience::settle(&tmp).and_then(|()| patience::rename(&tmp, &target)) {
        let _ = std::fs::remove_file(&tmp);
        if had_old {
            let _ = patience::rename(&old, &target);
        }
        return Err(fail("prepare.replaceFailed").detail(e).into());
    }
    let _ = std::fs::remove_file(&old);

    // Next to the game: SDL3 and the achievement definitions, from the kit (or, for an old
    // package, next to sdk/).
    let parent = sdk.dir.parent().map(Path::to_path_buf).unwrap_or_default();
    let find = |name: &str| [sdk.dir.join(name), parent.join(name)].into_iter().find(|p| p.exists());
    if let Some(dll) = find("SDL3.dll") {
        copy_replace(&dll, &game.join("SDL3.dll")).map_err(|e| fail("prepare.replaceFailed").detail(e))?;
    }
    if own_sdl && !cfg!(windows) {
        copy_sdl3_libs(&sdk.dir.join("sdl3/lib"), &game).map_err(|e| fail("prepare.replaceFailed").detail(e))?;
    }
    let ach = if sdk.files != sdk.dir { Some(sdk.files.join("achievements")) } else { find("achievements") };
    if let Some(ach) = ach.filter(|p| p.is_dir()) {
        let to = game.join(sdk.achievements_name());
        let _ = std::fs::remove_dir_all(&to);
        let _ = copy_dir(&ach, &to);
    }
    patience::write(&sdk.stamp_file(paths), format!("{}\n", stamp(paths, sdk)).as_bytes()).map_err(|e| write_failed(&game, e))?;
    if let Some(k) = kept {
        k.clean();
    }
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

/// Everything needed for the game to be ready. `cartridge`: the cartridge the player just gave
/// (otherwise the copy already made, if the modules are missing). The cartridge given says
/// which version is played from now on (Tempête de Feu or de Glace), unless `expected` names the
/// version asked for: a cartridge of another version is then refused.
///
/// Cancelled (`cancel` set), it stops at the next step and leaves things as they were: a
/// cartridge the player was adding is taken away again (no half-copied cartridge, nor a version
/// that looks given), the version played goes back to the one before, and the work folder goes.
pub fn prepare(paths: &Paths, sdk: &Sdk, cartridge: Option<&Path>, expected: Option<&Version>, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    let _alone = crate::one_at_a_time::work(paths)?;
    let previous = game::version();
    let mut added = None;
    let result = prepare_steps(paths, sdk, cartridge, expected, report, cancel, &mut added);
    if let Err(e) = &result {
        if is_cancelled(e) {
            undo(paths, previous, added);
        }
    }
    kit_answers(paths, &crate::updates::kit_dir(paths), &sdk.dir, result.map_err(|e| failed(paths, e)))
}

/// After a preparation with the kit `used`: one that builds replaces the kit before for good; one that cannot, when it was
/// just updated, gives its place back. Only for the kit the launcher downloads (`kit`).
pub(crate) fn kit_answers(paths: &Paths, kit: &Path, used: &Path, result: Result<(), String>) -> Result<(), String> {
    if kit != used {
        return result;
    }
    match &result {
        Ok(()) if readiness(paths, Sdk::open(sdk_dir(paths)).as_ref()) == Readiness::Ready => crate::updates::kit_built(kit),
        Err(e) => {
            let code = crate::error::code_of(e).unwrap_or_default();
            let build = ["kitIncomplete", "extractFailed", "recompileFailed", "compileFailed", "linkFailed"];
            if code.strip_prefix("prepare.").is_some_and(|c| build.contains(&c)) && crate::updates::previous_kit_back(kit) {
                log(paths, &format!("[kit] the previous version is back: {e}"));
                return Err(fail("prepare.previousKitBack").into());
            }
        }
        _ => {}
    }
    result
}

/// After a cancel: the work in progress goes, and the cartridge being added if it was new.
fn undo(paths: &Paths, previous: &'static Version, added: Option<Added>) {
    let _ = std::fs::remove_dir_all(paths.local.join("build"));
    if let Some(a) = added {
        // The temporary files of a copy or a pack cut short.
        let _ = std::fs::remove_file(cartridge_copy(paths, a.version).with_extension("nds.tmp"));
        let _ = std::fs::remove_file(pak(paths, a.version).with_extension("pak.tmp"));
        if a.new {
            forget_cartridge(paths, a.version);
        }
    }
    if game::version().code != previous.code {
        if let Err(e) = choose_version(paths, previous) {
            log(paths, &format!("[version] {e}"));
        }
    }
    log(paths, "--- cancelled");
}

/// Takes a version's cartridge away (its copy, data pack and pictures): as if it was never given.
fn forget_cartridge(paths: &Paths, v: &Version) {
    let _ = std::fs::remove_file(cartridge_copy(paths, v));
    let _ = std::fs::remove_file(pak(paths, v));
    let _ = std::fs::remove_dir_all(paths.art_of(v));
}

fn prepare_steps(paths: &Paths, sdk: &Sdk, cartridge: Option<&Path>, expected: Option<&Version>, report: Report, cancel: &AtomicBool, added: &mut Option<Added>) -> Result<(), String> {
    let started = std::time::Instant::now();
    log(paths, &format!("--- preparation, kit {}", sdk.version));
    let current = game::version();
    let copy = cartridge_copy(paths, current);
    let has_data = pak(paths, current).is_file() && sdk.for_version(current).has_modules(paths);
    if let Some(from) = cartridge {
        let version = import_cartridge(paths, sdk, from, expected, report, cancel, added)?;
        go_on(cancel)?;
        if let Err(e) = choose_version(paths, version) {
            log(paths, &format!("[version] {e}"));
        }
        if !sdk.supports(version) {
            step(report, "done", 1.0);
            return Ok(()); // readiness: NoGameKit
        }
    } else if !sdk.supports(current) {
        return Err(fail("prepare.noGameKit").into());
    } else if !has_data {
        if !copy.is_file() {
            return Err(fail("prepare.cartridgeMissing").into());
        }
        import_cartridge(paths, sdk, &copy, None, report, cancel, &mut None)?;
    }
    #[cfg(windows)]
    ensure_toolchain(paths, sdk, report, cancel)?;
    if readiness(paths, Some(sdk)) != Readiness::Ready {
        // The game of the version played (a kit of several games builds one at a time).
        build(paths, &sdk.for_version(game::version()), report, cancel)?;
    }
    log(paths, &format!("--- ready in {:.0} s", started.elapsed().as_secs_f64()));
    step(report, "done", 1.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states() {
        let d = std::env::temp_dir().join(format!("ie-prep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        assert_eq!(readiness(&paths, None), Readiness::NoSdk);
        assert!(Sdk::open(d.join("sdk")).is_none());
        std::fs::create_dir_all(d.join("sdk")).unwrap();
        std::fs::write(d.join("sdk/version.txt"), "0.2.0\n").unwrap();
        let sdk = Sdk::open(d.join("sdk")).unwrap();
        assert_eq!((sdk.game.as_str(), sdk.stem.as_str(), sdk.version_files), ("ie2fr", "ie2", false));
        // A kit whose game names the files after the version.
        std::fs::write(d.join("sdk/game.txt"), "game=ie2fr\nstem=ie2\nversions=BEEF:ie2firestorm,BEBF:ie2blizzard\n").unwrap();
        assert!(Sdk::open(d.join("sdk")).unwrap().version_files);
        std::fs::remove_file(d.join("sdk/game.txt")).unwrap();
        assert_eq!(readiness(&paths, Some(&sdk)), Readiness::NeedsCartridge);
        let fire = &versions()[0];
        std::fs::create_dir_all(paths.cartridge()).unwrap();
        std::fs::write(cartridge_copy(&paths, fire), b"x").unwrap();
        assert_eq!(readiness_of(&paths, Some(&sdk), fire), Readiness::NeedsBuild);
        // Game built with this kit: ready; another kit (update): to rebuild.
        std::fs::create_dir_all(paths.game()).unwrap();
        std::fs::create_dir_all(paths.local.join("modules")).unwrap();
        std::fs::write(paths.local.join("modules/ok"), "0.2.0").unwrap();
        std::fs::write(paths.game().join("ie2firestorm.pak"), b"p").unwrap();
        std::fs::write(game_exe(&paths, &sdk), b"e").unwrap();
        std::fs::write(paths.local.join(STAMP), stamp(&paths, &sdk)).unwrap();
        assert_eq!(readiness_of(&paths, Some(&sdk), fire), Readiness::Ready);
        // Tempête de Glace: the same executable, but its own cartridge and data pack.
        let ice = cartridge::version_of("BEBF").unwrap();
        assert_eq!(readiness_of(&paths, Some(&sdk), ice), Readiness::NeedsCartridge);
        std::fs::write(cartridge_copy(&paths, ice), b"x").unwrap();
        assert_eq!(readiness_of(&paths, Some(&sdk), ice), Readiness::NeedsBuild);
        std::fs::write(paths.game().join("ie2blizzard.pak"), b"p").unwrap();
        assert_eq!(readiness_of(&paths, Some(&sdk), ice), Readiness::Ready);
        // IE1 with IE2's kit: its cartridge is kept, and waits for IE1's kit.
        let ie1 = cartridge::version_of("YEEF").unwrap();
        assert!(sdk.supports(fire) && sdk.supports(ice) && !sdk.supports(ie1));
        assert_eq!(readiness_of(&paths, Some(&sdk), ie1), Readiness::NeedsCartridge);
        std::fs::write(cartridge_copy(&paths, ie1), b"x").unwrap();
        assert_eq!(readiness_of(&paths, Some(&sdk), ie1), Readiness::NoGameKit);
        // IE1's kit plays IE1 only.
        std::fs::write(d.join("sdk/game.txt"), "game=ie1\nstem=ie1\nversions=YEEF:ie1\n").unwrap();
        let ie1_kit = Sdk::open(d.join("sdk")).unwrap();
        assert_eq!((ie1_kit.codes.as_slice(), ie1_kit.supports(ie1), ie1_kit.supports(fire)), (&["YEEF".to_string()][..], true, false));
        assert_eq!(readiness_of(&paths, Some(&ie1_kit), ie1), Readiness::NeedsBuild);
        std::fs::remove_file(d.join("sdk/game.txt")).unwrap();
        std::fs::write(d.join("sdk/version.txt"), "0.3.0\n").unwrap();
        assert_eq!(readiness_of(&paths, Sdk::open(d.join("sdk")).as_ref(), fire), Readiness::NeedsBuild);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A kit of several games: each version is built from its own game's files, with its own
    /// modules, stamp and achievements folder.
    #[test]
    fn kit_of_several_games() {
        let d = std::env::temp_dir().join(format!("ie-prep-games-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let kit = d.join("sdk");
        std::fs::create_dir_all(kit.join("games/ie2fr")).unwrap();
        std::fs::create_dir_all(kit.join("games/ie1")).unwrap();
        std::fs::write(kit.join("version.txt"), "0.4.0\n").unwrap();
        std::fs::write(kit.join("game.txt"), "game=ie2fr\nstem=ie2\nversions=BEEF:ie2firestorm,BEBF:ie2blizzard,YEEF:ie1\ngames=ie2fr,ie1\n").unwrap();
        std::fs::write(kit.join("games/ie2fr/game.txt"), "game=ie2fr\nstem=ie2\nversions=BEEF:ie2firestorm,BEBF:ie2blizzard\n").unwrap();
        std::fs::write(kit.join("games/ie1/game.txt"), "game=ie1\nstem=ie1\nversions=YEEF:ie1\n").unwrap();
        let sdk = Sdk::open(kit.clone()).unwrap();
        let (fire, ice, ie1) = (&versions()[0], &versions()[1], cartridge::version_of("YEEF").unwrap());
        assert!(sdk.supports(fire) && sdk.supports(ice) && sdk.supports(ie1));
        assert_eq!(sdk.games, ["ie2fr", "ie1"]);
        let one = sdk.for_version(ie1);
        assert_eq!((one.game.as_str(), one.stem.as_str(), one.files.clone()), ("ie1", "ie1", kit.join("games/ie1")));
        assert_eq!((one.modules(&paths), one.achievements_name()), (paths.local.join("modules-ie1"), "achievements-ie1".to_string()));
        let two = sdk.for_version(ice);
        assert_eq!((two.game.as_str(), two.files.clone()), ("ie2fr", kit.join("games/ie2fr")));
        assert_eq!((two.modules(&paths), two.achievements_name()), (paths.local.join("modules"), "achievements".to_string()));
        assert_eq!(two.stamp_file(&paths), paths.local.join(STAMP));
        // IE1 built: IE2 is not ready for all that (its own modules, executable and stamp).
        std::fs::create_dir_all(paths.cartridge()).unwrap();
        std::fs::create_dir_all(paths.game()).unwrap();
        for v in [fire, ie1] {
            std::fs::write(cartridge_copy(&paths, v), b"x").unwrap();
            std::fs::write(pak(&paths, v), b"p").unwrap();
        }
        std::fs::create_dir_all(one.modules(&paths)).unwrap();
        std::fs::write(one.modules(&paths).join("ok"), "0.4.0 ie1\n").unwrap();
        std::fs::write(game_exe(&paths, &one), b"e").unwrap();
        std::fs::write(one.stamp_file(&paths), stamp(&paths, &one)).unwrap();
        assert_eq!(readiness_of(&paths, Some(&sdk), ie1), Readiness::Ready);
        assert_eq!(readiness_of(&paths, Some(&sdk), fire), Readiness::NeedsBuild);
        // IE1's modules in IE2's folder (an older IE1 kit's) are not taken for IE2's.
        std::fs::create_dir_all(paths.local.join("modules")).unwrap();
        std::fs::write(paths.local.join("modules/ok"), "0.4.0 ie1\n").unwrap();
        assert!(!two.has_modules(&paths));
        std::fs::write(paths.local.join("modules/ok"), "0.4.0 ie2fr\n").unwrap();
        std::fs::write(game_exe(&paths, &two), b"e").unwrap();
        std::fs::write(two.stamp_file(&paths), stamp(&paths, &two)).unwrap();
        assert_eq!(readiness_of(&paths, Some(&sdk), fire), Readiness::Ready);
        // A new kit: every game is built again.
        forget_build(&paths);
        assert_eq!(readiness_of(&paths, Some(&sdk), fire), Readiness::NeedsBuild);
        assert_eq!(readiness_of(&paths, Some(&sdk), ie1), Readiness::NeedsBuild);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// The French and European IE2 side by side, with a kit of both: each its own engine game,
    /// modules, executable (the European game's own name, both stems being `ie2`) and data pack;
    /// with the French kit alone, the European cartridge is kept and waits.
    #[test]
    fn regions_side_by_side() {
        let d = std::env::temp_dir().join(format!("ie-prep-regions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let kit = d.join("sdk");
        std::fs::create_dir_all(kit.join("games/ie2fr")).unwrap();
        std::fs::create_dir_all(kit.join("games/ie2en")).unwrap();
        std::fs::write(kit.join("version.txt"), "0.5.0\n").unwrap();
        std::fs::write(kit.join("game.txt"), "game=ie2fr\nstem=ie2\nversions=BEEF:ie2firestorm,BEBF:ie2blizzard\n").unwrap();
        let (fire, ice) = (cartridge::version_of("BEEF").unwrap(), cartridge::version_of("BEBF").unwrap());
        let (fire_eu, ice_eu) = (cartridge::version_of("BEEP").unwrap(), cartridge::version_of("BEBP").unwrap());
        // The French kit alone (and an older one, without versions=): the European cartridge waits.
        let fr = Sdk::open(kit.clone()).unwrap();
        assert!(fr.supports(fire) && fr.supports(ice) && !fr.supports(fire_eu));
        std::fs::write(kit.join("game.txt"), "").unwrap();
        assert!(!Sdk::open(kit.clone()).unwrap().supports(fire_eu));
        std::fs::create_dir_all(paths.cartridge()).unwrap();
        std::fs::write(cartridge_copy(&paths, fire_eu), b"x").unwrap();
        assert_eq!(readiness_of(&paths, Some(&fr), fire_eu), Readiness::NoGameKit);
        assert_eq!(cartridge_copy(&paths, fire_eu), paths.cartridge().join("ie2firestorm-en.nds"));
        // A kit of both.
        std::fs::write(kit.join("game.txt"), "game=ie2fr\nstem=ie2\nversions=BEEF:ie2firestorm,BEBF:ie2blizzard,BEEP:ie2firestorm-en,BEBP:ie2blizzard-en\ngames=ie2fr,ie2en\n").unwrap();
        std::fs::write(kit.join("games/ie2fr/game.txt"), "game=ie2fr\nstem=ie2\nversions=BEEF:ie2firestorm,BEBF:ie2blizzard\n").unwrap();
        std::fs::write(kit.join("games/ie2en/game.txt"), "game=ie2en\nstem=ie2\nversions=BEEP:ie2firestorm-en,BEBP:ie2blizzard-en\n").unwrap();
        let sdk = Sdk::open(kit.clone()).unwrap();
        let (one, two) = (sdk.for_version(fire), sdk.for_version(ice_eu));
        assert_eq!((one.game.as_str(), one.exe.as_str(), two.game.as_str(), two.exe.as_str()), ("ie2fr", "ie2", "ie2en", "ie2en"));
        assert_eq!((one.modules(&paths), two.modules(&paths)), (paths.local.join("modules"), paths.local.join("modules-ie2en")));
        assert_eq!((two.stamp_file(&paths), two.achievements_name()), (paths.local.join("game-ie2en.version"), "achievements-ie2en".to_string()));
        assert_ne!(game_exe(&paths, &one), game_exe(&paths, &two));
        assert_eq!(exe_of(&paths, Some(&sdk), fire_eu), game_exe(&paths, &two));
        assert_eq!((pak(&paths, fire), pak(&paths, fire_eu)), (paths.game().join("ie2firestorm.pak"), paths.game().join("ie2firestorm-en.pak")));
        assert_eq!(readiness_of(&paths, Some(&sdk), fire_eu), Readiness::NeedsBuild);
        assert_eq!(readiness_of(&paths, Some(&sdk), fire), Readiness::NeedsCartridge);
        // Blizzard needs the code variants of its engine game, Firestorm (canonical) does not.
        assert!(fire_eu.canonical && !ice_eu.canonical);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A kit just updated that builds nothing gives its place back to the one before; a full disk, a cancel or a wrong
    /// cartridge say nothing about the kit.
    #[test]
    fn a_kit_that_builds_nothing() {
        let d = std::env::temp_dir().join(format!("ie-prep-kit-back-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let (kit, before) = (d.join("local/kit"), d.join("local/kit.previous"));
        for (dir, version) in [(&kit, "2"), (&before, "1")] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("version.txt"), version).unwrap();
        }
        let answer = |code: &'static str| {
            let error = kit_answers(&paths, &kit, &kit, Err(fail(code).into())).unwrap_err();
            (crate::error::code_of(&error).unwrap(), read(&kit.join("version.txt")))
        };
        for other in ["prepare.diskFull", "prepare.cancelled", "prepare.compilerMissing", "cartridge.unknown"] {
            assert_eq!(answer(other), (other.to_string(), "2".to_string()));
        }
        // A kit of the developer's, used in place, is left alone.
        assert!(kit_answers(&paths, &kit, &d, Err(fail("prepare.compileFailed").into())).is_err() && before.exists());
        assert_eq!(answer("prepare.compileFailed"), ("prepare.previousKitBack".to_string(), "1".to_string()));
        // Nothing before this one: the failure is told as it is.
        assert_eq!(answer("prepare.compileFailed"), ("prepare.compileFailed".to_string(), "1".to_string()));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A cartridge given for the version shown: any version on a first installation, then only
    /// the version shown.
    #[test]
    fn expected_cartridge() {
        let d = std::env::temp_dir().join(format!("ie-prep-expected-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let (fire, ice) = (&versions()[0], &versions()[1]);
        assert!(expected_for(&paths, fire).is_none());
        assert!(expected_for(&paths, ice).is_none());
        std::fs::create_dir_all(paths.cartridge()).unwrap();
        std::fs::write(cartridge_copy(&paths, fire), b"x").unwrap();
        // Tempête de Feu is there: its own screen still takes any cartridge (a rebuild, a first
        // copy lost), Tempête de Glace's only a Tempête de Glace one.
        assert!(expected_for(&paths, fire).is_none());
        assert_eq!(expected_for(&paths, ice).map(|v| v.code), Some("BEBF"));
        std::fs::write(cartridge_copy(&paths, ice), b"x").unwrap();
        assert_eq!(expected_for(&paths, fire).map(|v| v.code), Some("BEEF"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// The version shown at start: the one chosen last if it is there, else the first one there.
    #[test]
    fn version_at_start() {
        let d = std::env::temp_dir().join(format!("ie-prep-version-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        assert_eq!(pick_version(&paths).code, "BEEF");
        std::fs::create_dir_all(paths.game()).unwrap();
        std::fs::write(paths.game().join("ie2blizzard.pak"), b"p").unwrap();
        assert_eq!(pick_version(&paths).code, "BEBF"); // only Tempête de Glace is there
        std::fs::write(paths.game().join("ie2firestorm.pak"), b"p").unwrap();
        assert_eq!(pick_version(&paths).code, "BEEF");
        let mut conf = settings::load(&paths.data);
        conf.version = Some("BEBF".into());
        settings::save(&paths.data, &conf).unwrap();
        assert_eq!(pick_version(&paths).code, "BEBF");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Feu FR → Glace FR → Feu FR and Feu FR → Glace ES → Feu FR (no Spanish Fire): each choice
    /// is the version played at once and the one restored at the next start, never the other half.
    #[test]
    fn version_chosen_is_restored_exactly() {
        let d = std::env::temp_dir().join(format!("ie-prep-chosen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        std::fs::create_dir_all(paths.cartridge()).unwrap();
        let (fire_fr, ice_fr, ice_es) =
            (crate::cartridge::version_of("BEEF").unwrap(), crate::cartridge::version_of("BEBF").unwrap(), crate::cartridge::version_of("BEBS").unwrap());
        for v in [fire_fr, ice_fr, ice_es] {
            std::fs::write(cartridge_copy(&paths, v), b"x").unwrap();
        }
        let prev = game::version();
        for path in [["BEEF", "BEBF", "BEEF"], ["BEEF", "BEBS", "BEEF"], ["BEBS", "BEBF", "BEBS"]] {
            for code in path {
                choose_version(&paths, crate::cartridge::version_of(code).unwrap()).unwrap();
                assert_eq!(pick_version(&paths).code, code, "restored at the next start");
            }
        }
        // A saved version whose cartridge is gone falls back to one given, never to one missing.
        let mut conf = settings::load(&paths.data);
        conf.version = Some("BEES".into());
        settings::save(&paths.data, &conf).unwrap();
        assert_ne!(pick_version(&paths).code, "BEES");
        game::set_version(prev);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// The real preparation, from the cartridge to the ready game:
    /// IE_TEST_ROM=… IE_SDK_DIR=… IE_TEST_DIR=… cargo test --lib real_preparation -- --ignored
    #[test]
    #[ignore]
    fn real_preparation() {
        let rom = PathBuf::from(std::env::var("IE_TEST_ROM").expect("IE_TEST_ROM"));
        let d = PathBuf::from(std::env::var("IE_TEST_DIR").expect("IE_TEST_DIR"));
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let sdk = Sdk::open(sdk_dir(&paths)).expect("kit");
        let cancel = AtomicBool::new(false);
        let report = |s: Step| {
            if s.progress < 0.0 || s.step != "compile" || (s.progress * 100.0).fract() < 0.01 {
                eprintln!("{} {:.2} {}", s.step, s.progress, s.detail);
            }
        };
        prepare(&paths, &sdk, Some(&rom), None, &report, &cancel).unwrap();
        let sdk = sdk.for_version(game::version());
        assert_eq!(readiness(&paths, Some(&sdk)), Readiness::Ready);
        assert!(game_exe(&paths, &sdk).is_file());
        assert!(pak(&paths, game::version()).is_file());
    }

    #[test]
    fn values() {
        assert_eq!(value("url=a\ndir=llvm\n", "dir"), "llvm");
        assert_eq!(value("url=a", "size"), "");
        assert!(workers() >= 1);
        assert!(memory().unwrap() > 100 << 20);
        for (cores, gib, used) in [(4, 4, 4), (8, 4, 5), (8, 8, 8), (16, 8, 15), (2, 2, 1), (2, 1, 1), (32, 32, 32)] {
            assert_eq!(workers_for(cores, Some(gib << 30)), used, "{cores} cores, {gib} GiB");
        }
        assert_eq!(workers_for(6, None), 6);
    }

    /// A long program is stopped as soon as the player cancels, without waiting for its end.
    #[cfg(unix)]
    #[test]
    fn cancel_stops_a_running_program() {
        let cancel = AtomicBool::new(false);
        let t = std::time::Instant::now();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(150));
                cancel.store(true, Ordering::SeqCst);
            });
            assert!(matches!(run_or_cancel(&["sleep".into(), "20".into()], &cancel), Err(Stop::Cancelled)));
        });
        assert!(t.elapsed() < std::time::Duration::from_secs(5));
        // Already cancelled: nothing starts. Not cancelled: the program's own result.
        assert!(matches!(run_or_cancel(&["true".into()], &cancel), Err(Stop::Cancelled)));
        let go = AtomicBool::new(false);
        assert!(run_or_cancel(&["true".into()], &go).is_ok());
        assert!(matches!(run_or_cancel(&["sh".into(), "-c".into(), "echo oops >&2; exit 1".into()], &go), Err(Stop::Failed(out)) if out.contains("oops")));
        assert!(is_cancelled(&cancelled()));
        assert!(!is_cancelled(&String::from(fail("prepare.compileFailed"))));
    }

    /// Cancelled before anything was written: no cartridge copy, no data pack, an error that
    /// says so (the interface then shows nothing as failed).
    #[test]
    fn cancel_before_the_copy_writes_nothing() {
        let d = std::env::temp_dir().join(format!("ie-prep-cancel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        std::fs::create_dir_all(d.join("sdk")).unwrap();
        std::fs::write(d.join("sdk/version.txt"), "0.2.0\n").unwrap();
        let sdk = Sdk::open(d.join("sdk")).unwrap();
        let rom = d.join("given.nds");
        std::fs::write(&rom, vec![0u8; 4096]).unwrap();
        let cancel = AtomicBool::new(true);
        let steps = Mutex::new(Vec::new());
        let report = |s: Step| steps.lock().unwrap().push(s.step);
        let err = prepare(&paths, &sdk, Some(&rom), None, &report, &cancel).unwrap_err();
        assert!(is_cancelled(&err), "{err}");
        assert_eq!(*steps.lock().unwrap(), ["read"]);
        assert!(!paths.cartridge().exists());
        assert!(!paths.game().exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// After a cancel, a cartridge being added for the first time is taken away again (copy,
    /// data pack, pictures, half-written files, work folder); one given before is kept.
    #[test]
    fn cancel_takes_a_new_cartridge_away() {
        let d = std::env::temp_dir().join(format!("ie-prep-undo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let (new, kept) = (cartridge::version_of("BEBP").unwrap(), cartridge::version_of("BEEP").unwrap());
        std::fs::create_dir_all(paths.cartridge()).unwrap();
        std::fs::create_dir_all(paths.game()).unwrap();
        std::fs::create_dir_all(paths.local.join("build/obj")).unwrap();
        for v in [new, kept] {
            std::fs::write(cartridge_copy(&paths, v), b"x").unwrap();
            std::fs::write(cartridge_copy(&paths, v).with_extension("nds.tmp"), b"x").unwrap();
            std::fs::write(pak(&paths, v), b"p").unwrap();
            std::fs::write(pak(&paths, v).with_extension("pak.tmp"), b"p").unwrap();
            std::fs::create_dir_all(paths.art_of(v)).unwrap();
        }
        let current = game::version();
        undo(&paths, current, Some(Added { version: new, new: true }));
        assert!(!cartridge_copy(&paths, new).exists() && !pak(&paths, new).exists() && !paths.art_of(new).exists());
        assert!(!cartridge_copy(&paths, new).with_extension("nds.tmp").exists());
        assert!(!paths.local.join("build").exists());
        undo(&paths, current, Some(Added { version: kept, new: false }));
        assert!(cartridge_copy(&paths, kept).is_file() && pak(&paths, kept).is_file() && paths.art_of(kept).is_dir());
        assert!(!pak(&paths, kept).with_extension("pak.tmp").exists());
        assert_eq!(game::version().code, current.code);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A failure on a full disk says so, except a file that is no cartridge of ours; what was half written goes.
    #[test]
    fn a_full_disk_is_named() {
        use crate::error::code_of;
        let d = std::env::temp_dir().join(format!("ie-prep-full-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("data"), shots: d.join("shots"), local: d.join("local"), single: false };
        let v = cartridge::version_of("BEEP").unwrap();
        for dir in [paths.cartridge(), paths.game(), paths.local.join("build/obj")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(cartridge_copy(&paths, v), b"x").unwrap();
        std::fs::write(cartridge_copy(&paths, v).with_extension("nds.tmp"), b"x").unwrap();
        std::fs::write(pak(&paths, v).with_extension("pak.tmp"), b"p").unwrap();
        let code = |e: crate::error::Fail, full: bool| code_of(&failed_with(&paths, e.into(), full)).unwrap();
        assert_eq!(code(fail("prepare.compileFailed"), true), "prepare.diskFull");
        assert_eq!(code(fail("cartridge.copyDiskFull"), true), "prepare.diskFull");
        assert_eq!(code(fail("prepare.compileFailed"), false), "prepare.compileFailed");
        assert_eq!(code(fail("cartridge.notNds"), true), "cartridge.notNds");
        assert_eq!(code(fail("prepare.cancelled"), true), "prepare.cancelled");
        assert!(!paths.local.join("build").exists());
        assert!(cartridge_copy(&paths, v).is_file() && !cartridge_copy(&paths, v).with_extension("nds.tmp").exists());
        assert!(!pak(&paths, v).with_extension("pak.tmp").exists());
        assert!(!disk_full(&paths.local, 1) && !disk_full(&d.join("absent"), 1));
        assert!(!paths.local.join("room.tmp").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn toolchain_spec_refuses_empty_or_invalid_sha256() {
        let valid_sha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        // Missing or empty sha256 is refused.
        assert!(parse_toolchain_spec("dir=llvm-mingw\nurl=https://example.invalid/tc.zip\n").is_err());
        assert!(parse_toolchain_spec("dir=llvm-mingw\nurl=https://example.invalid/tc.zip\nsha256=\n").is_err());
        assert!(parse_toolchain_spec("dir=llvm-mingw\nurl=https://example.invalid/tc.zip\nsha256=   \n").is_err());
        // Short or non-hex sha256 is refused.
        assert!(parse_toolchain_spec("dir=llvm-mingw\nurl=https://example.invalid/tc.zip\nsha256=deadbeef\n").is_err());
        assert!(parse_toolchain_spec(&format!("dir=llvm-mingw\nurl=https://example.invalid/tc.zip\nsha256={}z\n", &valid_sha[..63])).is_err());
        // Unsafe dir or non-HTTPS url is refused.
        assert!(parse_toolchain_spec(&format!("dir=../escape\nurl=https://example.invalid/tc.zip\nsha256={valid_sha}\n")).is_err());
        assert!(parse_toolchain_spec(&format!("dir=llvm-mingw\nurl=http://example.invalid/tc.zip\nsha256={valid_sha}\n")).is_err());
        // Valid spec normalises uppercase SHA-256 to lowercase.
        let ok = parse_toolchain_spec(&format!("dir=llvm-mingw\nurl=https://example.invalid/tc.zip\nsha256={}\nsize=42\n", valid_sha.to_ascii_uppercase())).unwrap();
        assert_eq!(ok, ToolchainSpec { dir: "llvm-mingw".into(), url: "https://example.invalid/tc.zip".into(), sha256: valid_sha.into(), size: 42 });
    }

    #[test]
    fn link_args_include_runtime_system_libraries() {
        let cxx = Path::new("clang++");
        let out = Path::new("game/ie2.tmp");
        let rsp = Path::new("build/objects.rsp");
        let sdk = Path::new("kit");

        let win = link_args(cxx, out, rsp, sdk, true, LinkTarget::Windows);
        assert!(win.iter().any(|a| a == "-lshell32"));
        assert!(win.iter().any(|a| a == "-lws2_32"));
        assert!(win.iter().any(|a| a == "-lbcrypt"));
        assert!(win.iter().any(|a| a == "-Wl,--disable-dynamicbase"));
        assert!(win.iter().any(|a| a == "-Wl,--large-address-aware"));

        let lin = link_args(cxx, out, rsp, sdk, true, LinkTarget::Linux);
        assert!(lin.iter().any(|a| a == "-lSDL3"));
        assert!(lin.iter().any(|a| a == "-pthread"));
        assert!(lin.iter().any(|a| a == "-ldl"));
        assert!(lin.iter().any(|a| a == "-no-pie"));
        assert!(lin.iter().any(|a| a == "-Wl,-rpath,$ORIGIN"));

        let mac = link_args(cxx, out, rsp, sdk, true, LinkTarget::MacOs);
        assert!(mac.iter().any(|a| a == "-lSDL3"));
        assert!(mac.iter().any(|a| a == "-pthread"));
        assert!(mac.iter().any(|a| a == "-Wl,-rpath,@executable_path"));
        assert!(!mac.iter().any(|a| a == "-no-pie"));
    }

    #[test]
    fn copy_replace_swaps_atomically_and_cleans_up() {
        let dir = std::env::temp_dir().join(format!("ie-copy-replace-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let src = dir.join("src.dylib");
        let dst = dir.join("libSDL3.0.dylib");
        std::fs::write(&src, b"new-lib").unwrap();
        std::fs::write(&dst, b"old-lib").unwrap();

        #[cfg(unix)]
        let old_ino = {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let mut perms = std::fs::metadata(&src).unwrap().permissions();
            perms.set_mode(0o755);
            std::fs::set_permissions(&src, perms).unwrap();
            std::fs::metadata(&dst).unwrap().ino()
        };

        copy_replace(&src, &dst).unwrap();
        assert_eq!(std::fs::read(&dst).unwrap(), b"new-lib");
        #[cfg(unix)]
        {
            use std::os::unix::fs::{MetadataExt, PermissionsExt};
            let meta = std::fs::metadata(&dst).unwrap();
            assert_ne!(meta.ino(), old_ino, "must replace directory entry with a fresh inode");
            assert_eq!(meta.permissions().mode() & 0o777, 0o755);
        }

        // Missing source fails and leaves existing destination intact with no leftover temp file.
        #[cfg(unix)]
        let after_ok_ino = {
            use std::os::unix::fs::MetadataExt;
            std::fs::metadata(&dst).unwrap().ino()
        };
        let missing = dir.join("does-not-exist.dylib");
        assert!(copy_replace(&missing, &dst).is_err());
        assert_eq!(std::fs::read(&dst).unwrap(), b"new-lib");
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            assert_eq!(std::fs::metadata(&dst).unwrap().ino(), after_ok_ino);
        }

        // Directory target fails rename and cleans up temp file.
        let target_dir = dir.join("dir-target");
        std::fs::create_dir(&target_dir).unwrap();
        assert!(copy_replace(&src, &target_dir).is_err());
        assert!(target_dir.is_dir());

        // Replacing a symlink replaces the symlink itself without mutating its target.
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let real_target = dir.join("real-target.dylib");
            let link_dst = dir.join("libSDL3.dylib");
            std::fs::write(&real_target, b"keep-me").unwrap();
            let target_ino = std::fs::metadata(&real_target).unwrap().ino();
            std::os::unix::fs::symlink(&real_target, &link_dst).unwrap();

            copy_replace(&src, &link_dst).unwrap();
            assert!(!std::fs::symlink_metadata(&link_dst).unwrap().file_type().is_symlink());
            assert_eq!(std::fs::read(&link_dst).unwrap(), b"new-lib");
            assert_eq!(std::fs::read(&real_target).unwrap(), b"keep-me");
            assert_eq!(std::fs::metadata(&real_target).unwrap().ino(), target_ino);
        }

        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "leftover temp files: {leftovers:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_sdl3_libs_skips_non_files() {
        let dir = std::env::temp_dir().join(format!("ie-copy-sdl3-libs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let src = dir.join("sdl3/lib");
        let dst = dir.join("game");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();

        std::fs::write(src.join("libSDL3.so.0"), b"new-so").unwrap();
        std::fs::write(src.join("libSDL3.0.dylib"), b"new-dylib").unwrap();
        std::fs::write(src.join("unrelated.so"), b"skip").unwrap();
        std::fs::create_dir(src.join("libSDL3.so.dir")).unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("libSDL3.0.dylib", src.join("libSDL3.dylib")).unwrap();
            std::os::unix::fs::symlink("missing.dylib", src.join("libSDL3.broken.dylib")).unwrap();
        }

        copy_sdl3_libs(&src, &dst).unwrap();

        assert_eq!(std::fs::read(dst.join("libSDL3.so.0")).unwrap(), b"new-so");
        assert_eq!(std::fs::read(dst.join("libSDL3.0.dylib")).unwrap(), b"new-dylib");
        assert!(!dst.join("unrelated.so").exists());
        assert!(!dst.join("libSDL3.so.dir").exists());
        #[cfg(unix)]
        {
            assert_eq!(std::fs::read(dst.join("libSDL3.dylib")).unwrap(), b"new-dylib");
            assert!(!dst.join("libSDL3.broken.dylib").exists());
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
