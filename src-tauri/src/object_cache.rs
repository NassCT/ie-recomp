//! The compiled files of a game, kept from one preparation to the next (`<local>/objects/<game>/`).
//!
//! A new version of the launcher brings a new kit, and the game was compiled whole again, though
//! most of it, the cartridge's own code, comes out the same. A kept file is taken again only when
//! the compiler, its options and the whole text it would compile (every `#include` in it, every
//! macro replaced) are the same to the byte, but for the functions it declares and never names
//! again. Anything else, or any doubt, compiles the file.
//!
//! A preparation cut short goes on from what it had compiled. Once a game is ready, what that
//! preparation did not use goes. Keeping a file is never needed: a full disk, a folder that cannot
//! be written or a damaged file only cost the time of compiling.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use sha2::{Digest, Sha256};

use crate::prepare::{run_or_cancel, s, Stop};

const FORMAT: &str = "ie-objects-2";
/// A SHA-256 in hexadecimal, and the line's end: what each kept file begins with (that of the rest).
const HEAD: usize = 65;
/// Nothing is kept when less than this is free: the preparation needs the room itself.
const ROOM: u64 = 512 << 20;
/// What a game's folder may hold (a game is some 50 MiB). Preparations that never end, each with
/// another kit, would only add to it: past this, it starts empty again.
const MOST: u64 = 256 << 20;

pub(crate) struct ObjectCache {
    dir: PathBuf,
    compiler: String,
    used: Mutex<HashSet<String>>,
    taken: AtomicUsize,
}

impl ObjectCache {
    /// The kept files of `name`, compiled by `cc`. None when the compiler does not say what it is.
    pub(crate) fn open(local: &Path, name: &str, cc: &Path) -> Option<ObjectCache> {
        let dir = local.join("objects").join(name);
        let held: u64 = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| Some(e.metadata().ok()?.len())).sum();
        if held > MOST {
            let _ = std::fs::remove_dir_all(&dir);
        }
        std::fs::create_dir_all(&dir).ok()?;
        Some(ObjectCache { dir, compiler: identity(cc)?, used: Mutex::default(), taken: AtomicUsize::new(0) })
    }

    /// How many files were not compiled again.
    pub(crate) fn taken(&self) -> usize {
        self.taken.load(Ordering::SeqCst)
    }

    /// What this command compiles, in one name; None when it cannot be told for sure.
    /// `command`: compiler, options, `-c`, the source, `-o`, the object.
    pub(crate) fn key(&self, command: &[String], source: &Path, object: &Path, cancel: &AtomicBool) -> Result<Option<String>, Stop> {
        let (source, text) = (s(source), object.with_extension("i"));
        let target = s(object);
        let mut whole = Vec::with_capacity(command.len() + 2);
        let mut options = Vec::new();
        for a in command {
            if *a == "-c" {
                whole.extend(["-E".to_string(), "-P".to_string()]);
            } else if *a == target {
                whole.push(s(&text));
            } else {
                // The folders and the macros are in the text already.
                if !(a.starts_with("-I") || a.starts_with("-D") || *a == source || *a == command[0]) {
                    options.push(a.as_str());
                }
                whole.push(a.clone());
            }
        }
        let made = run_or_cancel(&whole, cancel);
        let bytes = std::fs::read(&text);
        let _ = std::fs::remove_file(&text);
        match made {
            Ok(()) => {}
            Err(Stop::Cancelled) => return Err(Stop::Cancelled),
            Err(Stop::Failed(_)) => return Ok(None), // the compilation will say why
        }
        let Ok(bytes) = bytes else { return Ok(None) };
        // A file the assembler reads by itself is not in the text.
        if bytes.is_empty() || bytes.windows(6).any(|w| w == b"incbin") {
            return Ok(None);
        }
        let mut h = Sha256::new();
        for part in [FORMAT, &self.compiler, &options.join("\n")] {
            h.update((part.len() as u64).to_le_bytes());
            h.update(part);
        }
        for line in compiled_lines(&bytes) {
            h.update(line);
        }
        let key = hex(h);
        self.used.lock().unwrap().insert(key.clone());
        Ok(Some(key))
    }

    /// Puts the kept file of this name where the compiler would have written it.
    pub(crate) fn take(&self, key: &str, object: &Path) -> bool {
        let kept = self.dir.join(key);
        let Ok(bytes) = std::fs::read(&kept) else { return false };
        let good = bytes.len() > HEAD && bytes[HEAD - 1] == b'\n' && sum(&bytes[HEAD..]).as_bytes() == &bytes[..HEAD - 1];
        if !good {
            let _ = std::fs::remove_file(&kept);
            return false;
        }
        if std::fs::write(object, &bytes[HEAD..]).is_err() {
            let _ = std::fs::remove_file(object);
            return false;
        }
        self.taken.fetch_add(1, Ordering::SeqCst);
        true
    }

    pub(crate) fn keep(&self, key: &str, object: &Path) {
        if crate::disk_space::available_space(&self.dir).is_ok_and(|free| free < ROOM) {
            return;
        }
        let Ok(bytes) = std::fs::read(object) else { return };
        let part = self.dir.join(format!("{key}.part"));
        let mut whole = format!("{}\n", sum(&bytes)).into_bytes();
        whole.extend_from_slice(&bytes);
        if std::fs::write(&part, whole).and_then(|()| std::fs::rename(&part, self.dir.join(key))).is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }

    /// None of the kept files is trusted any more.
    pub(crate) fn forget(&self) {
        self.used.lock().unwrap().clear();
        self.clean();
    }

    /// The game is ready: what it is not made of goes.
    pub(crate) fn clean(&self) {
        let used = self.used.lock().unwrap();
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            if !used.contains(e.file_name().to_string_lossy().as_ref()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// The text without the functions it names once, in a line that only declares them
/// (`void name(Type argument);`): they make no code. Every file of a game declares all the
/// functions of the game, so one function more in the kit would change the text of each.
fn compiled_lines(text: &[u8]) -> Vec<&[u8]> {
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80;
    let lines: Vec<&[u8]> = text.split_inclusive(|b| *b == b'\n').collect();
    // In a raw string, a line is data.
    if text.windows(2).any(|w| w == b"R\"") {
        return lines;
    }
    let declares = |line: &[u8]| -> Option<(usize, usize)> {
        let rest = line.strip_prefix(b"void ")?.strip_suffix(b");\n")?;
        let name = rest.iter().position(|b| !word(*b))?;
        let arguments = rest[name..].strip_prefix(b"(")?;
        let plain = arguments.iter().all(|b| word(*b) || b" &*:,".contains(b));
        (name > 0 && plain).then_some((5, 5 + name))
    };
    // Not after a line that goes on in the next (`static`, an attribute): what was before it would
    // then apply to another.
    let mut whole = true;
    let declared: Vec<Option<&[u8]>> = lines
        .iter()
        .map(|l| {
            let found = if whole { declares(l).map(|(a, b)| &l[a..b]) } else { None };
            if let Some(last) = l.trim_ascii().last() {
                whole = b";{}".contains(last);
            }
            found
        })
        .collect();
    let mut named: HashMap<&[u8], u32> = declared.iter().flatten().map(|n| (*n, 0)).collect();
    for name in text.split(|b| !word(*b)).filter(|n| !n.is_empty()) {
        if let Some(n) = named.get_mut(name) {
            *n += 1;
        }
    }
    lines.into_iter().zip(declared).filter(|(_, n)| n.is_none_or(|n| named[n] != 1)).map(|(l, _)| l).collect()
}

/// Every game's kept files go: the player asked for the game to be built again, or the disk is full.
pub(crate) fn forget(local: &Path) {
    let _ = std::fs::remove_dir_all(local.join("objects"));
}

/// What tells a compiler from another: what it says of itself, the options it adds by itself (its
/// configuration files, the environment, the processor), and its program file.
fn identity(cc: &Path) -> Option<String> {
    let ask = |args: &[&str]| {
        let mut cmd = std::process::Command::new(cc);
        crate::host_env::apply(&mut cmd);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        // Clang's answer names the folder it runs in.
        cmd.current_dir(std::env::temp_dir());
        cmd.args(args).stdin(std::process::Stdio::null()).output().ok().filter(|o| o.status.success())
    };
    let mut said = ask(&["--version"])?.stdout;
    let adds = ask(&["-###", "-S", "-x", "c++", "-o", "-", "-"])?.stderr;
    if said.is_empty() || adds.is_empty() {
        return None;
    }
    said.extend_from_slice(&adds);
    // By its name alone ("c++"), it is looked for where the system does.
    let file = if cc.components().count() > 1 {
        Some(cc.to_path_buf())
    } else {
        std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(cc)).find(|p| p.is_file())
    };
    let file = std::fs::canonicalize(file?).ok()?;
    let meta = std::fs::metadata(&file).ok()?;
    let time = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(format!("{}\n{} {} {time}", String::from_utf8_lossy(&said), file.display(), meta.len()))
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn sum(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex(h)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    const NEVER: AtomicBool = AtomicBool::new(false);

    struct Game {
        dir: PathBuf,
        object: PathBuf,
    }

    impl Game {
        fn new(name: &str) -> Game {
            let dir = std::env::temp_dir().join(format!("ie-objects-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let game = Game { object: dir.join("game.o"), dir };
            game.write("engine.h", "#define GOAL 1\n#define OTHER 1\n");
            game.write("game.c", "#include \"engine.h\"\nint goal(void) { return GOAL + EXTRA; }\n");
            game
        }

        fn write(&self, name: &str, text: &str) {
            std::fs::write(self.dir.join(name), text).unwrap();
        }

        /// Whether the file was taken from an earlier preparation (else it is compiled and kept).
        fn prepare(&self, options: &[&str]) -> bool {
            let source = self.dir.join("game.c");
            let mut command = vec!["cc".to_string(), format!("-I{}", s(&self.dir))];
            command.extend(options.iter().map(|o| o.to_string()));
            command.extend(["-c".into(), s(&source), "-o".into(), s(&self.object)]);
            let kept = ObjectCache::open(&self.dir, "ie1", Path::new("cc")).unwrap();
            let _ = std::fs::remove_file(&self.object);
            let key = kept.key(&command, &source, &self.object, &NEVER).ok().flatten().unwrap();
            let taken = kept.take(&key, &self.object);
            if !taken {
                assert!(run_or_cancel(&command, &NEVER).is_ok());
                kept.keep(&key, &self.object);
            }
            kept.clean();
            assert!(self.object.metadata().unwrap().len() > 0);
            taken
        }

        fn files(&self) -> Vec<PathBuf> {
            std::fs::read_dir(self.dir.join("objects/ie1")).unwrap().flatten().map(|e| e.path()).collect()
        }
    }

    impl Drop for Game {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn a_file_is_taken_again_only_when_nothing_in_it_changed() {
        let g = Game::new("same");
        assert!(!g.prepare(&["-O1", "-DEXTRA=1"]));
        let first = std::fs::read(&g.object).unwrap();
        assert!(g.prepare(&["-O1", "-DEXTRA=1"]));
        assert_eq!(std::fs::read(&g.object).unwrap(), first);
        // A new version number, a line of a header the code does not use: the same game.
        g.write("engine.h", "#define GOAL 1\n#define OTHER 2\n");
        assert!(g.prepare(&["-O1", "-DEXTRA=1", "-DNTR_ENGINE_VERSION=\"2\""]));
        // Another option, another macro, another header, another source: compiled.
        assert!(!g.prepare(&["-O2", "-DEXTRA=1"]));
        assert!(!g.prepare(&["-O2", "-DEXTRA=2"]));
        g.write("engine.h", "#define GOAL 3\n");
        assert!(!g.prepare(&["-O2", "-DEXTRA=2"]));
        g.write("game.c", "int goal(void) { return 7; }\n");
        assert!(!g.prepare(&["-O2", "-DEXTRA=2"]));
        // Only what the game is made of stays.
        assert_eq!(g.files().len(), 1);
    }

    #[test]
    fn a_function_only_declared_does_not_count() {
        let text = |t: &str| String::from_utf8(compiled_lines(t.as_bytes()).concat()).unwrap();
        let used = "void used(ntr::Cpu& c);\nvoid run(ntr::Cpu& c) {\n used(c);\n}\n";
        assert_eq!(text(&format!("void other(ntr::Cpu& c);\nvoid third(Cpu* c, GuestFn orig);\n{used}")), used);
        // Named elsewhere, in any way; another shape of line; a body: they count.
        for kept in [
            "void f(Cpu& c);\nvoid f(Cpu& c, int n);\n",
            "void f(Cpu& c);\nconst char* x = \"f\";\n",
            "void f(int n = g());\n",
            "void f(Cpu& c) { g(c); }\n",
            "void f(Cpu& c) __attribute__((weak));\n",
            "int f(Cpu& c);\n",
            " void f(Cpu& c);\n",
            "void f(Cpu& c);",
            "void (Cpu& c);\n",
            "void f(Cpu& c,\n int n);\n",
            "static\nvoid f(int c);\nint g() {}\n",
            "const char* t = R\"(\nvoid f(int c);\n)\";\n",
        ] {
            assert_eq!(text(kept), kept);
        }

        let g = Game::new("declared");
        g.write("game.c", "#include \"engine.h\"\nvoid used(int c);\nvoid goal(int c) { used(c); }\n");
        g.write("engine.h", "void one(int c);\n");
        assert!(!g.prepare(&[]));
        let first = std::fs::read(&g.object).unwrap();
        g.write("engine.h", "void two(int c);\nvoid three(int c);\n");
        assert!(g.prepare(&[]));
        assert!(run_or_cancel(&["cc".into(), "-c".into(), s(&g.dir.join("game.c")), "-o".into(), s(&g.object)], &NEVER).is_ok());
        assert_eq!(std::fs::read(&g.object).unwrap(), first);
    }

    #[test]
    fn a_damaged_file_is_compiled_again() {
        let g = Game::new("damaged");
        assert!(!g.prepare(&["-DEXTRA=1"]));
        let good = std::fs::read(&g.object).unwrap();
        let kept = g.files().remove(0);
        let whole = std::fs::read(&kept).unwrap();
        let mut changed = whole.clone();
        *changed.last_mut().unwrap() ^= 1;
        for bad in [&whole[..whole.len() / 2], &whole[..10], &[], &changed] {
            std::fs::write(&kept, bad).unwrap();
            assert!(!g.prepare(&["-DEXTRA=1"]));
            assert_eq!(std::fs::read(&g.object).unwrap(), good);
        }
        assert!(g.prepare(&["-DEXTRA=1"]));
    }

    #[test]
    fn a_folder_that_only_grew_starts_empty_again() {
        let g = Game::new("grew");
        let old = g.dir.join("objects/ie1/old");
        assert!(!g.prepare(&["-DEXTRA=1"]));
        for (size, stays) in [(MOST / 2, true), (MOST + 1, false)] {
            std::fs::File::create(&old).unwrap().set_len(size).unwrap();
            ObjectCache::open(&g.dir, "ie1", Path::new("cc")).unwrap();
            assert_eq!((old.exists(), g.files().len()), (stays, if stays { 2 } else { 0 }));
        }
    }

    /// What the text does not say, or a compiler that does not answer: nothing is kept.
    #[test]
    fn in_doubt_it_is_compiled() {
        let g = Game::new("doubt");
        g.write("game.c", "__asm__(\".incbin \\\"sound.bin\\\"\");\n");
        let kept = ObjectCache::open(&g.dir, "ie1", Path::new("cc")).unwrap();
        let source = g.dir.join("game.c");
        let command = ["cc".to_string(), "-c".into(), s(&source), "-o".into(), s(&g.object)];
        assert!(kept.key(&command, &source, &g.object, &NEVER).ok().unwrap().is_none());
        g.write("game.c", "#include \"missing.h\"\n");
        assert!(kept.key(&command, &source, &g.object, &NEVER).ok().unwrap().is_none());
        assert!(ObjectCache::open(&g.dir, "ie1", Path::new("no-such-compiler")).is_none());
    }
}
