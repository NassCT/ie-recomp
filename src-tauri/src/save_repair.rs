//! Damaged saves: a `.sav` cut or changed by a full disk, a failing drive or a folder synchronised
//! halfway no longer reads as a save, so the list leaves it out. When a good copy of it exists, the
//! player is told and can put it back. The copies, best first: the DS engine's own save
//! (`<name>.iesave`, which the game itself turns back into the `.sav`), then the most recent of the
//! engine's `<name>.sav.bak` and the safety copies (backups.rs). Nothing is deleted: the damaged file
//! goes to the engine's history folder.
//!
//! 3DS saves are folders the engine checks itself: not here.

use crate::error::fail;
use crate::saves::{self, SAVE_SIZE};
use std::path::{Path, PathBuf};

/// The bytes are a save with a game in it, whole as far as the launcher can tell.
fn good(data: &[u8]) -> bool {
    let s = saves::read(data);
    data.len() >= SAVE_SIZE && s.valid && !s.empty && !s.unknown
}

/// Damaged, as opposed to a game never saved (a blank chip, or a header alone).
fn damaged(data: &[u8]) -> bool {
    if data.len() < SAVE_SIZE {
        return true;
    }
    let s = saves::read(data);
    let blank = data.iter().all(|&b| b == 0xFF) || data.iter().all(|&b| b == 0);
    s.unknown || (!s.valid && !blank)
}

/// The engine's copy of the save as it was when the last session first wrote it.
fn bak_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    name.into()
}

/// The copies the launcher can read itself, most recent first, with their dates.
fn copies(dir: &Path, backups: &Path, id: &str) -> Vec<PathBuf> {
    let millis = |p: &Path| {
        let t = p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
        Some(t.as_millis() as u64)
    };
    let bak = bak_of(&dir.join(id));
    let mut all: Vec<(u64, PathBuf)> = millis(&bak).map(|t| (t, bak)).into_iter().collect();
    all.extend(crate::backups::list(backups, id).into_iter().map(|c| (c.taken, backups.join(c.id))));
    all.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
    all.into_iter().map(|(_, p)| p).collect()
}

fn good_copy(dir: &Path, backups: &Path, id: &str) -> Option<Vec<u8>> {
    copies(dir, backups, id).into_iter().find_map(|p| std::fs::read(p).ok().filter(|d| good(d)))
}

/// The cartridge named in the engine's save, a JSON text; None when that file is not whole either.
fn engine_code(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path.with_extension("iesave")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(v.get("cartridge")?.as_str()?.to_string())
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
/// game brings the `.sav` back from its own file, the most recent copy there is.
pub fn repair(dir: &Path, backups: &Path, id: &str, open: impl Fn(&Path)) -> Result<(), String> {
    if !saves::valid_name(id) {
        return Err(fail("saves.notASave").with("id", id).into());
    }
    let path = dir.join(id);
    let read = || std::fs::read(&path).unwrap_or_default();
    if !path.is_file() || !damaged(&read()) {
        return Ok(()); // mended since the list was read
    }
    if engine_code(&path).is_some() {
        open(&path);
        if good(&read()) {
            return Ok(());
        }
    }
    let Some(copy) = good_copy(dir, backups, id) else { return Err(fail("saves.noGoodCopy").with("id", id).into()) };
    let failed = |e: std::io::Error| fail("saves.restoreFailed").with("id", id).detail(e);
    let history = dir.join("history").join(id);
    std::fs::create_dir_all(&history).map_err(failed)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    std::fs::copy(&path, history.join(format!("damaged-{now}.sav"))).map_err(failed)?;
    crate::paths::write_whole(&path, &copy).map_err(failed)?;
    saves::sav_replaced(&path);
    Ok(())
}

/// Starts the DS game on a save for its first frames, without a window or sound, away from the
/// player's settings, mods and logs; stopped after 30 seconds if it is still there.
pub fn open_in_game(exe: &Path, pak: &Path, save: &Path) {
    let away = std::env::temp_dir().join(format!("ie-recomp-repair-{}", std::process::id()));
    if std::fs::create_dir_all(&away).is_err() {
        return;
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
        .env("NTR_SAVE", save)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    match cmd.spawn() {
        Ok(mut child) => {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
            while matches!(child.try_wait(), Ok(None)) {
                if std::time::Instant::now() > end {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        Err(e) => eprintln!("[saves] could not start {}: {e}", exe.display()),
    }
    let _ = std::fs::remove_dir_all(&away);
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
        let never = |_: &Path| panic!("no engine save: the game is not started");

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
        repair(&dir, &backups, "e-1.sav", |p| std::fs::write(p, &whole).unwrap()).unwrap();
        assert_eq!(std::fs::read(dir.join("e-1.sav")).unwrap(), whole);

        // The game could not: the engine's .bak then.
        write("e-1.sav", &[1; SAVE_SIZE]);
        write("e-1.sav.bak", &whole);
        repair(&dir, &backups, "e-1.sav", |_| ()).unwrap();
        assert_eq!(std::fs::read(dir.join("e-1.sav")).unwrap(), whole);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
