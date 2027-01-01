//! The randomizer of Inazuma Eleven 3 (roadmap 7.6 and 4.3, Mods › Randomizer): a seed and options make a data mod (`mods/randomizer-<stem>-<seed>/`) from the player's own 3DS cartridge.
//!
//! Its first four options (elements, techniques, stats, power) are a port of `randomize` of the 3DS engine's `tools/ie3_data.py` (its `docs/IE3-DATA.md`), so that
//! players need no Python: for the same cartridge, seed and options it writes the same tables, byte
//! for byte. A seed that is a whole number (`42`) seeds Python's `random.Random(42)`, as the tool's
//! `--seed 42`; any other text seeds `random.Random("text")`. The numbers are drawn as Python draws
//! them (`randomizer::PyRandom`: `choice`, `uniform`, `round` half to even).
//!
//! What changes (the tool's rules): players keep their names and positions; each one-player special
//! technique is swapped for another of the same kind (a keeper keeps catches) with no repeat, at the
//! same learning level; elements are drawn again; FP, TP and the seven stats move by −20 % to +25 %
//! (level 1 and level 99 together); techniques' power by −15 % to +20 %.
//!
//! The others are those of Inazuma Eleven 1 and 2 (`randomizer.rs`, same rules), each with a generator of its
//! own (`section`), so that they leave the first four as they are (but for « same element » and « chaos techniques »,
//! which change what the techniques are drawn from). What is different here:
//! - **opponents**: the players whom the scenes of a match name (`Play::named_in_scenes`) stay in their team: without
//!   one of them the game stops. So do the player's own (`OURS`), and a team whose scenes are not known is not changed;
//! - **what recruits ask for**: a transfer names a line of `HeadhuntData.dat`, one line for many players (all of them
//!   in Team Ogre Attacks!): they are spread over lines that no one uses.
//!
//! One difference, checked against the cartridge: power is the byte at `command.dat` 0x06 (at most
//! 150 in the game); 0x07 is another field, not zero on 40 techniques (34 to 38 on the five « … Plus »
//! skills, one each), kept here. The tool of 2026-12-22 still reads both bytes as one number, so its
//! mod differs on those 40 techniques until it is fixed the same way.
//!
//! The mod holds whole tables of the player's cartridge (`include/<lang>/<tree>/data_iz/logic/…`,
//! as the editor's): it is for their computer, not for sharing. The spoiler (what changed) goes to
//! `randomizer/<mod id>.spoiler.txt`, out of the mod, read only when the player asks.

use crate::editor::{self, Match, Shop};
use crate::editor_3ds::{
    copy_lang, fit_stages, stat_byte, stat_raw, table_path, team_of, u16_at, write_file, Edited, Team, Units, CMD_ELEMENT, CMD_PARTNERS, CMD_POWER, ELEMENT_OFFSET, STAT_CURVES,
    STAT_PAIRS, STAT_RECORD, STAT_TECHS, TEAM_CAPTAIN, TEAM_FORMATION, TEAM_KIT, TEAM_PLACES, TEAM_RECORD,
};
use crate::editor_3ds_tables::{small, PlayData, PlayEdits, SHOP_ITEMS};
use crate::error::fail;
use crate::randomizer::{self, clean_seed, Changed, Generated, PyRandom};
use crate::save_edit::{IE3_COMMAND_NAME_IDX_OFFSET, IE3_COMMAND_RECORD, IE3_COMMAND_STR_RECORD, IE3_UNIT_RECORD};
use crate::saves::from_eu_text;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

const POSITION_OFFSET: usize = 0x5D;
const ELEMENTS: [&str; 4] = ["wind", "wood", "fire", "earth"];
const POSITIONS: [(u8, &str); 4] = [(2, "GK"), (4, "DF"), (6, "MF"), (8, "FW")];

/// command.dat 0x00 of the keepers' techniques.
const CATCH: u8 = 8;
/// The teams of the player: Inazuma National, its two halves of the trials, the street team.
const OURS: [u16; 4] = [1, 16, 17, 320];
/// The team whose kit the player's wears.
const NATIONAL: u16 = 1;
/// `usearch.dat`: the player (0x24), the price line (0x26), the way to recruit (0x2B).
const SEARCH: usize = 44;
const TRANSFER: u8 = 0x12;
/// The price lines a transfer can have; those of the relations map (201) and beyond are something else.
const PRICE_LINES: std::ops::RangeInclusive<u8> = 1..=199;
/// How many prices the players of one line are spread over.
const PRICES: usize = 12;

/// The options: the tool's four, then those of Inazuma Eleven 1 and 2 (off in the mods made before they came).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Options {
    pub elements: bool,
    pub techniques: bool,
    pub stats: bool,
    pub power: bool,
    #[serde(default = "off")]
    pub same_element: bool,
    #[serde(default = "off")]
    pub opponents: bool,
    #[serde(default = "off")]
    pub keep_captains: bool,
    #[serde(default = "off")]
    pub formations: bool,
    #[serde(default = "off")]
    pub kits: bool,
    #[serde(default = "off")]
    pub shops: bool,
    #[serde(default = "off")]
    pub recruits: bool,
    #[serde(default = "off")]
    pub recruit_costs: bool,
    #[serde(default = "off")]
    pub chaos_techniques: bool,
    #[serde(default = "off")]
    pub chaos_opponents: bool,
    #[serde(default = "off")]
    pub chaos_levels: bool,
    #[serde(default = "off")]
    pub chaos_kits: bool,
}

fn off() -> bool {
    false
}

impl Default for Options {
    fn default() -> Options {
        Options {
            elements: true,
            techniques: true,
            stats: true,
            power: true,
            same_element: false,
            opponents: true,
            keep_captains: true,
            formations: true,
            kits: true,
            shops: true,
            recruits: true,
            recruit_costs: true,
            chaos_techniques: false,
            chaos_opponents: false,
            chaos_levels: false,
            chaos_kits: false,
        }
    }
}

impl Options {
    fn named(&self) -> [(&'static str, bool); 16] {
        [
            ("elements", self.elements),
            ("techniques", self.techniques),
            ("stats", self.stats),
            ("power", self.power),
            ("same_element", self.same_element),
            ("opponents", self.opponents),
            ("keep_captains", self.keep_captains),
            ("formations", self.formations),
            ("kits", self.kits),
            ("shops", self.shops),
            ("recruits", self.recruits),
            ("recruit_costs", self.recruit_costs),
            ("chaos_techniques", self.chaos_techniques),
            ("chaos_opponents", self.chaos_opponents),
            ("chaos_levels", self.chaos_levels),
            ("chaos_kits", self.chaos_kits),
        ]
    }

    /// "seed 42, default options" or "seed 42, no elements, chaos_levels".
    pub fn summary(&self, seed: &str) -> String {
        let changed = self.named().into_iter().zip(Options::default().named()).filter(|(a, b)| a != b);
        let list: Vec<String> = changed.map(|((k, on), _)| format!("{}{k}", if on { "" } else { "no " })).collect();
        if list.is_empty() {
            format!("seed {seed}, default options")
        } else {
            format!("seed {seed}, {}", list.join(", "))
        }
    }
}

/// Python's `int(seed)` when the seed is a whole number (sign and digits), else None.
fn whole_number(seed: &str) -> Option<u128> {
    let digits = seed.strip_prefix(['+', '-']).unwrap_or(seed);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The generator the tool uses for a seed: `random.Random(int(seed))` for a whole number (Python
/// seeds with its absolute value), `random.Random(seed)` for any other text.
pub fn rng(seed: &str) -> PyRandom {
    match whole_number(seed) {
        Some(n) => PyRandom::from_int(n),
        None => PyRandom::new(seed),
    }
}

/// A generator of its own for each of the options the tool does not have.
fn section(seed: &str, name: &str) -> PyRandom {
    PyRandom::new(&format!("ie3-randomizer/{}/{seed}/{name}", randomizer::VERSION))
}

/// What the tool's `randomize` gives for one player.
#[derive(Debug, Default, Clone, PartialEq)]
struct PlayerEdit {
    id: u16,
    element: Option<u8>,
    techniques: Option<[u16; 4]>,
    /// (unitstat.dat offset, value).
    stats: Vec<(usize, u8)>,
}

/// What the tool's `randomize` gives for one technique.
#[derive(Debug, Default, Clone, PartialEq)]
struct TechEdit {
    id: u16,
    element: Option<u8>,
    /// `command.dat` 0x06, one byte (0x07 is another field, kept).
    power: Option<u8>,
}

/// The changes of a seed, and the spoiler's lines.
#[derive(Debug, Default)]
pub struct Run {
    players: Vec<PlayerEdit>,
    techniques: Vec<TechEdit>,
    /// Teams: (`team.pkb` offset, value).
    teams: Vec<(usize, u16)>,
    /// Shops and matches.
    play: PlayEdits,
    /// `usearch.dat`, whose lines each language has in its own order: the player → the price line.
    price_lines: HashMap<u16, u8>,
    /// `HeadhuntData.dat`: (line, level, points).
    prices: Vec<(u8, u16, u16)>,
    pub spoiler: Vec<String>,
}

/// Python's `round(x)`: half to even.
fn py_round(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// The tool's `randomize` on the tables of the base language (English if the cartridge has it,
/// else the first of `ie3_lang_order`): the same draws, in the same order.
pub fn randomize(units: &Units, seed: &str, opt: &Options) -> Result<Run, String> {
    let Some((lang, unit)) = copy_lang(&units.copies, Some("en")) else { return Err(fail("editor.ie3Tables").into()) };
    let stat: &[u8] = units.stats.iter().find(|(l, _)| l == lang).map(|(_, t)| t.as_slice()).unwrap_or_default();
    let cmd: &[u8] = units.commands.iter().find(|(l, _)| l == lang).map(|(_, t)| t.as_slice()).unwrap_or_default();
    let strs: &[u8] = units.strs.iter().find(|(l, _)| l == lang).map(|(_, t)| t.as_slice()).unwrap_or_default();
    let mut r = rng(seed);

    // The tool's `solo`: special techniques with a name, played alone, in record order.
    let name_at = |rec: &[u8]| -> Option<usize> {
        let at = u16_at(rec, IE3_COMMAND_NAME_IDX_OFFSET) as usize * IE3_COMMAND_STR_RECORD;
        (strs.get(at).is_some_and(|&b| b != 0)).then_some(at)
    };
    let tech_name = |id: u16| -> String {
        let Some(rec) = cmd.get(id as usize * IE3_COMMAND_RECORD..(id as usize + 1) * IE3_COMMAND_RECORD) else { return format!("#{id}") };
        name_at(rec).map(|at| from_eu_text(&strs[at..(at + IE3_COMMAND_STR_RECORD).min(strs.len())])).unwrap_or_else(|| format!("#{id}"))
    };
    let mut solo: Vec<(u16, &[u8])> = Vec::new();
    for (id, rec) in cmd.chunks_exact(IE3_COMMAND_RECORD).enumerate() {
        if (5..=9).contains(&rec[0]) && name_at(rec).is_some() && rec[CMD_PARTNERS] == 0 {
            solo.push((id as u16, rec));
        }
    }
    let mut by_kind: HashMap<u8, Vec<u16>> = HashMap::new();
    for (id, rec) in &solo {
        by_kind.entry(rec[0]).or_default().push(*id);
    }
    let kind_of: HashMap<u16, u8> = solo.iter().map(|(id, rec)| (*id, rec[0])).collect();

    let mut run = Run::default();
    let swapped = if opt.recruits { swapped_stats(units, unit, stat, lang, seed) } else { HashMap::new() };
    let techniques = opt.techniques || opt.chaos_techniques;
    let element_of: HashMap<u16, u8> = solo.iter().map(|(id, rec)| (*id, rec[CMD_ELEMENT])).collect();
    let catches = by_kind.get(&CATCH).cloned().unwrap_or_default();
    let others: Vec<u16> = solo.iter().filter(|(_, rec)| rec[0] != CATCH).map(|(id, _)| *id).collect();
    run.spoiler.push("[players]".into());
    for (i, rec) in unit.chunks_exact(IE3_UNIT_RECORD).enumerate() {
        let Some(&(_, pos)) = POSITIONS.iter().find(|(p, _)| *p == rec[POSITION_OFFSET] >> 4) else { continue };
        if rec[0] == 0 {
            continue;
        }
        let st = stat.get(i * STAT_RECORD..(i + 1) * STAT_RECORD);
        let mut e = PlayerEdit { id: i as u16, ..Default::default() };
        if opt.elements {
            e.element = Some(1 + r.below(ELEMENTS.len()) as u8);
        }
        if let (true, Some(st)) = (techniques, st) {
            let old: Vec<u16> = STAT_TECHS.iter().map(|&(lo, hi, _)| stat_byte(st[lo]) as u16 | (stat_byte(st[hi]) as u16) << 8).collect();
            let mut taken: HashSet<u16> = old.iter().copied().collect();
            let mut new = [0u16; 4];
            for (k, t) in old.iter().enumerate() {
                let same = match kind_of.get(t) {
                    Some(&CATCH) => Some(&catches),
                    Some(_) if opt.chaos_techniques => Some(&others),
                    kind => kind.and_then(|kind| by_kind.get(kind)),
                };
                let fits = |x: &u16| !taken.contains(x) && (!opt.same_element || opt.chaos_techniques || element_of[x] == element_of[t]);
                let pool: Vec<u16> = same.map(|v| v.iter().copied().filter(fits).collect()).unwrap_or_default();
                new[k] = if pool.is_empty() {
                    *t
                } else {
                    let pick = *r.choice(&pool);
                    taken.insert(pick);
                    pick
                };
            }
            e.techniques = Some(new);
        }
        // The stats of another recruit, when they are exchanged.
        let from = swapped.get(&(i as u16)).and_then(|&j| stat.get(j as usize * STAT_RECORD..(j as usize + 1) * STAT_RECORD));
        if let Some(from) = from {
            e.stats.extend(STAT_CURVES.iter().map(|&o| (o, stat_byte(from[o]))));
            if !opt.stats {
                e.stats.extend(STAT_PAIRS.iter().flat_map(|&(a, b)| [a, b]).map(|o| (o, stat_byte(from[o]))));
            }
        }
        if let (true, Some(st)) = (opt.stats, from.or(st)) {
            for &(a, b) in &STAT_PAIRS {
                let f = r.uniform(0.8, 1.25);
                for o in [a, b] {
                    let v = stat_byte(st[o]);
                    if v > 0 {
                        e.stats.push((o, py_round(v as f64 * f).clamp(1, 255) as u8));
                    } else if from.is_some() {
                        e.stats.push((o, 0));
                    }
                }
            }
        }
        if e.element.is_some() || e.techniques.is_some() || !e.stats.is_empty() {
            let mut line = format!("{} ({pos})", from_eu_text(&rec[..28]));
            if let Some(el) = e.element {
                line += &format!(": {}", ELEMENTS[el as usize - 1]);
            }
            if let Some(ts) = e.techniques {
                let names: Vec<String> = ts.iter().filter(|&&t| t != 0).map(|&t| tech_name(t)).collect();
                line += &format!(" · {}", names.join(", "));
            }
            if let Some(&j) = swapped.get(&(i as u16)) {
                line += &format!(" · stats of {}", from_eu_text(&unit[j as usize * IE3_UNIT_RECORD..][..28]));
            }
            run.spoiler.push(line);
            run.players.push(e);
        }
    }
    if opt.power || opt.elements {
        run.spoiler.push("[techniques]".into());
        for (id, rec) in &solo {
            let mut e = TechEdit { id: *id, ..Default::default() };
            if opt.elements && (1..=4).contains(&rec[CMD_ELEMENT]) {
                e.element = Some(1 + r.below(ELEMENTS.len()) as u8);
            }
            let power = rec[CMD_POWER];
            if opt.power && power != 0 {
                e.power = Some(py_round(power as f64 * r.uniform(0.85, 1.2)).clamp(1, 0xFF) as u8);
            }
            if e.element.is_some() || e.power.is_some() {
                let mut line = tech_name(*id);
                if let Some(el) = e.element {
                    line += &format!(": {}", ELEMENTS[el as usize - 1]);
                }
                if let Some(p) = e.power {
                    line += &format!(", power {power} -> {p}");
                }
                run.spoiler.push(line);
                run.techniques.push(e);
            }
        }
    }
    others_of(units, lang, unit, stat, seed, opt, &mut run)?;
    Ok(run)
}

/// A player as the options about teams and recruits see one.
struct Field {
    uid: u16,
    position: u8,
    /// The seven stats at level 99, added: their strength.
    rating: u32,
    name: String,
}

/// The players on the field (with a name and a position), by record.
fn field(units: &Units, unit: &[u8], stat: &[u8]) -> BTreeMap<u16, Field> {
    let one = |(i, rec): (usize, &[u8])| {
        let position = rec[POSITION_OFFSET] >> 4;
        let st = stat.get(i * STAT_RECORD..(i + 1) * STAT_RECORD)?;
        let uid = units.uids.get(i * 2..i * 2 + 2).map(|b| u16_at(b, 0)).filter(|&u| u != 0)?;
        (rec[0] != 0 && POSITIONS.iter().any(|p| p.0 == position)).then(|| {
            (i as u16, Field { uid, position, rating: STAT_PAIRS[2..].iter().map(|&(_, b)| stat_byte(st[b]) as u32).sum(), name: from_eu_text(&rec[..28]) })
        })
    };
    unit.chunks_exact(IE3_UNIT_RECORD).enumerate().filter_map(one).collect()
}

fn teams(units: &Units, lang: &str) -> Vec<Team> {
    let table = copy_lang(&units.teams, Some(lang)).map_or(&[][..], |(_, t)| t.as_slice());
    table.chunks_exact(TEAM_RECORD).enumerate().map(|(i, r)| team_of(r, i as u16)).collect()
}

/// The player's own.
fn ours(teams: &[Team]) -> HashSet<u16> {
    teams.iter().filter(|t| OURS.contains(&t.number)).flat_map(|t| t.places.iter().map(|p| p[0])).filter(|&u| u != 0).collect()
}

/// The recruits who take the stats of another one of their position: record → record. Some lines of the
/// game's search name a player without any stat: nobody takes those.
fn swapped_stats(units: &Units, unit: &[u8], stat: &[u8], lang: &str, seed: &str) -> HashMap<u16, u16> {
    let search = copy_lang(&units.play.search, Some(lang)).map_or(&[][..], |(_, t)| t.as_slice());
    let ours = ours(&teams(units, lang));
    let recruits: HashSet<u16> = search.chunks_exact(SEARCH).map(|l| u16_at(l, 0x24)).filter(|u| *u != 0 && !ours.contains(u)).collect();
    let field = field(units, unit, stat);
    let mut r = section(seed, "recruits");
    let mut out = HashMap::new();
    for (position, _) in POSITIONS {
        let group: Vec<u16> = field.iter().filter(|(_, p)| p.position == position && p.rating > 0 && recruits.contains(&p.uid)).map(|(&i, _)| i).collect();
        let mut from = group.clone();
        r.shuffle(&mut from);
        out.extend(group.into_iter().zip(from).filter(|(a, b)| a != b));
    }
    out
}

/// The options the tool does not have, but for the techniques and stats: teams, shops, matches, recruits.
fn others_of(units: &Units, lang: &str, unit: &[u8], stat: &[u8], seed: &str, opt: &Options, run: &mut Run) -> Result<(), String> {
    let teams = teams(units, lang);
    let data = units.play.data(&PlayEdits::default(), &units.teams, Some(lang))?;
    if opt.opponents || opt.chaos_opponents {
        run.spoiler.push("[opponents]".into());
        opponents(units, &data.matches, &teams, &field(units, unit, stat), opt, &mut section(seed, "opponents"), run);
    }
    let numbers: HashSet<u16> = data.matches.iter().map(|m| m.opponent).filter(|n| !OURS.contains(n)).collect();
    let rivals: Vec<&Team> = teams.iter().filter(|t| numbers.contains(&t.number)).collect();
    if opt.formations {
        run.spoiler.push("[formations]".into());
        let allowed = eleven_a_side(&data);
        let mut r = section(seed, "formations");
        for t in &rivals {
            // A match of four takes its formation from the rule, not from the team.
            if allowed.contains(&t.formation) && !data.matches.iter().any(|m| m.opponent == t.number && small(m.rule)) {
                let f = *r.choice(&allowed);
                if f != t.formation {
                    run.teams.push((t.id as usize * TEAM_RECORD + TEAM_FORMATION, f));
                    run.spoiler.push(format!("{} ({}): {} ({f})", t.name, t.id, data.formations[f as usize - 1]));
                }
            }
        }
    }
    if opt.kits || opt.chaos_kits {
        run.spoiler.push("[kits]".into());
        let mut r = section(seed, "kits");
        let national = |t: &&Team| t.number == NATIONAL;
        let own: HashSet<u16> = teams.iter().filter(national).map(|t| t.kit).collect();
        let kits: Vec<u16> = rivals.iter().map(|t| t.kit).filter(|k| *k != 0 && !own.contains(k)).collect::<BTreeSet<_>>().into_iter().collect();
        let mut targets: Vec<&Team> = if opt.chaos_kits { teams.iter().filter(national).collect() } else { Vec::new() };
        if opt.kits {
            targets.extend(&rivals);
        }
        for t in targets.into_iter().filter(|t| t.kit != 0 && !kits.is_empty()) {
            let k = *r.choice(&kits);
            if k != t.kit {
                run.teams.push((t.id as usize * TEAM_RECORD + TEAM_KIT, k));
                run.spoiler.push(format!("{} ({}): kit {k}", t.name, t.id));
            }
        }
    }
    if opt.shops {
        run.spoiler.push("[shops]".into());
        shops(&data, &mut section(seed, "shops"), run);
    }
    if opt.recruit_costs {
        run.spoiler.push("[recruit costs]".into());
        recruit_costs(units, lang, &mut section(seed, "recruit_costs"), run);
    }
    if opt.chaos_levels {
        run.spoiler.push("[levels]".into());
        let mut r = section(seed, "levels");
        let names: HashMap<u16, &str> = data.team_numbers.iter().map(|(n, name)| (*n, name.as_str())).collect();
        for m in data.matches.iter().filter(|m| m.level != 0) {
            let level = py_round(m.level as f64 * r.uniform(0.7, 1.3)).clamp(1, 99) as u8;
            if level != m.level {
                run.play.matches.push(Match { level, ..m.clone() });
                run.spoiler.push(format!("match {} ({}): level {} -> {level}", m.id, names.get(&m.opponent).unwrap_or(&""), m.level));
            }
        }
    }
    Ok(())
}

/// Other players of the same position, about as strong, in the opponents' teams (`randomizer.rs`).
fn opponents(units: &Units, matches: &[Match], teams: &[Team], field: &BTreeMap<u16, Field>, opt: &Options, r: &mut PyRandom, run: &mut Run) {
    let by_uid: HashMap<u16, &Field> = field.values().map(|p| (p.uid, p)).collect();
    let ours = ours(teams);
    let numbers: HashSet<u16> = matches.iter().map(|m| m.opponent).filter(|n| !OURS.contains(n)).collect();
    let playing: BTreeSet<u16> = teams.iter().flat_map(|t| t.places.iter().map(|p| p[0])).filter(|u| !ours.contains(u)).collect();
    let mut pool: BTreeMap<u8, Vec<&Field>> = BTreeMap::new();
    for p in playing.iter().filter_map(|u| by_uid.get(u)) {
        pool.entry(p.position).or_default().push(p);
    }
    pool.values_mut().for_each(|g| g.sort_by_key(|p| (p.rating, p.uid)));
    for t in teams.iter().filter(|t| numbers.contains(&t.number)) {
        let Some(named) = units.play.named_in_scenes(matches, t.number) else { continue };
        let mut taken: HashSet<u16> = t.places.iter().map(|p| p[0]).collect();
        let mut names = Vec::new();
        let mut changed = false;
        for (k, uid) in t.places.iter().map(|p| p[0]).enumerate().filter(|(_, u)| *u != 0) {
            let Some(p) = by_uid.get(&uid) else { continue };
            names.push(p.name.clone());
            let stays = named.contains(&uid) || ours.contains(&uid) || (opt.keep_captains && uid == t.captain);
            let Some((group, here)) = pool.get(&p.position).filter(|_| !stays).and_then(|g| Some((g, g.iter().position(|q| q.uid == uid)?))) else { continue };
            let width = if opt.chaos_opponents { group.len() } else { 3.max(group.len() / 10) };
            let near = &group[here.saturating_sub(width)..(here + width + 1).min(group.len())];
            let choices: Vec<&Field> = near.iter().filter(|q| !taken.contains(&q.uid)).copied().collect();
            if choices.is_empty() {
                continue;
            }
            let q = *r.choice(&choices);
            taken.insert(q.uid);
            run.teams.push((t.id as usize * TEAM_RECORD + TEAM_PLACES + 8 * k, q.uid));
            if uid == t.captain {
                run.teams.push((t.id as usize * TEAM_RECORD + TEAM_CAPTAIN, q.uid));
            }
            *names.last_mut().unwrap() = q.name.clone();
            changed = true;
        }
        if changed {
            run.spoiler.push(format!("{} ({}): {}", t.name, t.id, names.join(", ")));
        }
    }
}

/// The formations of eleven, with one goalkeeper, that say their defenders first ("4-4-2").
fn eleven_a_side(data: &PlayData) -> Vec<u16> {
    let numbers = |name: &str| name.len() >= 3 && name.len() % 2 == 1 && name.bytes().enumerate().all(|(i, c)| if i % 2 == 0 { c.is_ascii_digit() } else { c == b'-' });
    let fits = |f: &&editor::Formation| {
        let name = data.formations.get((f.id as usize).wrapping_sub(1)).filter(|n| numbers(n));
        let count = |roles: &[u8]| f.roles.iter().filter(|r| roles.contains(r)).count();
        name.is_some_and(|n| f.roles.len() == 11 && !f.roles.contains(&0) && count(&[1]) == 1 && count(&[2, 5]) == (n.as_bytes()[0] - b'0') as usize)
    };
    data.formation_places.iter().filter(fits).map(|f| f.id).collect()
}

/// The goods change shops, each for one of its kind; a shop never sells the same one twice.
fn shops(data: &PlayData, r: &mut PyRandom, run: &mut Run) {
    let items: HashMap<u16, (&str, &str)> = data.items.iter().map(|i| (i.id, (i.name.as_str(), i.kind.as_str()))).collect();
    let mut slots: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
    for (s, shop) in data.shops.iter().enumerate() {
        for (i, item) in shop.items.iter().enumerate() {
            if let Some(&(_, kind)) = items.get(item).filter(|(_, kind)| !matches!(*kind, "key" | "story" | "0") && data.shop_items.contains(item)) {
                slots.entry(kind).or_default().push((s, i));
            }
        }
    }
    let mut goods: Vec<Vec<u16>> = data.shops.iter().map(|s| s.items.clone()).collect();
    let before: Vec<usize> = goods.iter().map(|g| twice(g)).collect();
    for group in slots.values() {
        let mut ids: Vec<u16> = group.iter().map(|&(s, i)| goods[s][i]).collect();
        for _ in 0..20 {
            r.shuffle(&mut ids);
            let mut trial = goods.clone();
            for (&(s, i), &x) in group.iter().zip(&ids) {
                trial[s][i] = x;
            }
            for &(s, i) in group {
                let x = trial[s][i];
                if trial[s].iter().filter(|&&y| y == x).count() == 1 {
                    continue;
                }
                for (q, j) in r.sample_all(group) {
                    let y = trial[q][j];
                    if q != s && !trial[s].contains(&y) && !trial[q].contains(&x) {
                        trial[s][i] = y;
                        trial[q][j] = x;
                        break;
                    }
                }
            }
            if trial.iter().zip(&before).all(|(g, n)| twice(g) <= *n) {
                goods = trial;
                break;
            }
        }
    }
    for (shop, items_now) in data.shops.iter().zip(goods).filter(|(s, g)| s.items != *g) {
        let list: Vec<&str> = items_now.iter().map(|i| items.get(i).map_or("?", |x| x.0)).collect();
        run.spoiler.push(format!("{} ({}): {}", shop.name, shop.id, list.join(", ")));
        run.play.shops.push(Shop { items: items_now, ..shop.clone() });
    }
}

/// How many goods of a shop it has already.
fn twice(goods: &[u16]) -> usize {
    goods.len() - goods.iter().collect::<HashSet<_>>().len()
}

/// A line of `usearch.dat` of a transfer with a price.
fn is_transfer(l: &[u8]) -> bool {
    l[0x2B] == TRANSFER && PRICE_LINES.contains(&l[0x26])
}

/// What the transfers ask for: from half to one and a half times the points, at the same level.
fn recruit_costs(units: &Units, lang: &str, r: &mut PyRandom, run: &mut Run) {
    let search = copy_lang(&units.play.search, Some(lang)).map_or(&[][..], |(_, t)| t.as_slice());
    let prices = &units.play.transfers;
    let price = |line: u8| prices.get(line as usize * 4 - 2..line as usize * 4 + 2).map(|p| (u16_at(p, 0), u16_at(p, 2)));
    let used: HashSet<u8> = search.chunks_exact(SEARCH).map(|l| l[0x26]).collect();
    let mut free = PRICE_LINES.filter(|&n| !used.contains(&n) && price(n).is_some());
    let mut waiting: BTreeMap<u8, BTreeSet<u16>> = BTreeMap::new();
    for l in search.chunks_exact(SEARCH).filter(|l| is_transfer(l)) {
        waiting.entry(l[0x26]).or_default().insert(u16_at(l, 0x24));
    }
    // Lines for the many first: there are fewer free ones than players.
    let mut lines: Vec<(u8, BTreeSet<u16>)> = waiting.into_iter().collect();
    lines.sort_by_key(|(line, players)| (std::cmp::Reverse(players.len()), *line));
    let mut changed = 0;
    for (line, players) in lines {
        let Some((level, cost)) = price(line).filter(|p| p.1 > 1) else { continue };
        let mut among = vec![line];
        among.extend(free.by_ref().take(PRICES.min(players.len()) - 1));
        for &n in &among {
            let new = (py_round(cost as f64 * r.uniform(0.5, 1.5) / 5.0) * 5).clamp(5, 0xFFFF) as u16;
            run.prices.push((n, level, new));
        }
        changed += players.len();
        run.price_lines.extend(players.into_iter().map(|uid| (uid, *r.choice(&among))));
    }
    run.spoiler.push(format!("{changed} players"));
}

/// The tables with the run's changes, in every language that has players (as the tool's
/// `build_mod` for each language): `unitbase.dat`, `unitstat.dat` and `command.dat`.
pub fn apply<'a>(units: &'a Units, run: &Run) -> Result<Vec<Edited<'a>>, String> {
    let mut out = units.play.apply(&run.play, &units.teams)?;
    let put = |t: &mut [u8], at: usize, b: &[u8]| {
        if let Some(to) = t.get_mut(at..at + b.len()) {
            to.copy_from_slice(b);
        }
    };
    for (lang, game) in &units.teams {
        let mut now = game.clone();
        run.teams.iter().for_each(|(at, v)| put(&mut now, *at, &v.to_le_bytes()));
        out.push(Edited { file: "team.pkb", lang: lang.clone(), game, now });
    }
    for (lang, game) in &units.play.search {
        let mut now = game.clone();
        for l in now.chunks_exact_mut(SEARCH).filter(|l| is_transfer(l)) {
            l[0x26] = run.price_lines.get(&u16_at(l, 0x24)).copied().unwrap_or(l[0x26]);
        }
        out.push(Edited { file: "usearch.dat", lang: lang.clone(), game, now });
    }
    let mut now = units.play.transfers.clone();
    for (line, level, cost) in &run.prices {
        put(&mut now, *line as usize * 4 - 2, &level.to_le_bytes());
        put(&mut now, *line as usize * 4, &cost.to_le_bytes());
    }
    out.push(Edited { file: "HeadhuntData.dat", lang: String::new(), game: &units.play.transfers, now });
    let find = |c: &'a [(String, Vec<u8>)], lang: &str| c.iter().find(|(l, _)| l == lang).map(|(_, t)| t.as_slice());
    for (lang, unit) in &units.copies {
        let mut u = unit.clone();
        for e in &run.players {
            if let (Some(el), Some(rec)) = (e.element, u.get_mut(e.id as usize * IE3_UNIT_RECORD..(e.id as usize + 1) * IE3_UNIT_RECORD)) {
                rec[ELEMENT_OFFSET] = el;
            }
        }
        out.push(Edited { file: "unitbase.dat", lang: lang.clone(), game: unit, now: u });
        if let Some(stat) = find(&units.stats, lang) {
            let mut s = stat.to_vec();
            for e in &run.players {
                let Some(rec) = s.get_mut(e.id as usize * STAT_RECORD..(e.id as usize + 1) * STAT_RECORD) else { continue };
                if let Some(ts) = e.techniques {
                    for (&(lo, hi, _), t) in STAT_TECHS.iter().zip(ts) {
                        rec[lo] = stat_raw((t & 0xFF) as u8);
                        rec[hi] = stat_raw((t >> 8) as u8);
                    }
                    if let Some(commands) = find(&units.commands, lang) {
                        fit_stages(rec, commands);
                    }
                }
                for &(o, v) in &e.stats {
                    rec[o] = stat_raw(v);
                }
            }
            out.push(Edited { file: "unitstat.dat", lang: lang.clone(), game: stat, now: s });
        }
        if let Some(cmd) = find(&units.commands, lang) {
            let mut c = cmd.to_vec();
            for e in &run.techniques {
                let Some(rec) = c.get_mut(e.id as usize * IE3_COMMAND_RECORD..(e.id as usize + 1) * IE3_COMMAND_RECORD) else { continue };
                if let Some(el) = e.element {
                    rec[CMD_ELEMENT] = el;
                }
                if let Some(p) = e.power {
                    rec[CMD_POWER] = p;
                }
            }
            out.push(Edited { file: "command.dat", lang: lang.clone(), game: cmd, now: c });
        }
    }
    Ok(out)
}

/// `randomizer.json` of an IE3 randomizer mod (read back by `randomizer::manifest_of`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Manifest {
    pub tool: String,
    pub version: u32,
    pub seed: String,
    pub options: Options,
    pub game: String,
    pub changed: Changed,
}

/// Writes the mod (`mod.ini`, `randomizer.json`, the tables that change) in `dir` for the
/// cartridge `code`; returns what changed.
pub fn write_mod(units: &Units, run: &Run, dir: &Path, code: &str, seed: &str, opt: &Options) -> Result<Changed, String> {
    let tables = apply(units, run)?; // before the mod of the same seed goes: it may refuse
    let include = dir.join("include");
    if include.exists() {
        std::fs::remove_dir_all(&include).map_err(|e| String::from(fail("fs.writeFailed").with("path", include.display()).detail(e)))?;
    }
    let mut ids: HashMap<&str, BTreeSet<usize>> = HashMap::new(); // what changed, by file
    for e in &tables {
        if e.game == e.now.as_slice() {
            continue;
        }
        let size = match e.file {
            "unitbase.dat" => IE3_UNIT_RECORD,
            "unitstat.dat" => STAT_RECORD,
            "team.pkb" => TEAM_RECORD,
            "shop.dat" => 2 * SHOP_ITEMS,
            "games.dat" => editor::MATCH,
            "usearch.dat" => SEARCH,
            _ => IE3_COMMAND_RECORD,
        };
        let changed = e.game.chunks_exact(size).zip(e.now.chunks_exact(size)).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i);
        ids.entry(if e.file == "unitstat.dat" { "unitbase.dat" } else { e.file }).or_default().extend(changed);
        write_file(&include.join(table_path(&e.lang, units.tree, e.file)), &e.now)?;
    }
    let n = |file: &str| ids.get(file).map(|x| x.len()).filter(|&n| n > 0);
    let changed = Changed {
        players: n("unitbase.dat"),
        techniques: n("command.dat"),
        teams: n("team.pkb"),
        shops: n("shop.dat"),
        matches: n("games.dat"),
        transfer_prices: Some(run.prices.len()).filter(|&n| n > 0),
        ..Default::default()
    };
    write_file(
        &dir.join("mod.ini"),
        format!(
            "[mod]\nname = Randomizer {seed}\nversion = {}.0\nauthor = ie_randomizer\ndescription = Randomizer: {}. Made from your own cartridge: not for sharing.\ngame = {code}\n",
            randomizer::VERSION,
            opt.summary(seed)
        )
        .as_bytes(),
    )?;
    let manifest = Manifest { tool: "ie_randomizer".into(), version: randomizer::VERSION, seed: seed.to_string(), options: *opt, game: code.to_string(), changed: changed.clone() };
    let mut json = serde_json::to_vec_pretty(&manifest).map_err(|e| String::from(fail("fs.writeFailed").with("path", dir.display()).detail(e)))?;
    json.push(b'\n');
    write_file(&dir.join("randomizer.json"), &json)?;
    crate::editor_3ds::write_rows(dir, units.tree, &tables)?;
    Ok(changed)
}

/// Makes the mod for the IE3 version `v` from its cartridge's tables, installs it in `mods/`, turns
/// it on and turns off the version's other randomizer mods (two would fight over the same tables).
pub fn generate(units: &Units, root: &Path, v: &crate::cartridge::Version, seed: &str, opt: &Options) -> Result<Generated, String> {
    let seed = clean_seed(seed)?;
    let id = randomizer::mod_id_for(v.stem, &seed);
    let dir = root.join("mods").join(&id);
    let run = randomize(units, &seed, opt)?;
    let changed = write_mod(units, &run, &dir, v.code, &seed, opt)?;
    let spoiler = format!("IE3 randomizer v{}, {}, {}\n{}\n", randomizer::VERSION, v.code, opt.summary(&seed), run.spoiler.join("\n"));
    write_file(&randomizer::spoiler_path(root, &id), spoiler.as_bytes())?;
    for m in crate::mods::list_for(root, v) {
        if m.enabled && m.id != id && randomizer::manifest_of(&root.join("mods").join(&m.id)).is_some() {
            crate::mods::set_enabled_for(root, v, &m.id, false)?;
        }
    }
    crate::mods::set_enabled_for(root, v, &id, true)?;
    Ok(Generated { id, name: format!("Randomizer {seed}"), seed, changed })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic IE3 cartridge's tables (no game data), drawn from a little generator so that the
    /// tool can be fed the same bytes: 40 players, 64 techniques, English and French.
    pub(crate) fn synthetic_units() -> Units {
        let mut x: u32 = 12345;
        let mut next = move || {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (x >> 16) & 0x7FFF
        };
        let (players, techs) = (40usize, 64usize);
        let mut unit = vec![0u8; players * IE3_UNIT_RECORD];
        let mut stat = vec![0u8; players * STAT_RECORD];
        for i in 0..players {
            let r = &mut unit[i * IE3_UNIT_RECORD..(i + 1) * IE3_UNIT_RECORD];
            if i % 7 != 3 {
                let name = format!("Player {i}");
                r[..name.len()].copy_from_slice(name.as_bytes());
            }
            r[POSITION_OFFSET] = [0x20u8, 0x40, 0x60, 0x80, 0x00, 0x63][i % 6];
            r[ELEMENT_OFFSET] = (i % 5) as u8;
            r[0x4C] = 1 + (i % 3) as u8;
            let s = &mut stat[i * STAT_RECORD..(i + 1) * STAT_RECORD];
            for b in s.iter_mut() {
                *b = stat_raw(0);
            }
            for &(a, b) in &STAT_PAIRS {
                s[a] = stat_raw((next() % 60) as u8);
                s[b] = stat_raw((60 + next() % 196) as u8);
            }
            for &(lo, hi, lv) in &STAT_TECHS {
                let id = if next() % 5 == 0 { 0 } else { (next() % techs as u32) as u16 };
                s[lo] = stat_raw((id & 0xFF) as u8);
                s[hi] = stat_raw((id >> 8) as u8);
                s[lv] = stat_raw(if id == 0 { 0 } else { [1u8, 5, 12, 30, 100][(next() % 5) as usize] });
            }
        }
        let mut cmd = vec![0u8; techs * IE3_COMMAND_RECORD];
        let mut strs = vec![0u8; (techs + 1) * IE3_COMMAND_STR_RECORD];
        for i in 0..techs {
            let r = &mut cmd[i * IE3_COMMAND_RECORD..(i + 1) * IE3_COMMAND_RECORD];
            r[0] = [5u8, 6, 7, 8, 9, 3][i % 6];
            r[CMD_ELEMENT] = (i % 5) as u8;
            r[CMD_PARTNERS] = if i % 11 == 4 { 1 } else { 0 };
            let power = if i % 13 == 6 { 0 } else { 10 + next() % 90 } as u16;
            r[CMD_POWER..CMD_POWER + 2].copy_from_slice(&power.to_le_bytes());
            r[4..6].copy_from_slice(&(5 + i as u16).to_le_bytes());
            let idx = if i % 17 == 9 { techs as u16 } else { i as u16 }; // record `techs` of command.STR is empty
            r[0x18..0x1A].copy_from_slice(&idx.to_le_bytes());
            if idx as usize == i {
                let name = format!("Tech {i}");
                strs[i * 32..i * 32 + name.len()].copy_from_slice(name.as_bytes());
            }
        }
        let two = |t: &Vec<u8>| vec![("en".to_string(), t.clone()), ("fr".to_string(), t.clone())];
        Units { tree: "inazuma3_ogre", copies: two(&unit), stats: two(&stat), commands: two(&cmd), strs: two(&strs), uids: vec![0; 2 * players], ..Default::default() }
    }

    fn digest(units: &Units, seed: &str, opt: &Options) -> Vec<(String, String, u32)> {
        let run = randomize(units, seed, opt).unwrap();
        apply(units, &run).unwrap().into_iter().filter(|e| e.game != e.now.as_slice()).map(|e| (e.lang, e.file.to_string(), crc32fast::hash(&e.now))).collect()
    }

    /// The same tables as the engine's `ie3_data.py randomize` on the same synthetic tables: CRC-32
    /// of each table the tool writes, filled from Python (`tools/ie3_data.py` of the 3DS engine,
    /// `randomize` then `build_mod` on these bytes); kept as literals so the test needs no Python.
    #[test]
    fn same_tables_as_the_python_tool() {
        let u = synthetic_units();
        for (seed, opt, want) in PYTHON_DIGESTS {
            let got = digest(&u, seed, opt);
            let got: Vec<(&str, &str, u32)> = got.iter().map(|(l, f, c)| (l.as_str(), f.as_str(), *c)).collect();
            assert_eq!(got, want.to_vec(), "seed {seed} {opt:?}");
        }
    }

    const NONE: Options = Options {
        elements: false,
        techniques: false,
        stats: false,
        power: false,
        same_element: false,
        opponents: false,
        keep_captains: false,
        formations: false,
        kits: false,
        shops: false,
        recruits: false,
        recruit_costs: false,
        chaos_techniques: false,
        chaos_opponents: false,
        chaos_levels: false,
        chaos_kits: false,
    };
    /// All that the tool does.
    const ALL: Options = Options { elements: true, techniques: true, stats: true, power: true, ..NONE };
    const NO_STATS: Options = Options { stats: false, ..ALL };
    const ONLY_TECHS: Options = Options { techniques: true, ..NONE };
    /// (seed, options, [(language, table, CRC-32 of the table the tool writes)]).
    type Digest = (&'static str, &'static Options, &'static [(&'static str, &'static str, u32)]);
    include!("randomizer_3ds_python.in");

    /// Seeds: a whole number seeds Python's `random.Random(int)`, any other text `random.Random(str)`.
    #[test]
    fn seeds_like_python() {
        assert_eq!(whole_number("42"), Some(42));
        assert_eq!(whole_number("-42"), Some(42));
        assert_eq!(whole_number("+0"), Some(0));
        assert_eq!(whole_number("4a"), None);
        assert_eq!(whole_number("-"), None);
        assert_eq!(rng("42").random(), PYTHON_42_RANDOM);
        assert_eq!(rng("0").random(), PYTHON_0_RANDOM);
        assert_eq!(rng("123456789012345678901234567890").random(), PYTHON_BIG_RANDOM);
        assert_eq!(rng("hello").random(), 0.3537754404730722, "text: as the DS randomizer");
    }

    /// The same seed gives the same mod; the options keep their parts; every byte the tool does
    /// not change stays; the mod's layout is the engine's.
    #[test]
    fn options_and_mod_layout() {
        let u = synthetic_units();
        assert_eq!(digest(&u, "abc", &ALL), digest(&u, "abc", &ALL));
        assert_ne!(digest(&u, "abc", &ALL), digest(&u, "abd", &ALL));
        assert!(digest(&u, "abc", &NONE).is_empty());
        let run = randomize(&u, "7", &ONLY_TECHS).unwrap();
        for e in apply(&u, &run).unwrap() {
            assert_eq!(e.file == "unitstat.dat", e.game != e.now.as_slice(), "{}", e.file);
        }
        // A keeper keeps catches; no technique twice in a player; levels stay.
        let en = apply(&u, &run).unwrap().into_iter().find(|e| e.file == "unitstat.dat" && e.lang == "en").unwrap();
        let cmd = &u.commands[0].1;
        for (old, new) in en.game.chunks_exact(STAT_RECORD).zip(en.now.chunks_exact(STAT_RECORD)) {
            let ids = |r: &[u8]| STAT_TECHS.map(|(lo, hi, _)| stat_byte(r[lo]) as u16 | (stat_byte(r[hi]) as u16) << 8);
            for (a, b) in ids(old).iter().zip(ids(new)) {
                assert_eq!(cmd[*a as usize * IE3_COMMAND_RECORD], cmd[b as usize * IE3_COMMAND_RECORD], "same kind");
            }
            // A technique drawn is in no other place of the player.
            let (o, n) = (ids(old), ids(new));
            for k in (0..4).filter(|&k| o[k] != n[k]) {
                assert_eq!(n.iter().filter(|&&x| x == n[k]).count(), 1, "{n:?}");
                assert!(!o.contains(&n[k]));
            }
            for (_, _, lv) in STAT_TECHS {
                assert_eq!(old[lv], new[lv]);
            }
        }
        let dir = std::env::temp_dir().join(format!("ie3-rando-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let run = randomize(&u, "42", &ALL).unwrap();
        let changed = write_mod(&u, &run, &dir, "AXGP", "42", &ALL).unwrap();
        assert!(changed.players.is_some() && changed.techniques.is_some());
        for lang in ["en", "fr"] {
            for f in ["unitbase.dat", "unitstat.dat", "command.dat"] {
                assert!(dir.join("include").join(table_path(lang, "inazuma3_ogre", f)).exists(), "{lang} {f}");
            }
        }
        let ini = std::fs::read_to_string(dir.join("mod.ini")).unwrap();
        assert!(ini.contains("game = AXGP\n") && ini.contains("name = Randomizer 42"));
        let m = randomizer::manifest_of(&dir).unwrap();
        assert_eq!(m.seed, "42");
        assert_eq!(Options { power: false, chaos_kits: true, ..Default::default() }.summary("x"), "seed x, no power, chaos_kits");
        assert_eq!(serde_json::from_str::<Options>(r#"{"stats":false}"#).unwrap(), NO_STATS, "a mod made before the other options");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn put16(d: &mut [u8], at: usize, v: u16) {
        d[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }

    /// `synthetic_units` with uids (record + 100), the teams 1 (ours), 2 and 3, four matches (two friendly, one of the
    /// story whose scene names the player 106, one whose script is not known) and what recruits ask for.
    fn units_with_teams() -> Units {
        let mut u = synthetic_units();
        u.uids = (0..40u16).flat_map(|i| (i + 100).to_le_bytes()).collect();
        let mut team = vec![0u8; 4 * TEAM_RECORD];
        // Records 0, 6, 12, 18… are keepers; those with i % 7 == 3 have no name.
        for (t, (number, kit, members)) in team.chunks_exact_mut(TEAM_RECORD).zip([(1, 481, [100, 101]), (2, 5, [106, 112]), (3, 9, [118, 130]), (4, 13, [136, 107])]) {
            t[..4].copy_from_slice(b"Team");
            put16(t, 0x20, number);
            put16(t, TEAM_KIT, kit);
            put16(t, TEAM_CAPTAIN, members[1]);
            for (k, uid) in members.into_iter().enumerate() {
                put16(t, TEAM_PLACES + 8 * k, uid);
                t[TEAM_PLACES + 8 * k + 2] = 10 + k as u8;
            }
        }
        u.teams = vec![("en".into(), team.clone()), ("fr".into(), team)];
        u.play.games = vec![0; 5 * editor::MATCH];
        for (m, (opponent, script)) in u.play.games.chunks_exact_mut(editor::MATCH).zip([(3, 7), (3, 7), (2, 50), (4, 51), (4, 7)]) {
            (m[0], m[3], m[4], m[0x0A], m[0x0E], m[0x0F], m[0x12], m[0x14]) = (opponent, 20, 66, 1, 1, 1, 33, script);
        }
        let mut rules = vec![0; 8 * editor::RULE];
        (rules[4 * editor::RULE], rules[4 * editor::RULE + 6]) = (1, 0x23);
        u.play.rules = vec![("en".into(), rules.clone()), ("fr".into(), rules)];
        u.play.scenes = HashMap::from([(50, HashSet::from([106, 3]))]);
        let mut search = vec![0; 30 * SEARCH];
        for (i, l) in search.chunks_exact_mut(SEARCH).enumerate() {
            put16(l, 0x24, 110 + i as u16);
            (l[0x26], l[0x2B]) = (10, TRANSFER);
        }
        let other_order = search.chunks_exact(SEARCH).rev().flatten().copied().collect();
        u.play.search = vec![("en".into(), search), ("fr".into(), other_order)];
        u.play.transfers = std::iter::once([20, 0]).flatten().chain((0..20).flat_map(|_| [5, 0, 60, 0])).collect();
        u
    }

    #[test]
    fn a_team_keeps_the_players_its_scenes_name() {
        let u = units_with_teams();
        let opt = Options { opponents: true, chaos_opponents: true, ..NONE };
        let (mut moved, mut captain) = (0, 0);
        for seed in 0..20 {
            let run = randomize(&u, &seed.to_string(), &opt).unwrap();
            let edited = apply(&u, &run).unwrap();
            let team = edited.iter().find(|e| e.file == "team.pkb" && e.lang == "fr").unwrap();
            let of = |t: &[u8], i: usize| team_of(&t[i * TEAM_RECORD..], 0);
            for i in [0, 3] {
                assert_eq!(of(team.game, i), of(&team.now, i), "ours, and one whose scene is not known");
            }
            assert_eq!(of(&team.now, 1).places[0], [106, 10], "named by the scene");
            for i in [1, 2] {
                let t = of(&team.now, i);
                assert_eq!(t.captain, t.places[1][0], "the armband goes with the place");
                assert_ne!(t.places[0][0], t.places[1][0]);
                assert!(t.places.iter().all(|p| p[0] == 0 || (p[0] - 100) % 6 == 0 && p[0] != 100), "keepers for keepers: {t:?}");
                moved += usize::from(t.places != of(team.game, i).places);
            }
            captain += usize::from(of(&team.now, 1).captain != 112);
            let kept = randomize(&u, &seed.to_string(), &Options { keep_captains: true, ..opt }).unwrap();
            assert!(kept.teams.iter().all(|(at, _)| at % TEAM_RECORD != TEAM_CAPTAIN));
        }
        assert!(moved > 10 && captain > 5, "{moved} {captain}");
    }

    #[test]
    fn the_other_options_change_their_own_table() {
        let u = units_with_teams();
        let files = |opt: &Options| -> BTreeSet<String> { digest(&u, "hello", opt).into_iter().map(|d| d.1).collect() };
        let one = |f: &str| BTreeSet::from([f.to_string()]);
        assert_eq!(files(&Options { kits: true, ..NONE }), one("team.pkb"));
        assert_eq!(files(&Options { chaos_kits: true, ..NONE }), one("team.pkb"));
        assert_eq!(files(&Options { chaos_levels: true, ..NONE }), one("games.dat"));
        assert_eq!(files(&Options { recruits: true, ..NONE }), one("unitstat.dat"));
        assert_eq!(files(&Options { recruit_costs: true, ..NONE }), BTreeSet::from(["HeadhuntData.dat".to_string(), "usearch.dat".to_string()]));
        // They leave what the first four draw as it is.
        let four = digest(&u, "42", &ALL);
        let more = digest(&u, "42", &Options { recruits: false, chaos_levels: true, ..Default::default() });
        assert!(four.iter().all(|d| more.contains(d)));

        // Every transfer keeps its level and asks for half to one and a half times the points.
        let run = randomize(&u, "hello", &Options { recruit_costs: true, ..NONE }).unwrap();
        let edited = apply(&u, &run).unwrap();
        let now = |f: &str| edited.iter().find(|e| e.file == f).unwrap().now.clone();
        let (search, prices) = (now("usearch.dat"), now("HeadhuntData.dat"));
        let asked: BTreeSet<u16> = search.chunks_exact(SEARCH).map(|l| l[0x26] as usize * 4).map(|at| (u16_at(&prices, at - 2), u16_at(&prices, at))).inspect(|p| assert!(p.0 == 5 && (30..=90).contains(&p.1), "{p:?}")).map(|p| p.1).collect();
        assert!(asked.len() > 3 && prices.len() == u.play.transfers.len(), "{asked:?}");

        let line_of = |lang: &str| -> BTreeMap<u16, u8> { edited.iter().find(|e| e.file == "usearch.dat" && e.lang == lang).unwrap().now.chunks_exact(SEARCH).map(|l| (u16_at(l, 0x24), l[0x26])).collect() };
        assert_eq!(line_of("en"), line_of("fr"), "each language has its own order");

        // Exchanged stats: the same sets, each to a player of the same position; techniques stay.
        let run = randomize(&u, "hello", &Options { recruits: true, ..NONE }).unwrap();
        let edited = apply(&u, &run).unwrap();
        let stat = edited.iter().find(|e| e.file == "unitstat.dat").unwrap();
        let set = |r: &[u8]| -> Vec<u8> { STAT_PAIRS.iter().flat_map(|&(a, b)| [a, b]).chain(STAT_CURVES).map(|o| r[o]).collect() };
        let sorted = |t: &[u8]| { let mut v: Vec<_> = t.chunks_exact(STAT_RECORD).map(set).collect(); v.sort(); v };
        assert_eq!(sorted(stat.game), sorted(&stat.now));
        for (a, b) in stat.game.chunks_exact(STAT_RECORD).zip(stat.now.chunks_exact(STAT_RECORD)) {
            assert!(STAT_TECHS.iter().all(|&(lo, hi, lv)| (a[lo], a[hi], a[lv]) == (b[lo], b[hi], b[lv])));
        }
    }

    /// Power is the byte at 0x06: the byte after it (another field, « Keeper Plus » has 0x22) stays,
    /// and a power stays within a byte.
    #[test]
    fn power_is_one_byte() {
        let mut u = synthetic_units();
        let ids: Vec<usize> = (0..64).filter(|&i| u.commands[0].1[i * IE3_COMMAND_RECORD + CMD_POWER] != 0).collect();
        for (_, cmd) in u.commands.iter_mut() {
            for &i in &ids {
                cmd[i * IE3_COMMAND_RECORD + CMD_POWER] = 250;
                cmd[i * IE3_COMMAND_RECORD + CMD_POWER + 1] = 0x22;
            }
        }
        let run = randomize(&u, "42", &Options { power: true, ..NONE }).unwrap();
        assert!(!run.techniques.is_empty());
        for e in apply(&u, &run).unwrap().into_iter().filter(|e| e.file == "command.dat") {
            assert_ne!(e.game, e.now.as_slice());
            for &i in &ids {
                assert_eq!(e.now[i * IE3_COMMAND_RECORD + CMD_POWER + 1], 0x22, "technique {i}");
            }
        }
    }

    /// Writes the synthetic tables for the Python tool (local check, see `same_tables_as_the_python_tool`):
    ///   IE3_RANDO_SYNTH=/tmp/synth cargo test --lib randomizer_3ds::tests::dump_synthetic -- --ignored
    #[test]
    #[ignore]
    fn dump_synthetic() {
        let Ok(out) = std::env::var("IE3_RANDO_SYNTH") else { return };
        let u = synthetic_units();
        let dir = Path::new(&out);
        std::fs::create_dir_all(dir).unwrap();
        for (name, t) in [("unitbase.dat", &u.copies[0].1), ("unitstat.dat", &u.stats[0].1), ("command.dat", &u.commands[0].1), ("command.STR", &u.strs[0].1)] {
            std::fs::write(dir.join(name), t).unwrap();
        }
    }

    /// The same mod as the tool on a real cartridge (kept out of the repositories):
    ///   IE3_ROM=…/ie3.3ds IE3_RANDO_OUT=/tmp/out IE3_RANDO_SEED=42 [IE3_RANDO_OPTIONS='{"stats":false}'] cargo test --lib randomizer_3ds::tests::real_ie3 -- --ignored
    /// then compare `include/` with `python3 tools/ie3_data.py randomize <rom> <dir> --seed 42`.
    #[test]
    #[ignore]
    fn real_ie3() {
        let (Ok(rom), Ok(out)) = (std::env::var("IE3_ROM"), std::env::var("IE3_RANDO_OUT")) else { return };
        let seed = std::env::var("IE3_RANDO_SEED").unwrap_or_else(|_| "42".into());
        let mut romfs = crate::cartridge_3ds::RomFs3ds::open(Path::new(&rom)).unwrap();
        let b123 = crate::cartridge_3ds::B123Index::open(&mut romfs).unwrap().unwrap();
        let u = Units::read(&b123, &mut romfs).unwrap();
        let opt: Options = std::env::var("IE3_RANDO_OPTIONS").ok().map(|o| serde_json::from_str(&o).unwrap()).unwrap_or_default();
        let run = randomize(&u, &seed, &opt).unwrap();
        let changed = write_mod(&u, &run, Path::new(&out), "AXGP", &seed, &opt).unwrap();
        // The goods stay sellable, and as many of each.
        let (was, now) = (u.play.data(&PlayEdits::default(), &u.teams, None).unwrap(), u.play.data(&run.play, &u.teams, None).unwrap());
        let count = |d: &PlayData| { let mut all: Vec<u16> = d.shops.iter().flat_map(|s| s.items.clone()).collect(); all.sort(); all };
        assert_eq!(count(&was), count(&now));
        assert!(now.shops.iter().flat_map(|s| &s.items).all(|i| was.shop_items.contains(i)));
        assert!(!eleven_a_side(&was).is_empty(), "{:?}", was.formations);
        println!("formations of eleven: {:?}", eleven_a_side(&was));
        println!("{changed:?} -> {out}\n{}", run.spoiler.join("\n"));
    }

    /// Many seeds on a real cartridge: the same seed gives the same game, and nothing that could stop the story.
    ///   IE3_ROM=…/ie3.3ds [IE_TEST_SEEDS=50] cargo test --lib randomizer_3ds::tests::many_seeds -- --ignored --nocapture
    #[test]
    #[ignore]
    fn many_seeds_ie3() {
        let Ok(rom) = std::env::var("IE3_ROM") else { return };
        let seeds: usize = std::env::var("IE_TEST_SEEDS").ok().and_then(|n| n.parse().ok()).unwrap_or(50);
        let mut romfs = crate::cartridge_3ds::RomFs3ds::open(Path::new(&rom)).unwrap();
        let b123 = crate::cartridge_3ds::B123Index::open(&mut romfs).unwrap().unwrap();
        let u = Units::read(&b123, &mut romfs).unwrap();
        let chaos = Options { chaos_techniques: true, chaos_opponents: true, chaos_levels: true, chaos_kits: true, ..Options::default() };
        let all = [("default", Options::default()), ("chaos", chaos), ("captains", Options { keep_captains: false, ..chaos })];
        let (_, unit) = copy_lang(&u.copies, Some("en")).unwrap();
        let (_, cmd) = copy_lang(&u.commands, Some("en")).unwrap();
        let position = |uid: u16| (0..u.uids.len() / 2).find(|i| u16_at(&u.uids, i * 2) == uid).and_then(|i| unit.get(i * IE3_UNIT_RECORD + POSITION_OFFSET)).map(|p| p >> 4);
        let doubles = |ids: &[u16]| { let v: Vec<&u16> = ids.iter().filter(|i| **i != 0).collect(); v.len() - v.iter().collect::<HashSet<_>>().len() };
        let mut bad: BTreeMap<String, usize> = BTreeMap::new();
        for (name, opt) in all {
            let mut fault = |what: String| *bad.entry(format!("{name}: {what}")).or_default() += 1;
            for n in 0..seeds {
                let seed = format!("seed{n}");
                let now = apply(&u, &randomize(&u, &seed, &opt).unwrap()).unwrap();
                if n < 3 {
                    let again = apply(&u, &randomize(&u, &seed, &opt).unwrap()).unwrap();
                    if again.iter().zip(&now).any(|(a, b)| a.now != b.now) { fault("the same seed gives another game".into()); }
                }
                for e in &now {
                    if e.game.len() != e.now.len() { fault(format!("{} another size", e.file)); }
                    match e.file {
                        "unitstat.dat" => for (i, (a, b)) in e.game.chunks_exact(STAT_RECORD).zip(e.now.chunks_exact(STAT_RECORD)).enumerate() {
                            let known = |r: &[u8]| STAT_TECHS.iter().map(|&(lo, hi, _)| stat_byte(r[lo]) as u16 | (stat_byte(r[hi]) as u16) << 8).collect::<Vec<u16>>();
                            let (p, q) = (known(a), known(b));
                            if doubles(&q) > doubles(&p) { fault(format!("player {i} knows a technique twice")); }
                            let kind = |t: u16| cmd.get(t as usize * IE3_COMMAND_RECORD).copied();
                            for (x, y) in p.iter().zip(&q) {
                                if (*x == 0) != (*y == 0) || (kind(*x) == Some(CATCH)) != (kind(*y) == Some(CATCH)) { fault(format!("player {i} a technique of another use")); }
                            }
                            for (k, &(_, hi)) in STAT_PAIRS.iter().enumerate() { if stat_byte(a[hi]) != 0 && stat_byte(b[hi]) == 0 { fault(format!("stat {k} of 0")); } }
                        },
                        "team.pkb" => for (i, (a, b)) in e.game.chunks_exact(TEAM_RECORD).zip(e.now.chunks_exact(TEAM_RECORD)).enumerate() {
                            let (t, v) = (team_of(a, i as u16), team_of(b, i as u16));
                            let of = |t: &Team| t.places.iter().map(|p| p[0]).collect::<Vec<u16>>();
                            if doubles(&of(&v)) > doubles(&of(&t)) { fault(format!("team {i} a player twice")); }
                            if of(&t).contains(&t.captain) && !of(&v).contains(&v.captain) { fault("a captain who is not in the team".into()); }
                            for (x, y) in of(&t).into_iter().zip(of(&v)).filter(|(x, y)| x != y) {
                                if (x == 0) != (y == 0) || position(x) != position(y) { fault(format!("team {i} a place of another use")); }
                            }
                        },
                        _ => {}
                    }
                }
                let firsts: Vec<&Edited> = now.iter().filter(|e| e.file == "unitstat.dat").collect();
                if firsts.windows(2).any(|w| w[0].game == w[1].game && w[0].now != w[1].now) { fault("languages that differ".into()); }
            }
        }
        println!("{seeds} seeds x 3 sets of options: {} kinds of fault", bad.len());
        bad.iter().take(60).for_each(|(what, n)| println!("  {what}: {n}"));
        assert!(bad.is_empty());
    }
}
