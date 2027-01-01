//! Linux without a C++ compiler (the Steam Deck, whose system has none and is read-only; most systems fresh from their
//! installer): the preparation downloads one once, as on Windows, and the player types nothing. It is Zig's: one archive of
//! 57 MB with clang, the C and C++ libraries and their headers, which needs nothing of the system. Pinned here by its
//! SHA-256, put in `<local>/tools/`, never outside the launcher's folder.
//!
//! A compiler of the system that works is always used first, and the `CXX` and `CC` of a player who chose theirs are kept.
//! prepare.rs and prepare_3ds.rs read these two variables: the downloaded compiler is given through them.

use crate::error::fail;
use crate::prepare::{self, go_on, run, run_or_cancel, s, step, Report, Stop};
use crate::updates::{self, Asset};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// The archive (https://ziglang.org/download/), its name being its folder's. Another version: another name and another sum.
const NAME: &str = "zig-x86_64-linux-0.17.1";
const SHA256: &str = "3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a";
const SIZE: u64 = 57_411_036;
/// Where it comes from: ziglang.org asks programs to take it from its mirrors first. Whoever gives it, the sum decides.
const MIRRORS: &str = "https://ziglang.org/download/community-mirrors.txt";
const OFFICIAL: &str = "https://ziglang.org/download/0.17.1";
/// Mirrors tried before ziglang.org.
const TRIES: usize = 2;

/// Targets never used here: 120 MB of the 412.
const LEFT_OUT: &[&str] = &["doc", "lib/libc/darwin", "lib/libc/mingw", "lib/libc/wasi", "lib/libc/musl", "lib/libc/freebsd", "lib/libc/netbsd", "lib/libc/openbsd", "lib/libtsan"];

fn dir(tools: &Path) -> PathBuf {
    tools.join(NAME)
}

/// The two commands given as `CXX` and `CC`. The oldest system the launcher itself runs on (glibc 2.35), any x86-64
/// processor, and without what Zig adds and g++ does not: checks of undefined behaviour in programs not optimised, and
/// `__DATE__` refused. `cache` keeps the C++ library, built once (40 s); `work`, a copy of each object made, is not kept.
fn commands(dir: &Path) -> [(&'static str, PathBuf, String); 2] {
    [("CXX", "c++"), ("CC", "cc")].map(|(var, kind)| {
        let text = format!(
            "#!/bin/sh\nhere=$(dirname \"$(readlink -f \"$0\")\")\nexport ZIG_GLOBAL_CACHE_DIR=\"$here/cache\" ZIG_LOCAL_CACHE_DIR=\"$here/work\"\n\
             exec \"$here/zig\" {kind} -target x86_64-linux-gnu.2.35 -fno-sanitize=undefined -Wno-date-time \"$@\"\n"
        );
        (var, dir.join(format!("ie-{kind}")), text)
    })
}

/// Whole: the commands are written last.
fn installed(tools: &Path) -> bool {
    commands(&dir(tools)).iter().all(|(_, path, _)| path.is_file())
}

/// Gives the downloaded compiler to the preparation, if there is one and the player chose none. At the start of the launcher
/// too: the name of the compiler says whether a game is prepared with the present one.
pub fn use_installed(paths: &crate::paths::Paths) {
    give(&paths.local.join("tools"));
}

fn give(tools: &Path) {
    if installed(tools) && !chosen(tools) {
        for (var, path, _) in commands(&dir(tools)) {
            std::env::set_var(var, path);
        }
    }
}

/// The player named their compiler: not the ones `give` names.
fn chosen(tools: &Path) -> bool {
    commands(&dir(tools)).iter().any(|(var, path, _)| std::env::var_os(var).is_some_and(|v| Path::new(&v) != path))
}

/// The system's compilers make a program: SteamOS can have `gcc` without the headers, and a system `cc` without `c++`.
fn system_works(work: &Path) -> bool {
    if std::fs::create_dir_all(work).is_err() {
        return false;
    }
    let works = [("c++", "cpp", "#include <filesystem>\n#include <string>\nint main() { return std::string(\"a\").size() - 1; }\n", "-std=c++20"),
        ("cc", "c", "#include <stdio.h>\n#include <math.h>\nint main(void) { return 0; }\n", "-O1")]
        .iter()
        .all(|(cmd, ext, text, flag)| {
            let (source, out) = (work.join(format!("try.{ext}")), work.join("try"));
            std::fs::write(&source, text).is_ok() && run(&[cmd.to_string(), flag.to_string(), s(&source), "-o".into(), s(&out)]).is_ok()
        });
    let _ = std::fs::remove_dir_all(work);
    works
}

/// What the compiler left of a preparation, taken away at its end, whatever that is (object_cache.rs has its own copies).
pub struct Work(PathBuf);

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Before a preparation: a compiler there is, the system's or the one downloaded now. Keep the answer until its end.
pub fn ensure(paths: &crate::paths::Paths, report: Report, cancel: &AtomicBool) -> Result<Work, String> {
    let tools = paths.local.join("tools");
    let work = Work(dir(&tools).join("work"));
    if chosen(&tools) {
        return Ok(work);
    }
    if !installed(&tools) {
        if system_works(&tools.join("try")) {
            return Ok(work);
        }
        prepare::log(paths, &format!("[compiler] none that works on this system: {NAME} is downloaded"));
        install(&tools, report, cancel).inspect_err(|e| prepare::log(paths, &format!("[compiler] {e}")))?;
    }
    give(&tools);
    Ok(work)
}

/// The addresses to try, in order: `list` is the mirrors' (one a line), `from` where to begin in it, so that all the players
/// do not ask the same one.
fn addresses(list: &str, from: usize) -> Vec<String> {
    let mirrors: Vec<&str> = list.lines().map(str::trim).filter(|l| l.starts_with("https://") && !l.contains(char::is_whitespace)).collect();
    let mut out: Vec<String> = (0..mirrors.len().min(TRIES)).map(|i| mirrors[(from + i) % mirrors.len()].trim_end_matches('/').to_string()).collect();
    out.push(OFFICIAL.into());
    out.into_iter().map(|a| format!("{a}/{NAME}.tar.xz")).collect()
}

fn mirrors() -> String {
    let get = || updates::client().ok()?.get(MIRRORS).timeout(std::time::Duration::from_secs(10)).send().ok()?.error_for_status().ok()?.text().ok();
    get().unwrap_or_default()
}

fn install(tools: &Path, report: Report, cancel: &AtomicBool) -> Result<(), String> {
    std::fs::create_dir_all(tools).map_err(|e| crate::error::create_failed(tools, e))?;
    let archive = tools.join(format!("{NAME}.tar.xz"));
    let right = |p: &Path| updates::sha256_file(p).is_ok_and(|h| h == SHA256);
    if !right(&archive) {
        step(report, "download", 0.0);
        let from = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
        let mut error = String::new();
        let mut got = false;
        for url in addresses(&mirrors(), from) {
            go_on(cancel)?;
            let asset = Asset { name: format!("{NAME}.tar.xz"), size: SIZE, browser_download_url: url };
            let result = updates::download_until(&asset, &archive, &mut |p| step(report, "download", p), cancel);
            go_on(cancel)?;
            match result {
                Ok(()) => {
                    step(report, "verifyDownload", -1.0);
                    got = right(&archive);
                    if got {
                        break;
                    }
                    let _ = std::fs::remove_file(&archive);
                    error = fail("prepare.compilerDamaged").into();
                }
                Err(e) => error = fail("prepare.compilerDownloadFailed").detail(e).into(),
            }
        }
        if !got {
            return Err(error);
        }
    }
    go_on(cancel)?;
    step(report, "installCompiler", -1.0);
    unpack(&archive, tools, cancel)?;
    let _ = std::fs::remove_file(&archive);
    Ok(())
}

/// Unpacked beside, then put in its place: one cut short (the PC turned off, the disk full) never looks whole.
fn unpack(archive: &Path, tools: &Path, cancel: &AtomicBool) -> Result<(), String> {
    let fresh = tools.join("new");
    let _ = std::fs::remove_dir_all(&fresh);
    std::fs::create_dir_all(&fresh).map_err(|e| crate::error::create_failed(&fresh, e))?;
    let result = (|| {
        let mut args: Vec<String> = vec!["tar".into()];
        args.extend(LEFT_OUT.iter().map(|d| format!("--exclude={NAME}/{d}")));
        args.extend(["-xJf".into(), s(archive), "-C".into(), s(&fresh)]);
        run_or_cancel(&args, cancel).map_err(|e| match e {
            Stop::Cancelled => prepare::cancelled(),
            Stop::Failed(out) => fail("prepare.compilerExtractFailed").detail(out.trim()).into(),
        })?;
        let (from, to) = (fresh.join(NAME), dir(tools));
        for (_, path, text) in commands(&from) {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(&path, text).and_then(|()| std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))).map_err(|e| crate::error::write_failed(&path, e))?;
        }
        if run(&[s(&from.join("ie-c++")), "--version".into()]).is_err() {
            return Err(fail("prepare.compilerIncomplete").into());
        }
        let _ = std::fs::remove_dir_all(&to);
        std::fs::rename(&from, &to).map_err(|e| crate::error::write_failed(&to, e))
    })();
    let _ = std::fs::remove_dir_all(&fresh);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_first_then_the_official_site() {
        let a = addresses("https://a.example/zig/\nhttp://plain.example\n\nhttps://b.example\nnot an address\nhttps://c.example\n", 4);
        assert_eq!(a, [format!("https://b.example/{NAME}.tar.xz"), format!("https://c.example/{NAME}.tar.xz"), format!("{OFFICIAL}/{NAME}.tar.xz")]);
        assert_eq!(addresses("<html>", 7), [format!("{OFFICIAL}/{NAME}.tar.xz")]);
    }

    /// A folder cut short is not taken for a compiler; the commands carry what g++ would do by itself.
    #[test]
    fn whole_only_with_both_commands() {
        let tools = std::env::temp_dir().join(format!("ie-compiler-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tools);
        std::fs::create_dir_all(dir(&tools)).unwrap();
        for (_, path, text) in commands(&dir(&tools)) {
            assert!(!installed(&tools));
            assert!(text.contains("-fno-sanitize=undefined") && text.contains("x86_64-linux-gnu.2.35"));
            std::fs::write(path, text).unwrap();
        }
        assert!(installed(&tools));
        std::fs::remove_dir_all(&tools).unwrap();
    }

    /// The real archive, from IE_ZIG (a .tar.xz) or the network: a C++ program made with no compiler in PATH.
    #[test]
    #[ignore]
    fn real_compiler() {
        let tools = PathBuf::from(std::env::var("IE_TEST_DIR").expect("IE_TEST_DIR"));
        let steps = std::sync::Mutex::new(Vec::new());
        let report = |x: prepare::Step| {
            let mut l = steps.lock().unwrap();
            if l.last() != Some(&x.step) { l.push(x.step) }
        };
        install(&tools, &report, &AtomicBool::new(false)).unwrap();
        assert_eq!(*steps.lock().unwrap(), ["download", "verifyDownload", "installCompiler"]);
        assert!(installed(&tools));
        let source = tools.join("t.cpp");
        std::fs::write(&source, "#include <iostream>\nint main() { try { throw 3; } catch (int i) { std::cout << i; } }\n").unwrap();
        run(&[s(&dir(&tools).join("ie-c++")), "-std=c++20".into(), s(&source), "-o".into(), s(&tools.join("t"))]).unwrap();
        assert_eq!(std::process::Command::new(tools.join("t")).output().unwrap().stdout, b"3");
    }
}
