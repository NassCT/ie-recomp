//! Several saves for an Inazuma Eleven 3 edition, as for the DS games. The 3DS engine plays the one
//! in `saves/<stem>/`; the others wait beside it in `saves/<stem>-<n>/`, laid out the same, and
//! everything that takes a save's name (editor, export, safety copies, cloud) works on them where
//! they are. Only Play moves folders: the save chosen takes the place of the one there, which takes
//! its name. What goes with a save moves with it: label, marks, origin, `backups/<name>/`.

use crate::cartridge::Version;
use crate::error::fail;
use crate::saves;
use std::path::{Path, PathBuf};

/// The names a save changed from and to, for what is written elsewhere (cloud.rs `relink`).
pub type Renames = Vec<(String, String)>;

/// The edition a save's name belongs to.
pub fn version_of_id(id: &str) -> Option<&'static Version> {
    crate::cartridge::versions().iter().find(|v| v.is_3ds() && v.game == "ie3" && is_id(v, id))
}

/// Whether `id` names a save of this edition: its stem, or its stem and a number.
pub fn is_id(v: &Version, id: &str) -> bool {
    id == v.stem || number(v, id).is_some()
}

fn number(v: &Version, id: &str) -> Option<u32> {
    let n = id.strip_prefix(v.stem)?.strip_prefix('-')?;
    (!n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())).then(|| n.parse().ok()).flatten()
}

/// The folders of an edition's saves: the one played first, then by number.
pub fn ids(dir: &Path, v: &Version) -> Vec<String> {
    let mut others: Vec<(u32, String)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir()) // a link to one too: a player may keep saves on another disk
        .filter_map(|e| {
            let name = e.file_name().to_str()?.to_string();
            Some((number(v, &name)?, name))
        })
        .collect();
    others.sort();
    let played = dir.join(v.stem).is_dir().then(|| v.stem.to_string());
    played.into_iter().chain(others.into_iter().map(|(_, n)| n)).collect()
}

/// A save with a game in it, damaged or not; a game never saved is none.
pub fn holds_game(folder: &Path, v: &Version) -> bool {
    let Some(file) = saves::find_ie3_save_file(folder, v.code) else { return false };
    let Ok(d) = std::fs::read(&file) else { return true };
    if d.len() >= saves::SAVE_SIZE && d.iter().all(|&b| b == 0) {
        return crate::save_repair::engine_has_ie3(&file); // a power cut, not a new game
    }
    let s = saves::read_ie3(&d);
    !(s.valid && s.empty && !s.unknown)
}

/// The saves with a game in them.
pub fn games(dir: &Path, v: &Version) -> Vec<String> {
    ids(dir, v).into_iter().filter(|id| holds_game(&dir.join(id), v)).collect()
}

/// The safety copies' folder, beside `saves/` (paths.rs).
fn backups_of(dir: &Path) -> PathBuf {
    dir.with_file_name("backups")
}

/// A name no save has, and no safety copy left by one.
pub fn free_id(dir: &Path, v: &Version) -> String {
    let backups = backups_of(dir);
    (1u32..).map(|n| format!("{}-{n}", v.stem)).find(|id| !dir.join(id).exists() && !backups.join(id).exists()).unwrap()
}

/// Anything of the game's in a save's folder, whatever state it is in.
pub(crate) fn has_save_files(folder: &Path, v: &Version) -> bool {
    let save = folder.join("save");
    let used = save.symlink_metadata().is_ok() && std::fs::read_dir(&save).map_or(true, |mut d| d.next().is_some());
    used || saves::find_ie3_save_file(folder, v.code).is_some()
}

/// Where a save that arrives goes (imported, put back): the edition's own folder while there is
/// nothing of a game in it, else beside. Never the edition's own while the game runs.
pub fn place_for_new(dir: &Path, v: &Version, running: bool) -> String {
    let own = dir.join(v.stem);
    // Safety copies of a folder removed by hand are another save's.
    let left = backups_of(dir).join(v.stem).is_dir() && !own.join(saves::IE3_SET_ASIDE).is_dir();
    if running || left || has_save_files(&own, v) {
        free_id(dir, v)
    } else {
        v.stem.to_string()
    }
}

/// The files beside a save's folder.
fn beside(folder: &Path) -> [PathBuf; 3] {
    [saves::label_of(folder), saves::marks_of(folder), saves::ie3_origin_of(folder)]
}

/// Gives a save another name, free: its safety copies, its folder and the files beside it. When one
/// cannot be moved, everything is put back: a label or marks left behind would become another save's.
fn rename(dir: &Path, from: &str, to: &str) -> std::io::Result<()> {
    for left in beside(&dir.join(to)) {
        match std::fs::remove_file(&left) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    let backups = backups_of(dir);
    let mut moves = vec![(dir.join(from), dir.join(to))];
    if backups.join(from).is_dir() {
        moves.insert(0, (backups.join(from), backups.join(to)));
    }
    moves.extend(beside(&dir.join(from)).into_iter().zip(beside(&dir.join(to))).filter(|(a, _)| a.is_file()));
    for (done, (a, b)) in moves.iter().enumerate() {
        if let Err(e) = std::fs::rename(a, b) {
            for (a, b) in moves[..done].iter().rev() {
                let _ = std::fs::rename(b, a);
            }
            return Err(e);
        }
    }
    Ok(())
}

fn no_files(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|d| d.flatten().all(|e| e.file_type().is_ok_and(|t| t.is_dir()) && no_files(&e.path())))
}

/// Puts a save in the edition's own folder, for the game; the one there takes its name. Not while
/// the game runs. When a folder cannot be moved, everything is put back.
pub fn activate(dir: &Path, v: &Version, id: &str) -> Result<Renames, String> {
    if !is_id(v, id) || !dir.join(id).is_dir() {
        return Err(fail("saves.notASave").with("id", id).into());
    }
    if id == v.stem {
        return Ok(Vec::new());
    }
    let failed = |e: std::io::Error| -> String { fail("saves.restoreFailed").with("id", id).detail(e).into() };
    let there = dir.join(v.stem);
    let mut out = Renames::new();
    let mut aside = None;
    // Safety copies alone go aside too: they are not the arriving save's.
    let copies = backups_of(dir).join(v.stem).is_dir();
    if copies || there.symlink_metadata().is_ok() {
        if copies {
            std::fs::create_dir_all(&there).map_err(failed)?;
        }
        if !copies && no_files(&there) {
            std::fs::remove_dir_all(&there).map_err(failed)?;
        } else {
            let name = free_id(dir, v);
            rename(dir, v.stem, &name).map_err(failed)?;
            aside = Some(name);
        }
    }
    if let Err(e) = rename(dir, id, v.stem) {
        if let Some(name) = &aside {
            let _ = rename(dir, name, v.stem);
        }
        return Err(failed(e));
    }
    if let Some(name) = aside {
        // The name just freed, so the numbers do not grow at each change.
        let last = if rename(dir, &name, id).is_ok() { id.to_string() } else { name };
        out.push((v.stem.to_string(), last));
    }
    out.push((id.to_string(), v.stem.to_string()));
    Ok(out)
}

/// Puts back what `activate` or `make_room` did, when what is written elsewhere could not follow.
pub fn undo(dir: &Path, v: &Version, renames: &Renames) {
    match renames.first() {
        Some((from, to)) if from == v.stem => {
            let _ = activate(dir, v, to);
        }
        Some((from, _)) => {
            let _ = rename(dir, v.stem, from);
        }
        None => {}
    }
}

/// Makes room for a new game: the save played last goes beside. Not while the game runs.
pub fn make_room(dir: &Path, v: &Version) -> Result<Renames, String> {
    let folder = dir.join(v.stem);
    if folder.symlink_metadata().is_ok() {
        // A link to a disk that is not there now: its save is not one never made.
        folder.metadata().map_err(|e| fail("fs.readFailed").with("path", folder.display()).detail(e))?;
    }
    if !holds_game(&folder, v) {
        return Ok(Vec::new()); // the game never saved there: used again, as on DS
    }
    let id = free_id(dir, v);
    rename(dir, v.stem, &id).map_err(|e| fail("saves.restoreFailed").with("id", v.stem).detail(e))?;
    Ok(vec![(v.stem.to_string(), id)])
}

/// What a game never saved, or a save deleted, left beside the edition's folder: not the new game's.
pub fn clear_never_saved(dir: &Path, v: &Version) {
    let folder = dir.join(v.stem);
    if !holds_game(&folder, v) {
        for f in beside(&folder) {
            let _ = std::fs::remove_file(f);
        }
        let _ = std::fs::remove_file(folder.join("achievements.json"));
    }
}

/// For a start outside the window (a game catalog): when the last new game was never saved, the most
/// recent save is played.
pub fn activate_latest(dir: &Path, v: &Version) -> Result<Renames, String> {
    if holds_game(&dir.join(v.stem), v) {
        return Ok(Vec::new());
    }
    let latest = saves::list_for(dir, v.code).into_iter().filter(|s| !s.summary.empty).max_by_key(|s| s.modified);
    latest.map_or(Ok(Vec::new()), |s| activate(dir, v, &s.id))
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let (t, dst) = (e.file_type()?, to.join(e.file_name()));
        if t.is_dir() {
            copy_tree(&e.path(), &dst)?;
        } else if t.is_file() {
            std::fs::copy(e.path(), &dst)?;
        }
    }
    Ok(())
}

/// Copies a save under a free name, with its achievements and marks; the saves deleted from its
/// folder stay with the first one.
pub fn duplicate(dir: &Path, v: &Version, id: &str) -> Result<String, String> {
    let from = dir.join(id);
    if !is_id(v, id) || !holds_game(&from, v) {
        return Err(fail("saves.notASave").with("id", id).into());
    }
    let new = free_id(dir, v);
    let to = dir.join(&new);
    let copied = std::fs::create_dir_all(&to).and_then(|()| {
        for e in std::fs::read_dir(&from)? {
            let e = e?;
            if e.file_name() == saves::IE3_SET_ASIDE {
                continue;
            }
            let dst = to.join(e.file_name());
            if e.file_type()?.is_dir() {
                copy_tree(&e.path(), &dst)?;
            } else {
                std::fs::copy(e.path(), dst)?;
            }
        }
        for (a, b) in beside(&from).iter().zip(beside(&to)) {
            if a.is_file() {
                std::fs::copy(a, b)?;
            }
        }
        Ok(())
    });
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&to);
        for f in beside(&to) {
            let _ = std::fs::remove_file(f);
        }
        return Err(fail("saves.copyFailed").detail(e).into());
    }
    saves::number_the_copy(&saves::list_for(dir, v.code), &from, &to, id)?;
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn setup(name: &str) -> (Tmp, PathBuf, &'static Version) {
        let root = std::env::temp_dir().join(format!("ie-saves3ds-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("saves");
        std::fs::create_dir_all(&dir).unwrap();
        (Tmp(root), dir, crate::cartridge::version_of("AXGP").unwrap())
    }

    /// A save of `n` seconds, with everything that goes with one.
    fn put(dir: &Path, id: &str, n: u32) -> Vec<u8> {
        let data = saves::tests_save_ie3(n);
        let f = dir.join(id);
        std::fs::create_dir_all(f.join("save")).unwrap();
        std::fs::write(f.join("save/ina3O_save.dat"), &data).unwrap();
        std::fs::write(f.join("achievements.json"), id).unwrap();
        for side in beside(&f) {
            std::fs::write(side, id).unwrap();
        }
        let copy = backups_of(dir).join(id).join("1");
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::write(copy.join("of"), id).unwrap();
        data
    }

    /// The save at `at` is the one put as `was`, with everything of its own.
    fn is(dir: &Path, at: &str, was: &str) -> bool {
        let f = dir.join(at);
        let reads = |p: &Path| std::fs::read_to_string(p).unwrap_or_default() == was;
        reads(&f.join("achievements.json")) && beside(&f).iter().all(|p| reads(p)) && reads(&backups_of(dir).join(at).join("1/of"))
    }

    #[test]
    fn names_of_an_edition() {
        let v = crate::cartridge::version_of("AXGP").unwrap();
        assert!(["ie3ogre", "ie3ogre-1", "ie3ogre-20"].iter().all(|id| is_id(v, id)));
        assert!(["ie3ogre-", "ie3ogre-0", "ie3ogre-01", "ie3ogre-+1", "ie3ogre-esit", "ie3ogre-esit-1", "ie3bomb", "ie3ogre-1/.."].iter().all(|id| !is_id(v, id)));
        assert_eq!(version_of_id("ie3ogre-esit-2").unwrap().code, "AXGZ");
    }

    #[test]
    fn playing_another_save_swaps_the_two() {
        let (_t, dir, v) = setup("swap");
        let first = put(&dir, "ie3ogre", 60);
        let second = put(&dir, "ie3ogre-3", 120);
        assert_eq!(ids(&dir, v), ["ie3ogre", "ie3ogre-3"]);
        assert!(activate(&dir, v, "ie3ogre").unwrap().is_empty());
        let renames = activate(&dir, v, "ie3ogre-3").unwrap();
        assert_eq!(renames, [("ie3ogre".to_string(), "ie3ogre-3".to_string()), ("ie3ogre-3".to_string(), "ie3ogre".to_string())]);
        assert_eq!(std::fs::read(dir.join("ie3ogre/save/ina3O_save.dat")).unwrap(), second);
        assert_eq!(std::fs::read(dir.join("ie3ogre-3/save/ina3O_save.dat")).unwrap(), first);
        assert!(is(&dir, "ie3ogre", "ie3ogre-3") && is(&dir, "ie3ogre-3", "ie3ogre"));
        assert_eq!(ids(&dir, v).len(), 2, "no name left over");
        undo(&dir, v, &renames);
        assert!(is(&dir, "ie3ogre", "ie3ogre") && is(&dir, "ie3ogre-3", "ie3ogre-3"));
        for bad in ["ie3ogre-9", "ie3bomb", "../saves/ie3ogre-3", ""] {
            assert!(activate(&dir, v, bad).is_err());
        }
        assert!(is(&dir, "ie3ogre", "ie3ogre"));
    }

    #[test]
    fn a_new_game_keeps_the_others() {
        let (_t, dir, v) = setup("new");
        assert!(make_room(&dir, v).unwrap().is_empty());
        put(&dir, "ie3ogre", 60);
        let renames = make_room(&dir, v).unwrap();
        assert!(is(&dir, "ie3ogre-1", "ie3ogre") && !dir.join("ie3ogre").exists());
        undo(&dir, v, &renames);
        assert!(is(&dir, "ie3ogre", "ie3ogre") && !dir.join("ie3ogre-1").exists());
        make_room(&dir, v).unwrap();
        // The game started and left without saving: used again, and a catalog plays the last save.
        std::fs::create_dir_all(dir.join("ie3ogre/save")).unwrap();
        std::fs::write(dir.join("ie3ogre/save/ina3O_save.dat"), vec![0u8; saves::SAVE_SIZE]).unwrap();
        assert!(make_room(&dir, v).unwrap().is_empty());
        assert_eq!(games(&dir, v), ["ie3ogre-1"]);
        activate_latest(&dir, v).unwrap();
        assert!(is(&dir, "ie3ogre", "ie3ogre"));
        assert_eq!(games(&dir, v), ["ie3ogre"]);
        // A damaged save is not a game never saved: it is kept.
        std::fs::write(dir.join("ie3ogre/save/ina3O_save.dat"), [1u8; 40]).unwrap();
        assert_eq!(make_room(&dir, v).unwrap().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_new_game_waits_for_the_disk_of_the_linked_save() {
        let (_t, dir, v) = setup("away");
        std::os::unix::fs::symlink(dir.join("sd-card"), dir.join("ie3ogre")).unwrap();
        assert!(make_room(&dir, v).is_err());
        assert!(dir.join("ie3ogre").symlink_metadata().is_ok());
    }

    #[test]
    fn a_copy_leaves_the_deleted_saves_behind() {
        let (_t, dir, v) = setup("copy");
        let data = put(&dir, "ie3ogre", 60);
        for side in beside(&dir.join("ie3ogre")) {
            std::fs::write(side, "{}").unwrap();
        }
        std::fs::create_dir_all(dir.join("ie3ogre/save-backups/20240229-120000/save")).unwrap();
        assert_eq!(duplicate(&dir, v, "ie3ogre").unwrap(), "ie3ogre-1");
        assert_eq!(duplicate(&dir, v, "ie3ogre-1").unwrap(), "ie3ogre-2");
        assert_eq!(std::fs::read(dir.join("ie3ogre-2/save/ina3O_save.dat")).unwrap(), data);
        assert!(!dir.join("ie3ogre-1/save-backups").exists());
        let copies: Vec<_> = saves::list_for(&dir, v.code).into_iter().map(|s| (s.id, s.label.copy)).collect();
        assert!(copies.contains(&("ie3ogre-1".into(), Some(1))) && copies.contains(&("ie3ogre-2".into(), Some(2))));
        assert!(duplicate(&dir, v, "ie3ogre-7").is_err());
    }

    #[test]
    fn copies_left_without_a_folder_stay_out_of_another_save() {
        let (_t, dir, v) = setup("left");
        put(&dir, "ie3ogre", 60);
        put(&dir, "ie3ogre-1", 120);
        std::fs::remove_dir_all(dir.join("ie3ogre")).unwrap();
        assert_eq!(place_for_new(&dir, v, false), "ie3ogre-2");
        activate(&dir, v, "ie3ogre-1").unwrap();
        assert!(is(&dir, "ie3ogre", "ie3ogre-1"));
        assert_eq!(std::fs::read_to_string(backups_of(&dir).join("ie3ogre-1/1/of")).unwrap(), "ie3ogre");
    }

    #[test]
    fn a_file_that_cannot_move_puts_everything_back() {
        let (_t, dir, _) = setup("stuck");
        put(&dir, "ie3ogre", 60);
        // A folder where the marks should go.
        std::fs::create_dir_all(saves::marks_of(&dir.join("ie3ogre-1"))).unwrap();
        assert!(rename(&dir, "ie3ogre", "ie3ogre-1").is_err());
        assert!(is(&dir, "ie3ogre", "ie3ogre"));
    }

    #[test]
    fn a_save_put_back_beside_leaves_its_date() {
        let (_t, dir, v) = setup("beside");
        put(&dir, "ie3ogre", 60);
        saves::remove_3ds(&dir, "ie3ogre").unwrap();
        let first = saves::list_deleted_3ds(&dir, v)[0].id.clone();
        assert!(saves::last_deleted_3ds(&dir, &first));
        put(&dir, "ie3ogre", 120);
        saves::remove_3ds(&dir, "ie3ogre").unwrap();
        assert!(!saves::last_deleted_3ds(&dir, &first), "the cloud link is the second one's");
        put(&dir, "ie3ogre", 180);
        assert_eq!(saves::restore_3ds(&dir, v, &first, false).unwrap(), "ie3ogre-1");
        assert!(dir.join(first.replace('/', "/save-backups/")).is_dir());
        assert_eq!(saves::list_deleted_3ds(&dir, v).len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_kept_on_another_disk_is_listed() {
        let (t, dir, v) = setup("link");
        put(&dir, "ie3ogre", 60);
        std::fs::rename(dir.join("ie3ogre"), t.0.join("disk")).unwrap();
        std::os::unix::fs::symlink(t.0.join("disk"), dir.join("ie3ogre")).unwrap();
        assert_eq!(games(&dir, v), ["ie3ogre"]);
        make_room(&dir, v).unwrap();
        assert_eq!(games(&dir, v), ["ie3ogre-1"]);
        activate(&dir, v, "ie3ogre-1").unwrap();
        assert_eq!(games(&dir, v), ["ie3ogre"]);
    }
}
