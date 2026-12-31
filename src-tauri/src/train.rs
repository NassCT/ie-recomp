//! The train between Inazuma Eleven 1 and 2 (the engine's docs/features/STATION.md): what the Settings page says
//! of the other game, read as the engine reads it when it starts (`find_other` in its station.cpp).

use crate::cartridge::{versions, Version};
use crate::{game, paths::Paths, saves};
use std::time::SystemTime;

/// The cartridges with a train and the program that plays each, as the engine's `kLines`: European IE1 and French IE2.
const LINE: &[(&str, &str)] = &[("YEEF", "ie1"), ("YEEP", "ie1en"), ("YEEI", "ie1it"), ("YEES", "ie1es"), ("BEEF", "ie2"), ("BEBF", "ie2")];

fn exe_name(v: &Version) -> Option<String> {
    LINE.iter().find(|(code, _)| *code == v.code).map(|(_, exe)| format!("{exe}{}", std::env::consts::EXE_SUFFIX))
}

/// `none`: never a train for this cartridge. `game`: the other game is not prepared. `save`: it has no save yet.
/// `station`: the station of its save is still closed. `ready`: the train can leave.
pub fn other_game(d: &Paths, v: &Version) -> &'static str {
    if exe_name(v).is_none() {
        return "none";
    }
    let mut state = "game";
    let mut best: Option<(bool, SystemTime)> = None;
    for other in versions().iter().filter(|o| o.game != v.game) {
        let Some(exe) = exe_name(other) else { continue };
        let folder = d.game();
        if !folder.join(exe).is_file() || !folder.join(format!("{}.pak", other.stem)).is_file() {
            continue;
        }
        if best.is_none() {
            state = "save";
        }
        let name = game::current_save_of(&d.data, other).filter(|n| saves::valid_name(n)).unwrap_or_else(|| format!("{}.sav", other.stem));
        let path = d.saves().join(name);
        let Ok(data) = std::fs::read(&path) else { continue };
        let read = saves::read(&data);
        if !read.valid || read.empty || read.unknown || !saves::body_whole(&data) {
            continue;
        }
        let time = path.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        let rank = (other.code.as_bytes()[3] == v.code.as_bytes()[3], time);
        if best.is_none_or(|b| rank > b) {
            best = Some(rank);
            state = if station_open(&data, other.game == "ie2") { "ready" } else { "station" };
        }
    }
    state
}

/// The travel map's places in a save: 12 entries of 8 bytes a region (IE2's Tokyo is region 1); the station is number 6.
fn station_open(save: &[u8], ie2: bool) -> bool {
    let places = if ie2 { 0x4CC8 + 0xA4 + 12 * 8 } else { 0x4ABC + 0xA4 };
    save.get(places..places + 12 * 8).is_some_and(|all| all.chunks(8).any(|place| place[1] == 6))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cartridge::version_of;

    #[test]
    fn each_missing_piece_is_named() {
        let dir = std::env::temp_dir().join(format!("ie-train-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let d = Paths::single(dir.clone());
        std::fs::create_dir_all(d.saves()).unwrap();
        std::fs::create_dir_all(d.game()).unwrap();
        let v = |code| version_of(code).unwrap();
        let (ie1, ie2) = (v("YEEF"), v("BEEF"));
        assert_eq!(other_game(&d, v("BEEP")), "none", "the train was never tried there");
        assert_eq!(other_game(&d, v("AXGP")), "none");
        assert_eq!(other_game(&d, ie1), "game");
        std::fs::write(d.game().join(exe_name(ie2).unwrap()), b"").unwrap();
        assert_eq!(other_game(&d, ie1), "game", "the program alone is not the game");
        std::fs::write(d.game().join("ie2firestorm.pak"), b"").unwrap();
        assert_eq!(other_game(&d, ie1), "save");
        assert_eq!(other_game(&d, ie2), "game", "the way back has its own answer");
        let mut save = crate::saves::tests_save();
        std::fs::write(d.saves().join("ie2firestorm.sav"), &save[..100]).unwrap();
        assert_eq!(other_game(&d, ie1), "save", "a save cut short");
        std::fs::write(d.saves().join("ie2firestorm.sav"), &save).unwrap();
        assert_eq!(other_game(&d, ie1), "station");
        // The save the game's settings name, not the first one.
        save[0x4CC8 + 0xA4 + 12 * 8 + 8 + 1] = 6;
        std::fs::write(d.saves().join("second.sav"), &save).unwrap();
        assert_eq!(other_game(&d, ie1), "station");
        std::fs::write(d.data.join("ie2firestorm.ini"), "[game]\nsave = second.sav\n").unwrap();
        assert_eq!(other_game(&d, ie1), "ready");
        // Each region of the first game has its own program.
        std::fs::write(d.game().join("ie1en.pak"), b"").unwrap();
        std::fs::write(d.game().join(exe_name(ie1).unwrap()), b"").unwrap();
        assert_eq!(other_game(&d, ie2), "game", "the French program does not play the English game");
        std::fs::write(d.game().join(exe_name(v("YEEP")).unwrap()), b"").unwrap();
        assert_eq!(other_game(&d, ie2), "save");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
