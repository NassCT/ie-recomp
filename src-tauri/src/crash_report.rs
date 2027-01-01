//! « Make a report »: one click when a game stops as soon as it starts, or cannot be prepared, makes a .zip to send
//! (in the Downloads folder): the last logs, the versions, the system and the graphics card.
//!
//! Nothing of the player's: no save, no cartridge, no screenshot, no account; the names of their folders and of their
//! saves are taken out of the texts.

use crate::cartridge::Version;
use crate::error::fail;
use crate::paths::Paths;
use crate::report;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

/// The logs of the game joined: a start that fails is best read beside one that did not.
const LOGS: usize = 3;
/// The end of each text, at most.
const MAX_TEXT: u64 = 1024 * 1024;

/// What is taken out of the texts, and what takes its place.
struct Private(Vec<(String, String)>);

impl Private {
    fn new(paths: &Paths) -> Private {
        let mut out: Vec<(String, String)> = Vec::new();
        for (dir, name) in [(&paths.data, "<data>"), (&paths.local, "<local>"), (&paths.shots, "<screenshots>")] {
            let path = dir.display().to_string();
            if path.len() > 3 {
                out.push((path.replace('\\', "/"), name.into()));
                out.push((path, name.into()));
            }
        }
        out.sort_by_key(|(from, _)| std::cmp::Reverse(from.len()));
        Private(out)
    }

    fn clean(&self, text: &str) -> String {
        let text = self.0.iter().fold(text.to_string(), |t, (from, to)| t.replace(from, to));
        text.split_inclusive('\n').map(|l| folders_out(&report::redact_paths(&saves_out(l)))).collect()
    }
}

/// A save's name is the player's, except the ones the launcher gives (the game's stem and a number).
fn is_plain_save(name: &str) -> bool {
    name == "new game" || crate::cartridge::versions().iter().any(|v| name.strip_prefix(v.stem).is_some_and(|r| r.chars().all(|c| c.is_ascii_digit() || "-_".contains(c))))
}

/// The names of the saves of a line: after `saves/`, and after `save: ` (the engines' session lines).
fn saves_out(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    loop {
        let marks = ["saves/", "saves\\", "save: "];
        let Some((at, mark)) = marks.iter().filter_map(|m| rest.find(m).map(|i| (i, *m))).min() else { break };
        let (before, name) = rest.split_at(at + mark.len());
        out.push_str(before);
        // Up to the file's ending, a folder's, two spaces or the line's: a name may hold spaces and dots.
        let end = [".sav", ".dsv", ".iesave", ".achievements", ".json", ".dat", "/", "\\", "  ", "\r", "\n", "\""].iter().filter_map(|e| name.find(e)).min().unwrap_or(name.len());
        out.push_str(if end == 0 || is_plain_save(&name[..end]) { &name[..end] } else { "<save>" });
        rest = &name[end..];
    }
    out + rest
}

/// The folders of a path outside the ones known: only its last part stays, or only the kind of a file that is the player's.
fn folders_out(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while !rest.is_empty() {
        let b = rest.as_bytes();
        let fresh = out.chars().last().is_none_or(|c| !c.is_alphanumeric() && !">~%/.".contains(c));
        let drive = b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
        let foreign = fresh && (drive || ["\\\\", "/media/", "/mnt/", "/run/media/", "/Volumes/", "/home/", "/Users/", "/opt/", "/tmp/", "/var/"].iter().any(|r| rest.starts_with(r)));
        if !foreign {
            let c = rest.chars().next().unwrap_or_default();
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        // Spaces are common in Windows paths: up to what cannot be in one, or a colon (after the drive's).
        let end = rest.char_indices().skip(2).find(|(_, c)| "\"'<>|*?\r\n,;:()".contains(*c)).map_or(rest.len(), |(i, _)| i);
        let path = rest[..end].trim_end();
        let last = path.rsplit(['/', '\\']).next().unwrap_or_default();
        let own = [".nds", ".3ds", ".cci", ".zip", ".sav"].iter().find(|e| last.to_ascii_lowercase().ends_with(*e));
        out.push_str("<folder>/");
        match own {
            Some(ext) => out.push_str(&format!("<file>{ext}")),
            None => out.push_str(last),
        }
        rest = &rest[path.len()..];
    }
    out
}

/// The end of a text file.
fn end_of(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let from = f.metadata().ok()?.len().saturating_sub(MAX_TEXT);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    f.take(MAX_TEXT).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    // A line cut in two could hide a name from `Private`.
    Some(if from > 0 { text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default() } else { text })
}

fn said_by(program: &str, args: &[&str]) -> String {
    let mut cmd = Command::new(program);
    cmd.args(args);
    crate::hide_console(&mut cmd);
    cmd.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// `name    REG_SZ    value` lines of `reg query`, those of `names`, one line
/// per key even when its values come from several queries.
fn registry_values(text: &str, names: &[&str]) -> Vec<String> {
    let mut keys: Vec<(&str, Vec<Option<&str>>)> = Vec::new();
    let mut at = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with("HKEY_") {
            at = keys.iter().position(|(k, _)| *k == line);
            if at.is_none() {
                keys.push((line, vec![None; names.len()]));
                at = Some(keys.len() - 1);
            }
        } else if let (Some(at), Some((name, value))) = (at, line.split_once("    REG_SZ    ")) {
            if let Some(n) = names.iter().position(|n| *n == name) {
                keys[at].1[n] = Some(value.trim());
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    for (_, values) in keys {
        let card = values.into_iter().flatten().collect::<Vec<_>>().join(", driver ");
        if !card.is_empty() && !out.contains(&card) {
            out.push(card);
        }
    }
    out
}

/// The graphics cards and their drivers.
fn graphics_cards() -> Vec<String> {
    match std::env::consts::OS {
        "windows" => {
            // One value asked for at a time: Wine's reg does not know `/t`.
            let names = ["DriverDesc", "DriverVersion"];
            let key = r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
            registry_values(&names.map(|n| said_by("reg", &["query", key, "/s", "/v", n])).join("\n"), &names)
        }
        "macos" => said_by("system_profiler", &["SPDisplaysDataType"])
            .lines()
            .filter_map(|l| l.trim().strip_prefix("Chipset Model: ").map(str::to_string))
            .collect(),
        _ => {
            let named: Vec<String> = said_by("lspci", &[])
                .lines()
                .filter(|l| ["VGA compatible controller", "3D controller", "Display controller"].iter().any(|k| l.contains(k)))
                .filter_map(|l| l.split_once(": ").map(|(_, n)| n.to_string()))
                .collect();
            if !named.is_empty() {
                return named;
            }
            let mut cards: Vec<PathBuf> = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().map(|e| e.path().join("device")).collect();
            cards.sort();
            let mut out: Vec<String> = Vec::new();
            for c in cards {
                let id = |f: &str| std::fs::read_to_string(c.join(f)).ok().map(|t| t.trim().trim_start_matches("0x").to_string());
                let driver = std::fs::read_link(c.join("driver")).ok().and_then(|d| Some(d.file_name()?.to_string_lossy().into_owned()));
                if let (Some(vendor), Some(device)) = (id("vendor"), id("device")) {
                    let card = format!("{vendor}:{device}, driver {}", driver.unwrap_or_else(|| "unknown".into()));
                    if !out.contains(&card) {
                        out.push(card);
                    }
                }
            }
            out
        }
    }
}

fn kit_version(dir: &Path) -> String {
    let v = crate::prepare::read(&dir.join("version.txt"));
    if v.trim().is_empty() { "none".into() } else { v.trim().into() }
}

pub(crate) fn summary(paths: &Paths, v: &Version, error: Option<&str>, cards: &[String]) -> String {
    let now = report::stamp(SystemTime::now()).replacen('_', " ", 1);
    let mods: Vec<String> = crate::mods::list_for(&paths.data, v).into_iter().filter(|m| m.enabled).map(|m| m.id).collect();
    let list = |l: &[String]| if l.is_empty() { "none found".to_string() } else { l.join("; ") };
    let mut out = format!(
        "IE Recomp report, {now} UTC\n\ngame: {} ({}, {})\nlauncher: {}\nDS kit: {}\n3DS kit: {}\nsystem: {}\ncores: {}\ngraphics card: {}\nmods on: {}\ngame prepared: {:?}\n",
        v.title, v.code, v.stem,
        env!("CARGO_PKG_VERSION"),
        kit_version(&crate::prepare::sdk_dir(paths)),
        kit_version(&crate::prepare_3ds::sdk_dir(paths)),
        report::platform(),
        std::thread::available_parallelism().map_or(0, |n| n.get()),
        list(cards),
        if mods.is_empty() { "none".into() } else { mods.join(", ") },
        crate::prepare::readiness_of(paths, crate::prepare::Sdk::open(crate::prepare::sdk_dir(paths)).as_ref(), v),
    );
    if let Some(e) = error.map(|e| crate::error::message_of(e).unwrap_or_else(|| e.into())) {
        out.push_str(&format!("message shown: {e}\n"));
    }
    if let Some(copy) = crate::dump_check::line(paths, v) {
        out.push_str(&format!("3DS copy: {copy}\n"));
    }
    for name in ["kit.starts", "kit-3ds.starts"] {
        if let Ok(t) = std::fs::read_to_string(paths.local.join(name)) {
            out.push_str(&format!("\n{name}:\n{t}\n"));
        }
    }
    out
}

/// The files of the report: their names and their texts, private names taken out.
fn texts(paths: &Paths, v: &Version, error: Option<&str>, cards: &[String]) -> Vec<(String, String)> {
    let private = Private::new(paths);
    let logs = paths.data.join("logs");
    let mut out = vec![("report.txt".to_string(), summary(paths, v, error, cards))];
    for dir in ["game", "sessions"] {
        let mut names: Vec<String> = std::fs::read_dir(logs.join(dir)).into_iter().flatten().flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| dir == "sessions" || report::selected_log_name(n, v.stem, false))
            .filter(|n| n.ends_with(".log"))
            .collect();
        names.sort();
        // `sessions` holds every game's, and the same lines: only for a game no launcher log exists of.
        if dir == "sessions" && out.len() > 1 {
            continue;
        }
        for n in names.iter().rev().take(LOGS) {
            out.extend(end_of(&logs.join(dir).join(n)).map(|t| (format!("{dir}/{n}"), t)));
        }
    }
    for n in ["history.txt", "preparation.log"] {
        out.extend(end_of(&logs.join(n)).map(|t| (n.to_string(), t)));
    }
    out.into_iter().map(|(n, t)| (n, private.clean(&t))).collect()
}

/// Makes the report in `to` and returns its path. `error`: what the launcher said, if it did.
pub fn make(paths: &Paths, v: &Version, error: Option<&str>, to: &Path) -> Result<PathBuf, String> {
    let path = to.join(format!("IE-Recomp-report-{}.zip", report::stamp(SystemTime::now())));
    let failed = |e: &dyn std::fmt::Display| -> String { fail("report.zipFailed").with("path", path.display()).detail(e).into() };
    let texts = texts(paths, v, error, &graphics_cards());
    let write = || -> Result<(), String> {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).map_err(|e| failed(&e))?);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, text) in &texts {
            zip.start_file(name.as_str(), opts).map_err(|e| failed(&e))?;
            zip.write_all(text.as_bytes()).map_err(|e| failed(&e))?;
        }
        zip.finish().map(|_| ()).map_err(|e| failed(&e))
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&path);
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_the_player_is_in_it() {
        let d = std::env::temp_dir().join(format!("ie-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let paths = Paths { data: d.join("Camille/data"), shots: d.join("Camille/shots"), local: d.join("Camille/local"), single: false };
        let v = crate::cartridge::version_of("BEEF").unwrap();
        let (logs, out) = (paths.data.join("logs"), d.join("out"));
        for dir in [logs.join("game"), paths.saves(), paths.local.clone(), out.clone()] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(paths.saves().join("Camille 1.sav"), b"SAVEBYTES").unwrap();
        std::fs::write(paths.saves().join("ie2firestorm.sav"), b"SAVEBYTES").unwrap();
        for n in 1..=5 {
            let text = format!("[config] {}/ie2firestorm.ini\n[save] {}/Camille 1.sav: 5 h\n/home/camille/x C:\\Users\\Camille\\y\nstart {n}  save: Camille 1\n",
                paths.data.display(), paths.saves().display());
            std::fs::write(logs.join(format!("game/ie2firestorm-2027-01-0{n}_10-00-00.log")), text).unwrap();
        }
        std::fs::write(logs.join("game/ie1-2027-01-09_10-00-00.log"), "another game").unwrap();
        std::fs::write(logs.join("history.txt"), "2027  start  save: Camille 1\n").unwrap();
        std::fs::write(logs.join("preparation.log"), format!("[compile] {}/build/x.cpp\n", paths.local.display())).unwrap();
        let error: String = fail("prepare.compileFailed").into();
        let zip = make(&paths, v, Some(&error), &out).unwrap();
        let mut zip = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
        let mut all = String::new();
        let mut names = Vec::new();
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).unwrap();
            names.push(f.name().to_string());
            f.read_to_string(&mut all).unwrap();
        }
        assert_eq!(names, ["report.txt", "game/ie2firestorm-2027-01-05_10-00-00.log", "game/ie2firestorm-2027-01-04_10-00-00.log",
            "game/ie2firestorm-2027-01-03_10-00-00.log", "history.txt", "preparation.log"]);
        assert!(!all.to_lowercase().contains("camille"), "{all}");
        assert!(!all.contains("SAVEBYTES"));
        for said in ["graphics card: ", "Building the game failed", "<data>/ie2firestorm.ini", "save: <save>", "<local>/build/x.cpp"] {
            assert!(all.contains(said), "{said} in {all}");
        }
        drop(zip);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn names_taken_out_of_a_line() {
        for (line, clean) in [
            ("[save] <data>/saves/Camille.B 2.sav: 5 h", "[save] <data>/saves/<save>.sav: 5 h"),
            ("x  save: Camille le grand  more", "x  save: <save>  more"),
            ("save: new game\n", "save: new game\n"),
            ("<data>/saves/ie2firestorm-2.sav", "<data>/saves/ie2firestorm-2.sav"),
            ("<data>\\saves\\Camille\\main", "<data>\\saves\\<save>\\main"),
        ] {
            assert_eq!(saves_out(line), clean);
        }
        for (line, clean) in [
            ("made from D:\\Camille\\My games\\Camille IE2.nds: ok", "made from <folder>/<file>.nds: ok"),
            ("\\\\NAS\\Camille\\tools\\clang++.exe (os error 5)", "<folder>/clang++.exe (os error 5)"),
            ("dlopen /media/camille/disk/libSDL3.so\n", "dlopen <folder>/libSDL3.so\n"),
            ("C:/Program Files/AMD/amdvlk64.dll", "<folder>/amdvlk64.dll"),
            ("game: a 5:3 screen, 16/9, http://x/y, <data>/tmp/a", "game: a 5:3 screen, 16/9, http://x/y, <data>/tmp/a"),
        ] {
            assert_eq!(folders_out(line), clean);
        }
    }

    #[test]
    fn windows_graphics_cards() {
        // Two queries one after the other, as `reg query /s /v` answers each.
        let text = "\r\nHKEY_LOCAL_MACHINE\\X\\0000\r\n    DriverDesc    REG_SZ    AMD Radeon(TM) Graphics\r\n\r\nHKEY_LOCAL_MACHINE\\X\\0001\r\n    DriverDesc    REG_SZ    NVIDIA GeForce RTX 3050\r\n\r\nEnd of search: 2 match(es) found.\r\n\n\r\nHKEY_LOCAL_MACHINE\\X\\0000\r\n    DriverVersion    REG_SZ    31.0.21923.1000\r\n\r\nHKEY_LOCAL_MACHINE\\X\\0001\r\n    DriverVersion    REG_SZ    32.0.15.6094\r\n\r\nEnd of search: 2 match(es) found.\r\n";
        assert_eq!(registry_values(text, &["DriverDesc", "DriverVersion"]), ["AMD Radeon(TM) Graphics, driver 31.0.21923.1000", "NVIDIA GeForce RTX 3050, driver 32.0.15.6094"]);
    }
}
