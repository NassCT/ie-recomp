//! Préparer le jeu chez le joueur (feuille de route 2.3.e-6, fiche de décision 0005), sans le
//! launcher C++ : cartouche → paquet de données et modules de code (une fois), puis modules →
//! `ntr-recomp` → C++ → exécutable (à nouveau après chaque mise à jour du kit).
//!
//! Le kit (`sdk/`, à côté du launcher) apporte `dsd`, `ntr-recomp`, le runtime en C++, et sur
//! Windows le compilateur à télécharger (`toolchain.txt`, vérifié par SHA-256). Tout ce qui est
//! fabriqué va dans le dossier local du joueur (`%LOCALAPPDATA%\IE Recomp`) :
//!
//! ```text
//! cartridge/ie2.nds         la copie de la cartouche
//! modules/                  le code extrait par dsd (arm9, arm9_overlays) et « ok »
//! game/                     ie2(.exe), ie2.pak, SDL3, achievements/ : le jeu prêt
//! tools/                    le compilateur (Windows)
//! build/                    le travail en cours (effacé à la fin)
//! game.version              le kit et le compilateur qui ont fabriqué game/
//! ```

use crate::{cartridge, paths::Paths};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

const EXE: &str = if cfg!(windows) { ".exe" } else { "" };
/// Le kit et le compilateur qui ont fabriqué le jeu (dans le dossier local).
const STAMP: &str = "game.version";

/// Le kit : `IE_SDK_DIR` (développement), sinon `sdk/` à côté du launcher s'il y en a un, sinon
/// celui que le launcher a téléchargé (`kit/` du dossier local, updates.rs).
pub fn sdk_dir(paths: &Paths) -> PathBuf {
    if let Some(d) = std::env::var_os("IE_SDK_DIR") {
        return PathBuf::from(d);
    }
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("sdk")));
    match beside {
        Some(d) if d.join("version.txt").is_file() => d,
        _ => crate::updates::kit_dir(paths),
    }
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// « clé=valeur » d'un fichier du kit (`toolchain.txt`, `game.txt`).
fn value(text: &str, key: &str) -> String {
    text.lines().find_map(|l| l.strip_prefix(&format!("{key}="))).map(|v| v.trim().to_string()).unwrap_or_default()
}

pub struct Sdk {
    pub dir: PathBuf,
    pub version: String,
    /// Le jeu du kit (`ie2fr`) et le nom de ses fichiers (`ie2`).
    pub game: String,
    pub stem: String,
}

impl Sdk {
    pub fn open(dir: PathBuf) -> Option<Sdk> {
        let version = read(&dir.join("version.txt"));
        if version.is_empty() {
            return None;
        }
        let g = read(&dir.join("game.txt"));
        let game = Some(value(&g, "game")).filter(|s| !s.is_empty()).unwrap_or_else(|| "ie2fr".into());
        let stem = Some(value(&g, "stem")).filter(|s| !s.is_empty()).unwrap_or_else(|| "ie2".into());
        Some(Sdk { dir, version, game, stem })
    }
}

/// Le compilateur : llvm-mingw dans `tools/` sur Windows, celui du système ailleurs.
struct Toolchain {
    dir: String,
    cxx: PathBuf,
}

fn toolchain(paths: &Paths, sdk: &Sdk) -> Toolchain {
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

pub fn game_exe(paths: &Paths, sdk: &Sdk) -> PathBuf {
    paths.game().join(format!("{}{EXE}", sdk.stem))
}

#[derive(Debug, Serialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum Readiness {
    /// Pas de kit à côté du launcher (paquet incomplet).
    NoSdk,
    /// Il faut la cartouche (premier lancement, ou copie disparue).
    NeedsCartridge,
    /// La cartouche est là ; le jeu est à (re)fabriquer (premier lancement, mise à jour du kit).
    NeedsBuild,
    Ready,
}

pub fn readiness(paths: &Paths, sdk: Option<&Sdk>) -> Readiness {
    let Some(sdk) = sdk else { return Readiness::NoSdk };
    let pak = paths.game().join(format!("{}.pak", sdk.stem));
    let has_data = pak.is_file() && paths.local.join("modules").join("ok").is_file();
    if !has_data && !paths.cartridge().join(cartridge::FILE).is_file() {
        return Readiness::NeedsCartridge;
    }
    if !has_data || !game_exe(paths, sdk).is_file() || read(&paths.local.join(STAMP)) != stamp(paths, sdk) {
        return Readiness::NeedsBuild;
    }
    Readiness::Ready
}

/// Où en est la préparation, pour l'écran : une étape (traduite par l'interface) et sa
/// progression de 0 à 1 (négative : on ne sait pas).
#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub step: &'static str,
    pub progress: f64,
    /// Un détail : le nombre de fichiers et de cœurs pendant la compilation.
    pub detail: String,
}

pub type Report<'a> = &'a (dyn Fn(Step) + Sync);

fn step(report: Report, step: &'static str, progress: f64) {
    report(Step { step, progress, detail: String::new() });
}

/// Lance un programme ; sa sortie (stdout et stderr) en cas d'échec.
fn run(args: &[String]) -> Result<(), String> {
    let mut cmd = std::process::Command::new(&args[0]);
    cmd.args(&args[1..]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW : pas de console qui clignote
    }
    let out = cmd.output().map_err(|e| format!("impossible de lancer {} : {e}", args[0]))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
    }
}

fn s(p: &Path) -> String {
    p.display().to_string()
}

fn log(paths: &Paths, text: &str) {
    let dir = paths.data.join("logs");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("preparation.log")) {
        use std::io::Write;
        let _ = writeln!(f, "{text}");
    }
}

/// Cartouche → copie, paquet de données, modules de code.
fn import_cartridge(paths: &Paths, sdk: &Sdk, from: &Path, report: Report) -> Result<(), String> {
    step(report, "read", -1.0);
    let rom = std::fs::read(from).map_err(|e| format!("lecture de la cartouche impossible : {e}"))?;
    let checked = cartridge::check(&rom, &mut |p| step(report, "verify", p))?;
    step(report, "copy", -1.0);
    let copy = cartridge::copy_in(&paths.cartridge(), from, &rom)?;
    let pak = paths.game().join(format!("{}.pak", sdk.stem));
    cartridge::write_pak(&rom, &checked.sha1, &pak, &mut |p| step(report, "pack", p))?;
    drop(rom);

    step(report, "extract", -1.0);
    let extract = paths.local.join("build").join("extract");
    let _ = std::fs::remove_dir_all(&extract);
    let dsd = sdk.dir.join("bin").join(format!("dsd{EXE}"));
    run(&[s(&dsd), "rom".into(), "extract".into(), "--rom".into(), s(&copy), "--output-path".into(), s(&extract)]).map_err(|out| {
        log(paths, &format!("[dsd] {out}"));
        "l'extraction du code (dsd) a échoué : détails dans logs/preparation.log".to_string()
    })?;
    let modules = paths.local.join("modules");
    let _ = std::fs::remove_dir_all(&modules);
    std::fs::create_dir_all(&modules).map_err(|e| e.to_string())?;
    for part in ["arm9", "arm9_overlays"] {
        std::fs::rename(extract.join(part), modules.join(part)).map_err(|e| format!("écriture de {} impossible : {e}", modules.display()))?;
    }
    let _ = std::fs::remove_dir_all(&extract); // le reste est déjà dans le paquet
    std::fs::write(modules.join("ok"), format!("{}\n", sdk.version)).map_err(|e| e.to_string())
}

/// Windows : télécharge une fois le compilateur fixé dans `toolchain.txt` et vérifie son SHA-256.
#[cfg(windows)]
fn ensure_toolchain(paths: &Paths, sdk: &Sdk, report: Report) -> Result<(), String> {
    let tc = toolchain(paths, sdk);
    if tc.cxx.is_file() {
        return Ok(());
    }
    let spec = read(&sdk.dir.join("toolchain.txt"));
    let (url, sha256) = (value(&spec, "url"), value(&spec, "sha256"));
    let size: u64 = value(&spec, "size").parse().unwrap_or(0);
    let tools = paths.local.join("tools");
    std::fs::create_dir_all(&tools).map_err(|e| e.to_string())?;
    let zip = tools.join("download.zip");
    let sum = |p: &Path| -> String {
        use sha2::Digest;
        std::fs::File::open(p)
            .ok()
            .and_then(|mut f| {
                let mut h = sha2::Sha256::new();
                std::io::copy(&mut f, &mut h).ok()?;
                Some(format!("{:x}", h.finalize()))
            })
            .unwrap_or_default()
    };
    if sum(&zip) != sha256 {
        step(report, "download", 0.0);
        let done = AtomicBool::new(false);
        let result = std::thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(250));
                    if let (Ok(m), true) = (zip.metadata(), size > 0) {
                        step(report, "download", m.len() as f64 / size as f64);
                    }
                }
            });
            let r = run(&["curl.exe".into(), "-L".into(), "--fail".into(), "--silent".into(), "--show-error".into(), "--retry".into(), "3".into(), "-o".into(), s(&zip), url.clone()]);
            done.store(true, Ordering::SeqCst);
            r
        });
        result.map_err(|out| format!("le téléchargement du compilateur a échoué ({}). Vérifie la connexion, puis réessaie.", out.trim()))?;
        step(report, "verifyDownload", -1.0);
        if sum(&zip) != sha256 {
            let _ = std::fs::remove_file(&zip);
            return Err("le compilateur téléchargé est abîmé (SHA-256 différent) : réessaie".into());
        }
    }
    step(report, "installCompiler", -1.0);
    // Seulement la cible x86-64 : les trois autres (≈ 210 Mo) ne servent jamais.
    run(&["tar.exe".into(), "-xf".into(), s(&zip), "-C".into(), s(&tools), "--exclude".into(), "*/armv7-w64-mingw32/*".into(),
        "--exclude".into(), "*/i686-w64-mingw32/*".into(), "--exclude".into(), "*/aarch64-w64-mingw32/*".into()])
        .map_err(|out| format!("impossible d'extraire le compilateur : {}", out.trim()))?;
    let _ = std::fs::remove_file(&zip);
    if toolchain(paths, sdk).cxx.is_file() { Ok(()) } else { Err("le compilateur extrait est incomplet".into()) }
}

/// Les cœurs utilisés : 80 % (au moins un), pour que le PC reste utilisable pendant la compilation.
pub fn workers() -> usize {
    (std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2) * 4 / 5).max(1)
}

fn cpp_files(dir: &Path) -> Vec<PathBuf> {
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

/// Modules → C++ → exécutable, dans `game/`.
fn build(paths: &Paths, sdk: &Sdk, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    let tc = toolchain(paths, sdk);
    let work = paths.local.join("build");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(work.join("obj")).map_err(|e| e.to_string())?;

    // Le manifeste nomme les modules {modules}/… : ils ne sont que sur ce PC.
    let modules = s(&paths.local.join("modules")).replace('\\', "/");
    let manifest = std::fs::read_to_string(sdk.dir.join("manifest.tsv")).map_err(|e| format!("kit incomplet (manifest.tsv) : {e}"))?;
    std::fs::write(work.join("manifest.tsv"), manifest.replace("{modules}", &modules)).map_err(|e| e.to_string())?;
    step(report, "recompile", -1.0);
    let recomp = sdk.dir.join("bin").join(format!("ntr-recomp{EXE}"));
    run(&[s(&recomp), s(&work.join("manifest.tsv")), s(&work.join("gen"))]).map_err(|out| {
        log(paths, &format!("[ntr-recomp] {out}"));
        "la recompilation a échoué : détails dans logs/preparation.log".to_string()
    })?;

    // Les savestates restaurent des piles d'une autre partie : pas de canaris (ils changent à
    // chaque lancement) et, à l'édition des liens, une adresse fixe. Comme game/CMakeLists.txt.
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
    let mut jobs: Vec<(Vec<String>, PathBuf)> = Vec::new();
    let mut objects: Vec<PathBuf> = Vec::new();
    let mut add = |source: PathBuf, name: String, flags: &[String]| {
        let obj = work.join("obj").join(format!("{name}.o"));
        let mut args = common.clone();
        args.extend_from_slice(flags);
        args.extend(["-c".into(), s(&source), "-o".into(), s(&obj)]);
        jobs.push((args, source));
        objects.push(obj);
    };
    // Le code généré d'abord : c'est l'essentiel du travail, les cœurs restent occupés jusqu'au bout.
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

    let total = jobs.len();
    let threads = workers();
    report(Step { step: "compile", progress: 0.0, detail: format!("{total}|{threads}") });
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let failure: Mutex<Option<String>> = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= total || cancel.load(Ordering::SeqCst) || failure.lock().unwrap().is_some() {
                    return;
                }
                if let Err(out) = run(&jobs[i].0) {
                    failure.lock().unwrap().get_or_insert(format!("{}:\n{out}", jobs[i].1.display()));
                    return;
                }
                let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                report(Step { step: "compile", progress: n as f64 / total as f64, detail: format!("{total}|{threads}") });
            });
        }
    });
    if cancel.load(Ordering::SeqCst) {
        return Err("préparation annulée".into());
    }
    if let Some(f) = failure.into_inner().unwrap() {
        log(paths, &format!("[compile] {f}"));
        return Err("la compilation a échoué : détails dans logs/preparation.log".into());
    }

    step(report, "link", -1.0);
    let game = paths.game();
    std::fs::create_dir_all(&game).map_err(|e| e.to_string())?;
    if cfg!(windows) {
        // L'icône (game/icon.rc) ; sans windres, le jeu n'a simplement pas d'icône.
        let windres = tc.cxx.with_file_name(format!("x86_64-w64-mingw32-windres{EXE}"));
        let icon = work.join("obj").join("icon.o");
        if run(&[s(&windres), s(&sdk.dir.join("game").join("icon.rc")), "-O".into(), "coff".into(), "-o".into(), s(&icon)]).is_ok() {
            objects.push(icon);
        }
    }
    // Le fichier de réponse : des barres obliques, il lit les barres inverses comme des échappements.
    let rsp: String = objects.iter().map(|o| format!("\"{}\"\n", s(o).replace('\\', "/"))).collect();
    std::fs::write(work.join("objects.rsp"), rsp).map_err(|e| e.to_string())?;
    let target = game_exe(paths, sdk);
    let tmp = target.with_extension("tmp");
    let mut link = vec![s(&tc.cxx), "-o".into(), s(&tmp), format!("@{}", s(&work.join("objects.rsp")))];
    if cfg!(windows) {
        link.extend(["-static".into(), s(&sdk.dir.join("sdl3/lib/libSDL3.dll.a")), "-lshell32".into(), "-Wl,--disable-dynamicbase".into(), "-Wl,--large-address-aware".into()]);
    } else {
        if own_sdl {
            link.extend([format!("-L{}", s(&sdk.dir.join("sdl3/lib"))), "-Wl,-rpath,$ORIGIN".into()]);
        }
        link.extend(["-lSDL3".into(), "-pthread".into(), "-no-pie".into()]);
    }
    run(&link).map_err(|out| {
        log(paths, &format!("[link] {out}"));
        "l'édition des liens a échoué : détails dans logs/preparation.log".to_string()
    })?;
    let _ = std::fs::remove_file(&target);
    std::fs::rename(&tmp, &target).map_err(|e| format!("impossible de remplacer le jeu (est-il ouvert ?) : {e}"))?;

    // À côté du jeu : SDL3 et les définitions des succès, dans le kit (ou, pour un ancien
    // paquet, à côté de sdk/).
    let parent = sdk.dir.parent().map(Path::to_path_buf).unwrap_or_default();
    let find = |name: &str| [sdk.dir.join(name), parent.join(name)].into_iter().find(|p| p.exists());
    if let Some(dll) = find("SDL3.dll") {
        let _ = std::fs::copy(dll, game.join("SDL3.dll"));
    }
    if own_sdl && !cfg!(windows) {
        for e in std::fs::read_dir(sdk.dir.join("sdl3/lib")).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with("libSDL3.so") {
                let _ = std::fs::copy(e.path(), game.join(e.file_name()));
            }
        }
    }
    if let Some(ach) = find("achievements").filter(|p| p.is_dir()) {
        let _ = std::fs::remove_dir_all(game.join("achievements"));
        let _ = copy_dir(&ach, &game.join("achievements"));
    }
    std::fs::write(paths.local.join(STAMP), format!("{}\n", stamp(paths, sdk))).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

/// Tout ce qu'il faut pour que le jeu soit prêt. `cartridge` : la cartouche que le joueur vient
/// de donner (sinon la copie déjà faite, si les modules manquent).
pub fn prepare(paths: &Paths, sdk: &Sdk, cartridge: Option<&Path>, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    let started = std::time::Instant::now();
    log(paths, &format!("--- préparation, kit {}", sdk.version));
    let copy = paths.cartridge().join(cartridge::FILE);
    let has_data = paths.game().join(format!("{}.pak", sdk.stem)).is_file() && paths.local.join("modules/ok").is_file();
    if let Some(from) = cartridge {
        import_cartridge(paths, sdk, from, report)?;
    } else if !has_data {
        if !copy.is_file() {
            return Err("la cartouche est introuvable : dépose-la de nouveau".into());
        }
        import_cartridge(paths, sdk, &copy, report)?;
    }
    #[cfg(windows)]
    ensure_toolchain(paths, sdk, report)?;
    if readiness(paths, Some(sdk)) != Readiness::Ready {
        build(paths, sdk, report, cancel)?;
    }
    log(paths, &format!("--- prêt en {:.0} s", started.elapsed().as_secs_f64()));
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
        assert_eq!((sdk.game.as_str(), sdk.stem.as_str()), ("ie2fr", "ie2"));
        assert_eq!(readiness(&paths, Some(&sdk)), Readiness::NeedsCartridge);
        std::fs::create_dir_all(paths.cartridge()).unwrap();
        std::fs::write(paths.cartridge().join(cartridge::FILE), b"x").unwrap();
        assert_eq!(readiness(&paths, Some(&sdk)), Readiness::NeedsBuild);
        // Jeu fabriqué avec ce kit : prêt ; un autre kit (mise à jour) : à refaire.
        std::fs::create_dir_all(paths.game()).unwrap();
        std::fs::create_dir_all(paths.local.join("modules")).unwrap();
        std::fs::write(paths.local.join("modules/ok"), "0.2.0").unwrap();
        std::fs::write(paths.game().join("ie2.pak"), b"p").unwrap();
        std::fs::write(game_exe(&paths, &sdk), b"e").unwrap();
        std::fs::write(paths.local.join(STAMP), stamp(&paths, &sdk)).unwrap();
        assert_eq!(readiness(&paths, Some(&sdk)), Readiness::Ready);
        std::fs::write(d.join("sdk/version.txt"), "0.3.0\n").unwrap();
        assert_eq!(readiness(&paths, Sdk::open(d.join("sdk")).as_ref()), Readiness::NeedsBuild);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// La vraie préparation, de la cartouche au jeu prêt :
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
        prepare(&paths, &sdk, Some(&rom), &report, &cancel).unwrap();
        assert_eq!(readiness(&paths, Some(&sdk)), Readiness::Ready);
        assert!(game_exe(&paths, &sdk).is_file());
    }

    #[test]
    fn values() {
        assert_eq!(value("url=a\ndir=llvm\n", "dir"), "llvm");
        assert_eq!(value("url=a", "size"), "");
        assert!(workers() >= 1);
    }
}
