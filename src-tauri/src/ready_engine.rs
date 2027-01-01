//! The engine already compiled, in the Windows kit (`engine/`, made by the engine's
//! tools/ready_engine.py). The compiler is the one the launcher downloads, so these objects are
//! those this PC would write, to the byte but for their date: a first preparation only compiles
//! the cartridge's code. An object is taken only when the kit's compiler, every source of the kit
//! and the whole command are those it was made with; otherwise the file is compiled here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::prepare::{s, value};

/// The folders whose files the engine is made of.
const READ: [&str; 6] = ["game", "imgui", "include", "runtime", "sdl3/include", "ui"];

pub(crate) struct ReadyEngine {
    kit: PathBuf,
    /// (source, command) → object.
    objects: HashMap<(String, String), String>,
}

impl ReadyEngine {
    /// None without `engine/`, or when it is not this kit's.
    pub(crate) fn open(kit: &Path, game: &str) -> Option<ReadyEngine> {
        let index = std::fs::read_to_string(kit.join("engine/index.txt")).ok()?;
        let mut lines = index.lines();
        if lines.next()? != "ie-engine 1" {
            return None;
        }
        let compiler = lines.next()?.strip_prefix("toolchain ")?;
        let sources = lines.next()?.strip_prefix("sources ")?;
        let spec = std::fs::read_to_string(kit.join("toolchain.txt")).ok()?;
        if compiler.len() != 64 || value(&spec, "sha256") != compiler || digest(kit)? != sources {
            return None;
        }
        let objects = lines
            .filter_map(|l| {
                let mut w = l.split(' ');
                let (g, source, command, object) = (w.next()?, w.next()?, w.next()?, w.next()?);
                let plain = object.len() == 64 && object.bytes().all(|b| b.is_ascii_hexdigit());
                (g == game && plain).then(|| ((source.to_string(), command.to_string()), object.to_string()))
            })
            .collect();
        Some(ReadyEngine { kit: kit.to_path_buf(), objects })
    }

    /// The object this command would write. `command`: compiler, options, `-c`, the source, `-o`, the object.
    pub(crate) fn object(&self, command: &[String], source: &Path) -> Option<PathBuf> {
        let kit = s(&self.kit);
        let plain = |a: &str| a.replacen(&kit, "{kit}", 1).replace('\\', "/");
        let (_, rest) = command.split_first()?;
        let [args @ .., o, _] = rest else { return None };
        if o != "-o" {
            return None;
        }
        // In a path alone: a macro may hold a backslash.
        let args: Vec<String> = args.iter().map(|a| if a.contains(&kit) { plain(a) } else { a.clone() }).collect();
        let source = plain(&s(source)).strip_prefix("{kit}/")?.to_string();
        let sum = self.objects.get(&(source, sum(args.join("\n").as_bytes())))?;
        let object = self.kit.join("engine").join(format!("{sum}.o"));
        (self::sum(&std::fs::read(&object).ok()?) == *sum).then_some(object)
    }
}

/// One name for the text of every source of the kit, in the order of their names' bytes.
fn digest(kit: &Path) -> Option<String> {
    fn files(dir: &Path, name: &str, out: &mut Vec<(String, PathBuf)>) -> Option<()> {
        for e in std::fs::read_dir(dir).ok()? {
            let e = e.ok()?;
            let name = format!("{name}/{}", e.file_name().to_str()?);
            if e.file_type().ok()?.is_dir() {
                files(&e.path(), &name, out)?;
            } else {
                out.push((name, e.path()));
            }
        }
        Some(())
    }
    let mut all = Vec::new();
    for folder in READ {
        files(&kit.join(folder), folder, &mut all)?;
    }
    all.sort();
    let mut whole = Sha256::new();
    for (name, path) in all {
        whole.update(format!("{name}\n{}\n", sum(&std::fs::read(path).ok()?)));
    }
    Some(whole.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn sum(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Kit(PathBuf);

    impl Kit {
        fn new(name: &str) -> Kit {
            let dir = std::env::temp_dir().join(format!("ie-ready-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            for folder in READ {
                std::fs::create_dir_all(dir.join(folder)).unwrap();
                std::fs::write(dir.join(folder).join("a.h"), folder).unwrap();
            }
            std::fs::create_dir_all(dir.join("engine")).unwrap();
            std::fs::write(dir.join("toolchain.txt"), format!("url=x\nsha256={}\n", "a".repeat(64))).unwrap();
            let kit = Kit(dir);
            let object = sum(b"object");
            std::fs::write(kit.0.join(format!("engine/{object}.o")), b"object").unwrap();
            let command = sum(b"-I{kit}/include\n-DX=\"1\"\n-c\n{kit}/runtime/cpu.cpp");
            let index = format!("ie-engine 1\ntoolchain {}\nsources {}\nie1 runtime/cpu.cpp {command} {object}\n", "a".repeat(64), digest(&kit.0).unwrap());
            std::fs::write(kit.0.join("engine/index.txt"), index).unwrap();
            kit
        }

        fn command(&self, more: &str) -> Vec<String> {
            let source = s(&self.source());
            ["clang++".into(), format!("-I{}", s(&self.0.join("include"))), more.into(), "-c".into(), source, "-o".into(), "x.o".into()].into()
        }

        fn source(&self) -> PathBuf {
            self.0.join("runtime").join("cpu.cpp")
        }

        fn taken(&self, game: &str, more: &str) -> bool {
            ReadyEngine::open(&self.0, game).and_then(|e| e.object(&self.command(more), &self.source())).is_some()
        }
    }

    impl Drop for Kit {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_object_is_taken_only_when_everything_is_as_it_was_made() {
        let k = Kit::new("same");
        assert!(k.taken("ie1", "-DX=\"1\""));
        // Another game, another option.
        assert!(!k.taken("ie2fr", "-DX=\"1\""));
        assert!(!k.taken("ie1", "-DX=\"2\""));
        // A damaged object, then a missing one.
        let object = k.0.join(format!("engine/{}.o", sum(b"object")));
        std::fs::write(&object, b"objecT").unwrap();
        assert!(!k.taken("ie1", "-DX=\"1\""));
        std::fs::remove_file(&object).unwrap();
        assert!(!k.taken("ie1", "-DX=\"1\""));
        std::fs::write(&object, b"object").unwrap();
        // A source changed, one more, then another compiler.
        std::fs::write(k.0.join("include/a.h"), "other").unwrap();
        assert!(!k.taken("ie1", "-DX=\"1\""));
        std::fs::write(k.0.join("include/a.h"), "include").unwrap();
        assert!(k.taken("ie1", "-DX=\"1\""));
        std::fs::write(k.0.join("ui/b.h"), "").unwrap();
        assert!(!k.taken("ie1", "-DX=\"1\""));
        std::fs::remove_file(k.0.join("ui/b.h")).unwrap();
        std::fs::write(k.0.join("toolchain.txt"), format!("sha256={}\n", "b".repeat(64))).unwrap();
        assert!(!k.taken("ie1", "-DX=\"1\""));
        // An older kit has none.
        std::fs::remove_dir_all(k.0.join("engine")).unwrap();
        assert!(!k.taken("ie1", "-DX=\"1\""));
    }

    /// The same names as tools/ready_engine.py gives (its test checks these values too).
    #[test]
    fn the_names_are_those_of_the_kit_maker() {
        let k = Kit::new("names");
        assert_eq!(digest(&k.0).unwrap(), "a30ebfeb323a50c24f9469036b2f2150358b2a108aff1fde73ce5859e5f0f35b");
    }
}
