//! Damaged saves: a `.sav` cut or changed by a full disk, a failing drive or a folder synchronised
//! halfway no longer reads as a save, so the list leaves it out. When a good copy of it exists, the
//! player is told and can put it back. The copies, best first: the DS engine's own save
//! (`<name>.iesave`, which the game itself turns back into the `.sav`), then the most recent of the
//! engine's `<name>.sav.bak` and the safety copies (backups.rs). Nothing is deleted: the damaged file
//! goes to the engine's history folder.
//!
//! Inazuma Eleven 3 (a folder by save, `saves/<id>/save/ina3?_save.dat`, saves_3ds.rs): the same, with the
//! 3DS engine's own copies (the `.iesave` beside it, the last saves in `save/history/`), which
//! `clockwork --check-save` puts back, then the safety copies.

use crate::cartridge::Version;
use crate::error::fail;
use crate::saves::{self, SAVE_SIZE};
use std::path::{Path, PathBuf};

/// The bytes are a save with a game in it, whole as far as the launcher can tell.
fn good(data: &[u8]) -> bool {
    let s = saves::read(data);
    data.len() >= SAVE_SIZE && s.valid && !s.empty && !s.unknown && saves::body_whole(data)
}

/// Damaged, as opposed to a game never saved (a blank chip, or a header alone). A file full of zeros
/// is what a power cut leaves: a blank chip reads 0xFF.
fn damaged(data: &[u8]) -> bool {
    if data.len() < SAVE_SIZE {
        return true;
    }
    let s = saves::read(data);
    let blank = data.iter().all(|&b| b == 0xFF);
    s.unknown || (!s.valid && !blank) || (s.valid && !s.empty && !saves::body_whole(data))
}

/// The copies the launcher can read itself, most recent first, with their dates.
fn copies(dir: &Path, backups: &Path, id: &str) -> Vec<PathBuf> {
    let millis = |p: &Path| {
        let t = p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
        Some(t.as_millis() as u64)
    };
    let bak = saves::bak_of(&dir.join(id));
    let mut all: Vec<(u64, PathBuf)> = millis(&bak).map(|t| (t, bak)).into_iter().collect();
    all.extend(crate::backups::list(backups, id).into_iter().map(|c| (c.taken, backups.join(c.id))));
    all.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    all.into_iter().map(|(_, p)| p).collect()
}

fn good_copy(dir: &Path, backups: &Path, id: &str) -> Option<Vec<u8>> {
    copies(dir, backups, id).into_iter().find_map(|p| std::fs::read(p).ok().filter(|d| good(d)))
}

/// "INAZUMA_ELEVEN\0", the start of a save of the Japanese Inazuma Eleven 1, as the engine writes bytes.
const YEEJ_MAGIC: &str = "494e415a554d415f454c4556454e00";

/// The cartridge of the engine's save, a JSON text; None when that file is not whole either. The
/// engine names the cartridges it can read in detail; it keeps a Japanese save as plain bytes.
fn engine_code(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path.with_extension("iesave")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    if let Some(code) = v.get("cartridge") {
        return Some(code.as_str()?.to_string());
    }
    let bytes = |e: &serde_json::Value| e.get("bytes").and_then(|b| b.as_str()).is_some_and(|b| b.to_ascii_lowercase().contains(YEEJ_MAGIC));
    v.get("unread")?.as_array()?.iter().any(bytes).then(|| "YEEJ".to_string())
}

/// The damaged saves of a version's game (as `saves::list_for`) that a copy can bring back, by file name.
pub fn list(dir: &Path, backups: &Path, code: &str) -> Vec<String> {
    let group = crate::cartridge::version_of_save(code).map(|v| v.saves);
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("sav")) && e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let id = e.file_name().to_str()?.to_string();
            if e.metadata().ok()?.len() > 4 * SAVE_SIZE as u64 || !damaged(&std::fs::read(e.path()).ok()?) {
                return None;
            }
            let of = engine_code(&e.path()).or_else(|| good_copy(dir, backups, &id).map(|d| saves::read(&d).code))?;
            (crate::cartridge::version_of_save(&of).map(|v| v.saves) == group).then_some(id)
        })
        .collect();
    out.sort();
    out
}

/// Puts a damaged save back. `open` starts the game on the save for a moment, without a window: the
/// game brings the `.sav` back from its own file, the most recent copy there is. It answers whether
/// the game ran to the end: when it did not, nothing older takes the place of that file.
pub fn repair(dir: &Path, backups: &Path, id: &str, open: impl Fn(&Path) -> bool) -> Result<(), String> {
    if !saves::valid_name(id) {
        return Err(fail("saves.notASave").with("id", id).into());
    }
    let path = dir.join(id);
    let read = || std::fs::read(&path).unwrap_or_default();
    if !path.is_file() || !damaged(&read()) {
        return Ok(()); // mended since the list was read
    }
    let engine = engine_code(&path).is_some();
    let copy = good_copy(dir, backups, id);
    if !engine && copy.is_none() {
        return Err(fail("saves.noGoodCopy").with("id", id).into());
    }
    let failed = |e: std::io::Error| fail("saves.restoreFailed").with("id", id).detail(e);
    let before = std::fs::read(&path).map_err(failed)?;
    let history = dir.join("history").join(id);
    std::fs::create_dir_all(&history).map_err(failed)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    crate::paths::write_whole(&history.join(format!("damaged-{now}.sav")), &before).map_err(failed)?;
    if engine {
        // Emptied first: some damage passes for a save the game does not know, which it would take
        // over its own file.
        crate::paths::write_whole(&path, b"").map_err(failed)?;
        let ran = open(&path);
        let after = read();
        if !damaged(&after) {
            return Ok(());
        }
        crate::paths::write_whole(&path, &before).map_err(failed)?;
        if !ran {
            return Err(fail("saves.repairFailed").with("id", id).into());
        }
    }
    let Some(copy) = copy else { return Err(fail("saves.noGoodCopy").with("id", id).into()) };
    crate::paths::write_whole(&path, &copy).map_err(failed)?;
    saves::sav_replaced(&path);
    Ok(())
}

/// Damaged, as opposed to a game never saved (a header alone). A file full of zeros is both: what a
/// power cut leaves, and what the game makes before its first save; the engine's own file tells.
fn damaged_ie3(file: &Path, data: &[u8]) -> bool {
    if data.len() < SAVE_SIZE {
        return true;
    }
    if data.iter().all(|&b| b == 0) {
        return engine_has_ie3(file);
    }
    let s = saves::read_ie3(data);
    // A header and nothing else is a deleted game, whatever its checksum: the engine's own rule.
    let emptied = s.valid && data[0x24] == 0 && data[0x40..].iter().all(|&b| b == 0);
    !emptied && (s.unknown || !s.valid)
}

/// One of the engine's own files (`.iesave`, a JSON text) that holds a game.
fn engine_file_ie3(path: &Path) -> bool {
    let read = || -> Option<bool> {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
        Some(v.get("layout")?.as_str()? == "ie3" && v.get("state")?.get("header")?.get("used")?.as_u64()? == 1)
    };
    read().unwrap_or(false)
}

/// The engine can bring this save back itself: its own file is whole, or that file is damaged too and
/// a dated copy in its history is whole (without the file, it does not take the history for this save's).
pub(crate) fn engine_has_ie3(file: &Path) -> bool {
    let ours = file.with_extension("iesave");
    if engine_file_ie3(&ours) {
        return true;
    }
    let Some((dir, name)) = file.parent().zip(file.file_name()) else { return false };
    ours.is_file()
        && std::fs::read_dir(dir.join("history").join(name)).into_iter().flatten().flatten().any(|e| {
            e.file_name().to_string_lossy().starts_with(|c: char| c.is_ascii_digit()) && engine_file_ie3(&e.path())
        })
}

/// When the edition's last save was set aside (deleted, or replaced by an import), in milliseconds
/// since 1970; 0 when none was. By the folder's name, or its date when that is earlier: the engine's
/// names are in local time, and putting a safety copy back gives the folders a new date.
fn last_set_aside(folder: &Path) -> u64 {
    let when = |e: std::fs::DirEntry| -> Option<u64> {
        let named = saves::engine_stamp_time(&e.file_name().to_string_lossy())? + 999; // the end of that second
        let dated = e.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
        Some(named.min(dated))
    };
    std::fs::read_dir(folder.join(saves::IE3_SET_ASIDE)).into_iter().flatten().flatten().filter_map(when).max().unwrap_or(0)
}

/// The save of the most recent safety copy whose save is whole. Those made before the last save was
/// set aside are of another game: they stay in the list of safety copies.
fn good_copy_3ds(dir: &Path, backups: &Path, v: &Version, id: &str) -> Option<Vec<u8>> {
    let since = last_set_aside(&dir.join(id));
    crate::backups::list(backups, id)
        .into_iter()
        .filter(|c| c.taken >= since)
        .find_map(|c| std::fs::read(saves::find_ie3_save_file(&backups.join(c.id), v.code)?).ok().filter(|d| saves::ie3_good(d)))
}

/// The damaged saves of an Inazuma Eleven 3 edition that a copy can bring back.
pub fn list_3ds(dir: &Path, backups: &Path, v: &Version) -> Vec<String> {
    let broken = |id: &String| {
        let Some(f) = saves::find_ie3_save_file(&dir.join(id), v.code) else { return false };
        f.metadata().is_ok_and(|m| m.len() <= 4 * SAVE_SIZE as u64)
            && std::fs::read(&f).is_ok_and(|d| damaged_ie3(&f, &d))
            && (engine_has_ie3(&f) || good_copy_3ds(dir, backups, v, id).is_some())
    };
    crate::saves_3ds::ids(dir, v).into_iter().filter(broken).collect()
}

/// Puts a damaged Inazuma Eleven 3 save back. `check` has the engine do it from its
/// own files (`check_in_engine`): unless it says that none is good, nothing older takes their place.
pub fn repair_3ds(dir: &Path, backups: &Path, v: &Version, id: &str, check: impl Fn(&Path) -> Checked) -> Result<(), String> {
    if !crate::saves_3ds::is_id(v, id) {
        return Err(fail("saves.notASave").with("id", id).into());
    }
    let folder = dir.join(id);
    let failed = |e: std::io::Error| -> String { fail("saves.restoreFailed").with("id", id).detail(e).into() };
    let Some(file) = saves::find_ie3_save_file(&folder, v.code) else { return Ok(()) };
    let before = std::fs::read(&file).map_err(failed)?;
    if !damaged_ie3(&file, &before) {
        return Ok(()); // mended since the list was read
    }
    let copy = good_copy_3ds(dir, backups, v, id);
    if engine_has_ie3(&file) {
        match check(&file) {
            // It keeps the damaged file in its history.
            Checked::Whole if std::fs::read(&file).is_ok_and(|d| !damaged_ie3(&file, &d)) => {
                saves::strip_ie3_secure_values(&folder);
                return Ok(());
            }
            Checked::NoGoodCopy => {}
            Checked::Whole | Checked::Failed => return Err(fail("saves.repairFailed").with("id", id).into()),
            Checked::OldGame => return Err(fail("saves.repairOldGame").into()),
        }
    }
    let Some(copy) = copy else { return Err(fail("saves.noGoodCopy").with("id", id).into()) };
    let history = file.parent().unwrap_or(&folder).join("history").join(file.file_name().unwrap_or_default());
    std::fs::create_dir_all(&history).map_err(failed)?;
    // Named as the engine names what it sets aside: it keeps the last ones only.
    let stamp = saves::engine_stamp();
    let kept = (1..).map(|n| history.join(if n == 1 { format!("damaged-{stamp}.dat") } else { format!("damaged-{stamp}-{n}.dat") }));
    let kept = kept.into_iter().find(|p| !p.exists()).unwrap();
    crate::paths::write_whole(&kept, &before).map_err(failed)?;
    crate::paths::write_whole(&file, &copy).map_err(failed)?;
    saves::strip_ie3_secure_values(&folder);
    Ok(())
}

/// What the 3DS engine made of a save's files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checked {
    /// The save is whole now.
    Whole,
    /// Damaged, and none of its own copies is good.
    NoGoodCopy,
    /// It did not run to its end, or could not write.
    Failed,
    /// No engine, or one older than the option.
    OldGame,
}

/// Has the 3DS engine put a save's files right (`clockwork --check-save`, no game and no window).
pub fn check_in_engine(exe: &Path, save: &Path) -> Checked {
    let (Some(dir), Some(name)) = (save.parent(), save.file_name()) else { return Checked::Failed };
    if !exe.is_file() {
        return Checked::OldGame;
    }
    let mut cmd = std::process::Command::new(exe);
    crate::host_env::apply(&mut cmd);
    // The bare name, from its folder: a path with letters of another language does not go through
    // the command line of every Windows.
    cmd.arg("--check-save").arg(name).current_dir(dir).env_remove("NTR_SAVE_FORMAT");
    match run_quietly(cmd) {
        Some(0) => Checked::Whole,
        Some(1) => Checked::NoGoodCopy,
        Some(2) => Checked::OldGame,
        _ => Checked::Failed,
    }
}

/// Starts the DS game on a save for its first frames, without a window or sound, away from the
/// player's settings, mods and logs; stopped after 30 seconds if it is still there. True when it ran
/// to its end.
pub fn open_in_game(exe: &Path, pak: &Path, save: &Path) -> bool {
    let away = std::env::temp_dir().join(format!("ie-recomp-repair-{}", std::process::id()));
    if std::fs::create_dir_all(&away).is_err() {
        return false;
    }
    let mut cmd = std::process::Command::new(exe);
    crate::host_env::apply(&mut cmd);
    cmd.arg(pak)
        .env("NTR_HEADLESS", "1")
        .env("NTR_FAST", "1")
        .env("NTR_MUTE", "1")
        .env("NTR_EXIT_FRAME", "2")
        .env("NTR_DATA_DIR", &away)
        .env("NTR_CONFIG", away.join("repair.ini"))
        .env("NTR_SAVE", save);
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    let ran = run_quietly(cmd) == Some(0);
    let _ = std::fs::remove_dir_all(&away);
    ran
}

/// Runs a game without a window or output; stopped after 30 seconds if it is still there. Its exit
/// code, None when it did not run to its end.
fn run_quietly(mut cmd: std::process::Command) -> Option<i32> {
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            eprintln!("[saves] could not start {}: {e}", cmd.get_program().to_string_lossy());
            return None;
        }
    };
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.code(),
            Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(50)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_save_comes_back() {
        let d = std::env::temp_dir().join(format!("ie-repair-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (dir, backups) = (d.join("saves"), d.join("backups"));
        std::fs::create_dir_all(&dir).unwrap();
        let whole = saves::tests_save();
        let ids = |code: &str| list(&dir, &backups, code);
        let write = |name: &str, data: &[u8]| std::fs::write(dir.join(name), data).unwrap();
        let never = |_: &Path| -> bool { panic!("no engine save: the game is not started") };

        // Whole, never saved, or damaged without any copy: nothing to say.
        write("a-1.sav", &whole);
        write("b-1.sav", &[0xFF; SAVE_SIZE]);
        write("c-1.sav", &[7; SAVE_SIZE]);
        assert!(ids("BEEF").is_empty());
        assert_eq!(crate::error::code_of(&repair(&dir, &backups, "c-1.sav", never).unwrap_err()).as_deref(), Some("saves.noGoodCopy"));

        // Cut, with a safety copy: listed for its own game only, and put back.
        assert!(crate::backups::backup_save(&backups, &dir, "a-1.sav").unwrap().is_some());
        write("a-1.sav", &whole[..3000]);
        assert_eq!(ids("BEEF"), ["a-1.sav"]);
        assert!(ids("YEEF").is_empty());
        repair(&dir, &backups, "a-1.sav", never).unwrap();
        assert_eq!(std::fs::read(dir.join("a-1.sav")).unwrap(), whole);
        assert!(ids("BEEF").is_empty());
        let kept: Vec<_> = std::fs::read_dir(dir.join("history/a-1.sav")).unwrap().flatten().collect();
        assert_eq!(std::fs::read(kept[0].path()).unwrap(), &whole[..3000]);

        // Empty, with the engine's own save: the game puts it back.
        write("e-1.sav", b"");
        write("e-1.iesave", br#"{"cartridge": "BEEF"}"#);
        assert_eq!(ids("BEEF"), ["e-1.sav"]);
        repair(&dir, &backups, "e-1.sav", |p| {
            assert!(std::fs::read(p).unwrap().is_empty(), "nothing the game could take over its own file");
            std::fs::write(p, &whole).is_ok()
        })
        .unwrap();
        assert_eq!(std::fs::read(dir.join("e-1.sav")).unwrap(), whole);

        // The game did not run: its file is the most recent, nothing older takes its place.
        write("e-1.sav", &[0; SAVE_SIZE]);
        write("e-1.sav.bak", &whole);
        assert_eq!(ids("BEEF"), ["e-1.sav"]);
        let e = repair(&dir, &backups, "e-1.sav", |_| false).unwrap_err();
        assert_eq!(crate::error::code_of(&e).as_deref(), Some("saves.repairFailed"));
        assert_eq!(std::fs::read(dir.join("e-1.sav")).unwrap(), [0; SAVE_SIZE]);

        // A Japanese save, which the engine keeps as bytes.
        write("j-1.sav", b"");
        write("j-1.iesave", br#"{"layout": "none", "unread": [{"at": "0x0000", "bytes": "01020304494E415A554D415F454C4556454E00"}]}"#);
        assert_eq!(ids("YEEJ"), ["j-1.sav"]);

        // It ran, and its file was no good: the engine's .bak then.
        write("e-1.sav", &[1; SAVE_SIZE]);
        write("e-1.sav.bak", &whole);
        repair(&dir, &backups, "e-1.sav", |_| true).unwrap();
        assert_eq!(std::fs::read(dir.join("e-1.sav")).unwrap(), whole);

        // The next save of that name does not inherit the copy of the one removed.
        write("e-1.sav.bak", &whole);
        saves::remove(&dir, "e-1.sav").unwrap();
        assert!(!dir.join("e-1.sav.bak").exists() && dir.join("deleted/e-1.sav.bak").is_file());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_damaged_3ds_save_comes_back() {
        let d = std::env::temp_dir().join(format!("ie-repair-3ds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (dir, backups) = (d.join("saves"), d.join("backups"));
        let v = crate::cartridge::version_of("AXGP").unwrap();
        let file = dir.join("ie3ogre/save/ina3O_save.dat");
        let ours = file.with_extension("iesave");
        let history = dir.join("ie3ogre/save/history/ina3O_save.dat");
        std::fs::create_dir_all(&history).unwrap();
        let whole = saves::tests_save_ie3(0);
        let zeros = vec![0; SAVE_SIZE];
        let used = r#"{"layout": "ie3", "state": {"header": {"used": 1}}}"#;
        let ids = || list_3ds(&dir, &backups, v);
        let never = |_: &Path| -> Checked { panic!("no engine file: the engine is not started") };
        let code = |r: Result<(), String>| crate::error::code_of(&r.unwrap_err());

        // Whole, never saved, or damaged without any copy: nothing to say.
        for data in [&whole[..], &zeros, &whole[..3000], &[0xFF; SAVE_SIZE]] {
            std::fs::write(&file, data).unwrap();
            assert!(ids().is_empty());
        }
        assert_eq!(code(repair_3ds(&dir, &backups, v, v.stem, never)).as_deref(), Some("saves.noGoodCopy"));

        // With a safety copy: put back, the damaged file kept.
        std::fs::write(&file, &whole).unwrap();
        std::fs::write(dir.join("ie3ogre/save_secure_value_0.bin"), b"old").unwrap();
        crate::backups::backup_dir(&backups, &dir, "ie3ogre").unwrap().unwrap();
        std::fs::write(&file, &whole[..3000]).unwrap();
        assert_eq!(ids(), ["ie3ogre"]);
        repair_3ds(&dir, &backups, v, v.stem, never).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), whole);
        assert!(ids().is_empty() && !dir.join("ie3ogre/save_secure_value_0.bin").exists());
        let kept: Vec<_> = std::fs::read_dir(&history).unwrap().flatten().collect();
        assert_eq!(std::fs::read(kept[0].path()).unwrap(), &whole[..3000]);

        // A deleted game: a header alone, whatever its checksum.
        let mut emptied = whole[..0x40].to_vec();
        emptied[0x24] = 0;
        emptied.resize(SAVE_SIZE, 0);
        std::fs::write(&file, &emptied).unwrap();
        assert!(ids().is_empty());

        // Full of zeros: damaged only when the engine's file holds a game. It did not run (an older
        // engine): the older safety copy does not take the place of that file.
        std::fs::write(&file, &zeros).unwrap();
        assert!(ids().is_empty());
        std::fs::write(&ours, used).unwrap();
        assert_eq!(ids(), ["ie3ogre"]);
        assert_eq!(code(repair_3ds(&dir, &backups, v, v.stem, |_| Checked::OldGame)).as_deref(), Some("saves.repairOldGame"));
        assert_eq!(code(repair_3ds(&dir, &backups, v, v.stem, |_| Checked::Failed)).as_deref(), Some("saves.repairFailed"));
        assert_eq!(std::fs::read(&file).unwrap(), zeros);
        let newer = saves::tests_save_ie3(9);
        let mend = |p: &Path| std::fs::write(p, &newer).map_or(Checked::Failed, |()| Checked::Whole);
        repair_3ds(&dir, &backups, v, v.stem, mend).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), newer);

        // Its file damaged too, the history whole; then nothing of the engine's is any good.
        std::fs::write(&file, &whole[..10]).unwrap();
        std::fs::write(&ours, "{").unwrap();
        std::fs::write(history.join("20261224-100000.iesave"), used).unwrap();
        repair_3ds(&dir, &backups, v, v.stem, mend).unwrap();
        std::fs::write(&file, &whole[..10]).unwrap();
        repair_3ds(&dir, &backups, v, v.stem, |_| Checked::NoGoodCopy).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), whole);

        // The copies of a save deleted since are not this one's.
        std::fs::remove_file(&ours).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        saves::remove_3ds(&dir, v.stem).unwrap();
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, &whole[..10]).unwrap();
        assert!(ids().is_empty());
        // Those made since are, and still are once a safety copy was put back (new dates on every folder).
        std::fs::write(&file, &whole).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let made = crate::backups::backup_dir(&backups, &dir, "ie3ogre").unwrap().unwrap();
        std::fs::write(&file, &newer).unwrap();
        crate::backups::restore(&backups, &dir, &made).unwrap();
        std::fs::write(&file, &whole[..10]).unwrap();
        assert_eq!(ids(), ["ie3ogre"]);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
