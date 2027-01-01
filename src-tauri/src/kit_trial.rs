//! Whether the installed kit really plays: a kit can build every game and still crash when they start. The kit before is
//! kept until each prepared game has run with the new one, and is offered back after two failed starts in a row (never put
//! back without asking).
//!
//! Kept beside each kit (`kit.starts`), for the kit's version only: a new kit starts from nothing. `kit.skipped` names the
//! version the player went back from: it is not offered again, a later one is.

use crate::cartridge::Version;
use crate::paths::Paths;
use crate::updates::{kit3ds_dir, kit_dir, with_suffix};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A game that ends by itself before that did not really start.
const FAILED_START: Duration = Duration::from_secs(60);
/// A game closed by the player after that works with this kit...
const WORKS: Duration = Duration::from_secs(120);
/// ...and one that ended otherwise, after that: a frozen or black game would be closed by force sooner.
const RUNS: Duration = Duration::from_secs(600);
/// Failed starts in a row before the kit before is offered.
const PATIENCE: u32 = 2;

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
struct Starts {
    /// The kit these starts were made with.
    version: String,
    built: bool,
    /// The games (their files' stem) that ran with it.
    good: BTreeSet<String>,
    /// Failed starts in a row, per game.
    failed: BTreeMap<String, u32>,
}

/// A game that stopped right after it was started, for the window.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trouble {
    pub game_code: &'static str,
    /// Failed starts in a row.
    pub failures: u32,
    /// The kit in use.
    pub version: String,
    /// The kit that can come back.
    pub previous: Option<String>,
    /// The player has mods on for this game: the first thing to try without.
    pub mods: bool,
}

fn version_of(kit: &Path) -> Option<String> {
    Some(std::fs::read_to_string(kit.join("version.txt")).ok()?.trim().to_string()).filter(|v| !v.is_empty())
}

fn read(kit: &Path) -> Starts {
    let version = version_of(kit).unwrap_or_default();
    std::fs::read(with_suffix(kit, ".starts"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Starts>(&b).ok())
        .filter(|s| s.version == version)
        .unwrap_or(Starts { version, ..Starts::default() })
}

fn write(kit: &Path, s: &Starts) {
    let text = serde_json::to_vec_pretty(s).unwrap_or_default();
    if let Err(e) = crate::paths::write_whole(&with_suffix(kit, ".starts"), text) {
        eprintln!("[kit] {e}");
    }
}

/// A new kit took its place: nothing is known of it yet.
pub(crate) fn installed(kit: &Path) {
    write(kit, &Starts { version: version_of(kit).unwrap_or_default(), ..Starts::default() });
}

/// A game was built with `kit`.
pub(crate) fn built(kit: &Path) {
    let mut s = read(kit);
    if !s.built {
        s.built = true;
        write(kit, &s);
    }
}

/// `kit` is worth keeping when a newer one takes its place: it built a game, and none fails with it. One
/// installed by a launcher that kept no record (up to 0.1.35) is taken as good.
pub(crate) fn worth_keeping(kit: &Path) -> bool {
    if !with_suffix(kit, ".starts").exists() {
        return true;
    }
    let s = read(kit);
    !s.good.is_empty() || (s.built && s.failed.is_empty())
}

/// The version the player went back from: it is not offered again, nor those before it.
pub fn skipped(kit: &Path) -> Option<semver::Version> {
    crate::updates::parse_version(std::fs::read_to_string(with_suffix(kit, ".skipped")).ok()?.trim())
}

fn downloaded_kit(paths: &Paths, v: &Version) -> PathBuf {
    if v.is_3ds() { kit3ds_dir(paths) } else { kit_dir(paths) }
}

fn kit_in_use(paths: &Paths, v: &Version) -> PathBuf {
    if v.is_3ds() { crate::prepare_3ds::sdk_dir(paths) } else { crate::prepare::sdk_dir(paths) }
}

/// The games prepared on this computer that this kit plays.
fn prepared(paths: &Paths, v: &Version) -> Vec<&'static str> {
    let has = |x: &Version| {
        if x.is_3ds() { crate::prepare_3ds::stamp_file(paths, x).is_file() } else { crate::prepare::pak(paths, x).is_file() }
    };
    crate::cartridge::versions().iter().filter(|x| x.is_3ds() == v.is_3ds() && has(x)).map(|x| x.stem).collect()
}

/// A game started from the window has closed, `lasted` after its start, with this exit code.
pub fn ended(paths: &Paths, v: &'static Version, lasted: Duration, code: Option<i32>) -> Option<Trouble> {
    let used = kit_in_use(paths, v);
    ended_with(&downloaded_kit(paths, v), &used, &prepared(paths, v), v, lasted, code).map(|t| {
        let builtin = crate::mods::builtin_ids(&crate::mods::kit_mod_dirs(&used));
        Trouble { mods: crate::mods::list_for(&paths.data, v).iter().any(|m| m.enabled && !builtin.contains(&m.id)), ..t }
    })
}

/// `kit`: where the launcher puts the kits it downloads; `used`: the one that made the game, which may be another.
fn ended_with(kit: &Path, used: &Path, prepared: &[&str], v: &'static Version, lasted: Duration, code: Option<i32>) -> Option<Trouble> {
    let own = kit == used && (v.is_3ds() || crate::updates::dev_kit_source().is_none());
    let closed = matches!(code, Some(0 | crate::process::RESTART_CODE));
    if lasted >= if closed { WORKS } else { RUNS } {
        if own {
            let mut s = read(kit);
            if s.failed.remove(v.stem).is_some() | s.good.insert(v.stem.to_string()) {
                write(kit, &s);
            }
            if prepared.iter().all(|g| s.good.contains(*g)) {
                let _ = std::fs::remove_dir_all(with_suffix(kit, ".previous"));
            }
        }
        return None;
    }
    // Closed by the player, or a crash after a while: neither a good start nor a failed one.
    if closed || lasted >= FAILED_START {
        let mut s = read(kit);
        // It started: the failed ones are no longer in a row.
        if own && lasted >= FAILED_START && s.failed.remove(v.stem).is_some() {
            write(kit, &s);
        }
        return None;
    }
    if !own {
        return Some(Trouble { game_code: v.code, failures: 1, version: version_of(used).unwrap_or_default(), previous: None, mods: false });
    }
    let mut s = read(kit);
    let n = s.failed.entry(v.stem.to_string()).or_default();
    *n += 1;
    let failures = *n;
    write(kit, &s);
    let previous = version_of(&with_suffix(kit, ".previous")).filter(|p| failures >= PATIENCE && *p != s.version);
    Some(Trouble { game_code: v.code, failures, version: s.version, previous, mods: false })
}

/// A game the launcher started just before closing (« close on play »).
#[derive(Serialize, Deserialize)]
struct Left {
    game_code: String,
    log: PathBuf,
    /// Seconds since 1970.
    at: u64,
}

fn left_file(paths: &Paths) -> PathBuf {
    paths.local.join("left.json")
}

/// The launcher closes now and the game goes on alone: the next launcher looks at its log.
pub fn leaves(paths: &Paths, v: &Version, log: Option<&Path>) {
    let Some(log) = log else { return };
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    let left = Left { game_code: v.code.into(), log: log.into(), at };
    if let Err(e) = crate::paths::write_whole(&left_file(paths), serde_json::to_vec(&left).unwrap_or_default()) {
        eprintln!("[kit] {e}");
    }
}

/// How long a game ran and how it ended, by its log: as `ended` takes them.
fn how_it_ended(log: &Path, started: std::time::SystemTime) -> Option<(Duration, Option<i32>)> {
    let lasted = log.metadata().ok()?.modified().ok()?.duration_since(started).unwrap_or_default();
    let text = String::from_utf8_lossy(&std::fs::read(log).ok()?).into_owned();
    let last = &text[text.rfind("[session] start ").unwrap_or(0)..];
    let closed = last.rfind("[session] end ").is_some_and(|i| !last[i..].contains("reason: crash") && !last[i..].contains("reason: stopped without"));
    Some((lasted, closed.then_some(0)))
}

/// At startup: the game the last launcher left alone, once it has ended.
pub fn catch_up(paths: &Paths) -> Option<Trouble> {
    let file = left_file(paths);
    let left: Left = serde_json::from_slice(&std::fs::read(&file).ok()?).ok()?;
    let v = crate::cartridge::version_of(&left.game_code)?;
    let exe = if v.is_3ds() { crate::prepare_3ds::clockwork_exe(paths) } else {
        crate::prepare::exe_of(paths, crate::prepare::Sdk::open(crate::prepare::sdk_dir(paths)).as_ref(), v)
    };
    if crate::prepare::program_open(&exe) {
        return None; // still played
    }
    let _ = std::fs::remove_file(&file);
    let (lasted, code) = how_it_ended(&left.log, std::time::UNIX_EPOCH + Duration::from_secs(left.at))?;
    ended(paths, v, lasted, code)
}

/// The player goes back to the kit before, for the game `v`; its version. The games are then built again with it.
pub fn go_back(paths: &Paths, v: &Version) -> Result<String, String> {
    let _alone = crate::one_at_a_time::work(paths)?;
    go_back_to(&downloaded_kit(paths, v))
}

fn go_back_to(kit: &Path) -> Result<String, String> {
    let refused = version_of(kit);
    if !crate::updates::previous_kit_back(kit) {
        let there = with_suffix(kit, ".previous").exists();
        return Err(if there { crate::error::fail("updates.oldKitInUse").detail(kit.display()) } else { crate::error::fail("updates.noPrevious") }.into());
    }
    if let Some(r) = refused {
        if let Err(e) = crate::paths::write_whole(&with_suffix(kit, ".skipped"), format!("{r}\n")) {
            eprintln!("[kit] {e}");
        }
    }
    Ok(version_of(kit).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_secs(3);
    const LONG: Duration = Duration::from_secs(600);

    fn a_kit(dir: &Path, version: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("version.txt"), format!("{version}\n")).unwrap();
    }

    fn folder(name: &str) -> (PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("ie-trial-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let kit = d.join("kit");
        a_kit(&kit, "2");
        a_kit(&with_suffix(&kit, ".previous"), "1");
        (d, kit)
    }

    fn game(code: &str) -> &'static Version {
        crate::cartridge::version_of(code).unwrap()
    }

    #[test]
    fn two_failed_starts_offer_the_kit_before() {
        let (d, kit) = folder("back");
        let v = game("BEEF");
        let play = |lasted, code| ended_with(&kit, &kit, &[v.stem], v, lasted, code);
        let first = play(SOON, Some(1)).unwrap();
        assert_eq!((first.failures, first.version.as_str(), first.previous), (1, "2", None));
        assert_eq!(play(SOON, Some(0)), None, "closed by the player");
        let second = play(SOON, None).unwrap();
        assert_eq!((second.failures, second.previous.as_deref()), (2, Some("1")));
        assert!(!worth_keeping(&kit));
        assert_eq!(go_back_to(&kit).unwrap(), "1");
        assert_eq!(version_of(&kit).as_deref(), Some("1"));
        assert_eq!(std::fs::read_to_string(with_suffix(&kit, ".skipped")).unwrap(), "2\n");
        // The one that came back starts from nothing, and there is none before it.
        let again = play(SOON, None).unwrap();
        assert_eq!((again.failures, again.previous), (1, None));
        assert!(go_back_to(&kit).is_err());
        assert_eq!(version_of(&kit).as_deref(), Some("1"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_kit_before_stays_until_every_game_has_run() {
        let (d, kit) = folder("keep");
        let (fire, ie1) = (game("BEEF"), game("YEEF"));
        let previous = with_suffix(&kit, ".previous");
        built(&kit);
        let both = [fire.stem, ie1.stem];
        assert!(previous.exists(), "built is not played");
        ended_with(&kit, &kit, &both, fire, LONG, Some(0));
        assert!(previous.exists(), "the other game has not run yet");
        // The other one fails: the kit before is still there for it.
        ended_with(&kit, &kit, &both, ie1, SOON, None);
        assert!(ended_with(&kit, &kit, &both, ie1, SOON, None).unwrap().previous.is_some());
        ended_with(&kit, &kit, &both, ie1, LONG, None);
        assert!(!previous.exists());
        assert!(worth_keeping(&kit));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_game_that_starts_in_between() {
        let (d, kit) = folder("between");
        let v = game("BEEF");
        let play = |lasted, code| ended_with(&kit, &kit, &[v.stem], v, lasted, code);
        play(SOON, None);
        assert_eq!(play(Duration::from_secs(300), None), None, "closed by force: black or frozen?");
        assert!(with_suffix(&kit, ".previous").exists());
        assert_eq!(play(SOON, None).unwrap().failures, 1, "no longer in a row");
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// The launcher closes when the game starts: what became of it is read in its log at the next start.
    #[test]
    fn a_game_left_alone() {
        let (d, _) = folder("alone");
        let log = d.join("ie2firestorm.log");
        let left = |text: &str| {
            std::fs::write(&log, text).unwrap();
            how_it_ended(&log, std::time::SystemTime::now() - Duration::from_secs(5)).unwrap()
        };
        let (lasted, code) = left("[session] start  v1\n      9 10:00:00| [session] end  0h00m03s  9 frames  reason: window closed\n");
        assert_eq!((lasted.as_secs() / 10, code), (0, Some(0)));
        assert_eq!(left("[session] start  v1\n").1, None);
        assert_eq!(left("[session] start  v1\n[session] end  0h00m03s  9 frames  reason: crashed\n").1, None);
        // The end of a session before a restart is not this one's.
        assert_eq!(left("[session] end  0h00m03s  9 frames  reason: restart\n[session] start  v1\n").1, None);
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A kit beside the launcher, or given by a developer, is never replaced: nothing to go back to.
    #[test]
    fn a_kit_used_in_place() {
        let (d, kit) = folder("place");
        let used = d.join("sdk");
        a_kit(&used, "3");
        let v = game("BEEF");
        for _ in 0..3 {
            let t = ended_with(&kit, &used, &[v.stem], v, SOON, None).unwrap();
            assert_eq!((t.version.as_str(), t.previous), ("3", None));
        }
        assert!(ended_with(&kit, &used, &[v.stem], v, LONG, None).is_none());
        assert!(with_suffix(&kit, ".previous").exists());
        assert!(!with_suffix(&kit, ".starts").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
