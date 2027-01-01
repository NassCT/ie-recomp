//! The wiki's data (roadmap 4.10): the places of each game with their maps, exits and chests, where
//! each player who can be scouted waits, and what the shops sell. All of it is read from the player's
//! copied cartridge when the page opens: nothing of the game ships with the launcher. This file reads
//! Inazuma Eleven 1 and 2 and puts together the world of the three; `world/ie3.rs` reads the third.
//!
//! The formats are those of the engine's `docs/modding/WORLD.md` (tools/ie_world.py), plus:
//! - **maps**: `data_iz/map2d`, one 256 × 256 picture a place (`art::picture`);
//! - **a place's name and scale**: record `LABEL` of its map script; its strings are in the text pack
//!   `evet`, under the script's own number: the picture's name (`mr02b02_mn`), then the place's name.
//!   A point of the map is at `origin + position × scale` on the picture;
//! - **IE1's names** are Japanese keys, translated by tables of the main program (`Names`);
//! - **where a player waits**: `usearch.dat` 0x34 is the number of a script, whose `CHARACTER`
//!   records placing a character known only when it runs (`VARIABLE`) give the spots;
//! - **the characters of the story**: a map's own scripts, numbered as the one that names it (IE1: 80xxxxxx; IE2:
//!   2502xxxx, and 2504xxxx itself), place who stands there, by number (`CHARACTER`). In `unitbase.dat` a character has
//!   a portrait (`PORTRAIT`), of somebody of the same name; the passers-by have none, or the one of somebody else.

use crate::art;
use crate::editor::{self, decode, Item, Layout, Shop, Tables};
use crate::error::fail;
use crate::nds::NdsFile;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::{Read, Seek};
use std::path::Path;

mod cgfx;
mod dse;
pub mod faces;
pub mod figure;
pub mod ie3;
mod item_art;
mod item_details;
mod move_details;
mod profiles;
mod stat_curves;
mod nitro;
pub mod scene;

/// The side of a map's picture, in pixels.
pub const MAP_SIZE: f32 = 256.0;

// Records of the scripts.
const MAP_NAME: u16 = 0x400A;
const EXIT: u16 = 0x4027;
const AREA: u16 = 0x4020;
const AREA_USE: u16 = 0x4021;
const LABEL: u16 = 0x4037;
const CHARACTER: u16 = 0x305A;
const OPEN_SHOP: u16 = 0x4089;
const START_MATCH: u16 = 0x2020;
/// First argument of `AREA_USE`.
const CHEST: i32 = 4;
const DOOR: i32 = 6;
const COUNTER: i32 = 8;
/// Kinds of arguments.
const NUMBER: u8 = 1;
const FIXED: u8 = 2;
const VARIABLE: u8 = 5;

/// `item.dat`: the two kinds of points, as chests give them.
const FRIENDSHIP: u16 = 512;
const MONEY: u16 = 513;

const OBJECT: usize = 56; // <map>obj.dat, after a 16-byte header
const SEARCH: usize = 56; // usearch.dat
const PORTRAIT: usize = 0x44; // unitbase.dat: the number of the character whose portrait it is

// What a damaged cartridge can make the reading take, far above what the games have.
const MOST_MAPS: usize = 4096;
const MOST_LINES: usize = 16384;
const MOST_SPOTS: usize = 1024;

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct World {
    pub game: &'static str,
    pub places: Vec<Place>,
    pub players: Vec<Scouted>,
    /// The characters of the story who stand somewhere.
    pub people: Vec<Person>,
    pub items: Vec<Item>,
    #[serde(rename = "itemArt", skip_serializing_if = "Option::is_none")]
    pub item_art: Option<item_art::Artwork>,
    #[serde(rename = "itemDetails", skip_serializing_if = "BTreeMap::is_empty")]
    pub item_details: BTreeMap<u16, item_details::ItemDetail>,
    #[serde(rename = "statCurves", skip_serializing_if = "Vec::is_empty")]
    pub stat_curves: Vec<Vec<u8>>,
    pub shops: Vec<Counter>,
    /// IE2: the matches of the story, and the chapter of each. Those left out are started by no scene.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<Scene>,
    pub techniques: Vec<Move>,
    /// The teams the player can meet or be, with their line-ups.
    pub teams: Vec<Side>,
}

/// A special technique, as the game has it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Move {
    pub id: u16,
    pub name: String,
    pub kind: String,
    pub element: String,
    pub tp: u16,
    pub power: u16,
    /// How many players it takes (1 to 3).
    pub players: u8,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capability: Option<&'static str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub evolution: Vec<move_details::Stage>,
}

/// A team: who starts and where, then the bench.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Side {
    pub id: u16,
    pub name: String,
    pub captain: u16,
    /// The name of its formation ("4-4-2"), empty when it is not known.
    pub formation: String,
    pub players: Vec<Member>,
    /// The matches of the game against it: [number, level]. Not known in IE3.
    pub matches: Vec<[u16; 2]>,
    /// A version-exclusive IE2 team, using the game's story team number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<&'static str>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Member {
    pub uid: u16,
    pub name: String,
    pub position: String,
    pub element: String,
    pub shirt: u16,
    /// Their place in the formation, across the field then toward their own goal (0 to 4 095); none on the bench.
    pub at: Option<[u16; 2]>,
}

/// The teams of a game, from its own tables: the places before `STARTERS` are the ones who start.
fn sides<'a>(teams: impl Iterator<Item = (u16, String, u16, u16, &'a [[u16; 2]])>, fmt: &[u8], who: impl Fn(u16) -> Option<Member>, matches: impl Fn(u16) -> Vec<[u16; 2]>) -> Vec<Side> {
    const STARTERS: usize = 11;
    let (names, spots) = (editor::formation_names(fmt), editor::spots_of_formations(fmt));
    let one = |(id, name, captain, formation, places): (u16, String, u16, u16, &[[u16; 2]])| {
        let line = (formation as usize).checked_sub(1);
        let at = |i: usize| spots.get(line?).filter(|s| s.len() == STARTERS)?.get(i).map(|s| [s[1], s[2]]);
        // A few teams of IE1 list their first eleven out of order (Royal Academy's goalkeeper last): the
        // shirts, 1 to 11 in every team, are in the order of the formation. Read from the tables, not seen in a match.
        let mut places = places.to_vec();
        let mut shirts: Vec<u16> = places.iter().take(STARTERS).map(|p| p[1]).collect();
        shirts.sort_unstable();
        if shirts.iter().copied().eq(1..=STARTERS as u16) {
            places[..STARTERS].sort_unstable_by_key(|p| p[1]);
        }
        let players: Vec<Member> = places.iter().enumerate().filter_map(|(i, &[uid, shirt])| Some(Member { shirt, at: at(i), ..who(uid).filter(|_| uid != 0)? })).collect();
        let formation = line.and_then(|l| names.get(l).cloned()).unwrap_or_default();
        Side { id, name, captain, formation, players, matches: matches(id), edition: None }
    };
    // A team without a whole side, or without a name of its own, is a spare of the game.
    teams.map(one).filter(|t| t.players.len() >= STARTERS && !spare_team(&t.name)).collect()
}

/// The teams the makers of the games left in: without a name, « OSK-B01 » in IE2, « ÉQUIPE TEST 615 » in IE3.
fn spare_team(name: &str) -> bool {
    let number = name.rsplit(' ').next().unwrap_or_default();
    unnamed(name) || name.starts_with("OSK-") || (number.len() == 3 && number.starts_with('6') && number.bytes().all(|c| c.is_ascii_digit()))
}

/// A name the game keeps for a record without one.
fn unnamed(name: &str) -> bool {
    name.chars().all(|c| c == '?' || c == '？' || c.is_whitespace())
}

/// A place of the game. A point (`at`) is in pixels of the map's picture, when it is known.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Place {
    /// Its map (`mr02b02`).
    pub id: String,
    /// Empty when the game never names it.
    pub name: String,
    /// The part of the country it is in, empty in IE1 and when it is not known.
    pub region: String,
    pub map: bool,
    pub exits: Vec<Exit>,
    pub chests: Vec<Chest>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Exit {
    pub to: String,
    pub at: Option<[f32; 2]>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Chest {
    #[serde(skip)]
    number: u32,
    pub item: u16,
    pub count: u16,
    pub at: Option<[f32; 2]>,
}

/// A player of the game's player search.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Scouted {
    pub uid: u16,
    pub name: String,
    pub nickname: String,
    /// The player's own descriptive text in the cartridge language.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub profile: String,
    /// Alternate names from unitbase (full or short name) when different from `name`/`nickname`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// The IE2 edition in which this version of the player can be recruited.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<&'static str>,
    pub position: String,
    pub element: String,
    pub female: bool,
    /// The level and the points the search asks for (0 points: not known).
    pub search: Option<[u16; 2]>,
    /// A separate recruitment system when the cartridge names one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recruitment: Option<&'static str>,
    /// Neighbouring player nodes and condition text in the IE3 connection graph.
    #[serde(rename = "relationLinks", skip_serializing_if = "Vec::is_empty")]
    pub relation_links: Vec<u16>,
    #[serde(rename = "relationConditions", skip_serializing_if = "Vec::is_empty")]
    pub relation_conditions: Vec<String>,
    /// The special techniques and the level each is learned at.
    pub techniques: Vec<[u16; 2]>,
    /// FP, TP, kick, body, control, guard, speed, stamina and guts, at level 1 and at level 99 (empty: not known).
    pub stats: Vec<[u16; 2]>,
    /// Index in the cartridge's base-stat growth table, in the same order as stats.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub growth: Vec<u8>,
    /// Where the player may wait once found: one of these.
    pub spots: Vec<Spot>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Spot {
    pub place: String,
    pub at: Option<[f32; 2]>,
}

/// A character of the story, and where the scripts of the maps place them: which spot, and when, depends on the story.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Person {
    pub uid: u16,
    pub name: String,
    pub spots: Vec<Spot>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Counter {
    #[serde(flatten)]
    pub shop: Shop,
    pub place: Option<String>,
    /// IE2: the only version whose game opens it: "fire" or "ice".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<&'static str>,
    /// What opens it, when it is not there from the first visit: "chapter10", "credits", or "cybertech" (that team beaten).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<&'static str>,
}

/// A match a scene of the story starts, by its number in the table (`Match::id`), and the chapter of that scene.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Scene {
    pub id: u16,
    pub chapter: u8,
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    d.get(at..at.checked_add(2)?).map(|b| u16::from_le_bytes([b[0], b[1]]))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    d.get(at..at.checked_add(4)?).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// A stored file: compressed (LZ10) or as it is.
fn unpacked(d: Vec<u8>) -> Vec<u8> {
    art::lz10(&d).unwrap_or(d)
}

// --- Scripts ------------------------------------------------------------------------------------

/// A record of a script: its number, what it does, and its arguments (kind, value).
struct Record {
    index: u16,
    op: u16,
    args: Vec<(u8, i32)>,
}

impl Record {
    fn int(&self, i: usize) -> Option<i32> {
        self.args.get(i).map(|&(_, v)| v)
    }

    fn number(&self, i: usize) -> Option<f32> {
        self.args.get(i).map(|&(kind, v)| if kind == FIXED { v as f32 / 4096.0 } else { v as f32 })
    }

    /// The position (x, z) whose x is the argument `i` (x, height, z).
    fn point(&self, i: usize) -> Option<[f32; 2]> {
        Some([self.number(i)?, self.number(i + 2)?])
    }
}

/// `records` reads this script to its end: none of its records has a size that cannot be.
fn read_whole(d: &[u8]) -> bool {
    let end = (0x20 + u32_at(d, 0x10).unwrap_or(0) as usize).min(d.len());
    let mut at = 0x20;
    while at + 8 <= end {
        match u16_at(d, at + 2) {
            Some(size) if size >= 8 && at + size as usize <= d.len() => at += size as usize,
            _ => return false,
        }
    }
    d.starts_with(b"SSD\0")
}

/// The records of a script (`SSD`), as far as they can be read, and where they end.
fn records(d: &[u8]) -> (Vec<Record>, usize) {
    let mut out = Vec::new();
    if d.get(..4) != Some(b"SSD\0") {
        return (out, d.len());
    }
    let end = (0x20 + u32_at(d, 0x10).unwrap_or(0) as usize).min(d.len());
    let mut at = 0x20;
    while at + 8 <= end {
        let (index, size, op, n) = (u16_at(d, at).unwrap(), u16_at(d, at + 2).unwrap() as usize, u16_at(d, at + 4).unwrap(), d[at + 6] as usize);
        let Some(r) = d.get(at..at + size).filter(|_| size >= 8) else { break };
        // The kinds of the arguments, half a byte each, then the arguments from the next whole word.
        let first = 8 + n.div_ceil(2).next_multiple_of(4);
        let args = (0..n).map_while(|i| Some((r.get(8 + i / 2)? >> (4 * (i % 2)) & 15, u32_at(r, first + 4 * i)? as i32))).collect();
        out.push(Record { index, op, args });
        at += size;
    }
    (out, end)
}

/// A string of a record: (the record's number, the argument, the bytes of the text).
type Word<'a> = (u16, u16, &'a [u8]);

/// What is before each string: the record's number, the argument and the size of the whole.
#[derive(Clone, Copy, PartialEq)]
enum Header {
    /// IE1 and IE2: 16 bits each, then 16 bits unused.
    Long,
    /// IE3: 16 bits, then 8 bits each.
    Short,
}

fn strings(d: &[u8], header: Header) -> Vec<Word<'_>> {
    let mut out = Vec::new();
    let mut at = 0;
    while let (Some(index), Some(next)) = (u16_at(d, at), u16_at(d, at + 2)) {
        let (length, arg, size) = match header {
            Header::Long => (8, next, u16_at(d, at + 4).unwrap_or(0)),
            Header::Short => (4, next & 255, next >> 8),
        };
        let Some(text) = d.get(at + length..at + size as usize) else { break };
        out.push((index, arg, &text[..text.iter().position(|&c| c == 0).unwrap_or(text.len())]));
        at += size as usize;
    }
    out
}

/// The text of a script in the text pack: its strings, after their length.
fn script_text(d: &[u8]) -> &[u8] {
    match u32_at(d, 0) {
        Some(n) if n as usize + 4 == d.len() => &d[4..],
        _ => d,
    }
}

/// The name of a map (`mr02b02`) at the start of a string, when it is one.
fn map_id(s: &[u8]) -> Option<&str> {
    let id = std::str::from_utf8(s.get(..7)?).ok()?;
    let b = id.as_bytes();
    (b.starts_with(b"mr") && b"bid".contains(&b[4]) && [2, 3, 5, 6].iter().all(|&i| b[i].is_ascii_digit())).then_some(id)
}

/// The name of a map from its number in IE2's packs (8302: mr02b02, 9001: mr02i01).
fn map_of_number(number: u32) -> Option<String> {
    let n = number.checked_sub(1100)?;
    let (region, k) = (n / 3600, n % 3600);
    (region < 100 && k % 700 < 100).then(|| format!("mr{region:02}{}{:02}", if k < 700 { 'b' } else { 'i' }, k % 700))
}

// --- Packs of the cartridge ---------------------------------------------------------------------

/// The files of a pack: where each starts and its size, by number.
type Entries = HashMap<u32, (usize, usize)>;

/// The entries of a `.pkh`, numbered (after a header) or, in IE3, by the CRC-32 of the files' names
/// (without a header, one more word each).
fn entries(pkh: &[u8]) -> Entries {
    let (rows, size) = if pkh.starts_with(b"PackNum") { (pkh.get(0x30..).unwrap_or_default(), 12) } else { (pkh, 16) };
    rows.chunks_exact(size).filter_map(|e| Some((u32_at(e, 0)?, (u32_at(e, 4)? as usize, u32_at(e, 8)? as usize)))).collect()
}

/// `<name>.pkh` (the entries: number, start, size) and `<name>.pkb` (their bytes).
struct Pack {
    index: Entries,
    body: Vec<u8>,
}

impl Pack {
    fn parse(pkh: &[u8], body: Vec<u8>) -> Option<Pack> {
        if !pkh.starts_with(b"PackNum") {
            return None;
        }
        Some(Pack { index: entries(pkh), body })
    }

    fn get(&self, number: u32) -> Option<Vec<u8>> {
        let &(start, size) = self.index.get(&number)?;
        self.body.get(start..start.checked_add(size)?).map(|d| unpacked(d.to_vec()))
    }

    fn numbers(&self) -> Vec<u32> {
        let mut out: Vec<u32> = self.index.keys().copied().collect();
        out.sort_unstable();
        out
    }
}

/// The cartridge's files, the text's in its language.
struct Files<'a, R> {
    nds: &'a mut NdsFile<R>,
    layout: Layout,
}

impl<R: Read + Seek> Files<'_, R> {
    fn file(&mut self, path: &str) -> Option<Vec<u8>> {
        self.nds.read_file(path).ok().flatten()
    }

    fn pack(&mut self, path: &str) -> Option<Pack> {
        Pack::parse(&self.file(&format!("{path}.pkh"))?, self.file(&format!("{path}.pkb"))?)
    }

    /// `<folder>/<language>/<name>`, or `<folder>/<name>` when the cartridge has no language folder.
    fn text_pack(&mut self, folder: &str, name: &str) -> Option<Pack> {
        let langs = self.nds.langs();
        langs.into_iter().chain([""]).find_map(|lang| self.pack(&art::join_lang_path(folder, lang, name)))
    }

    /// The maps, by name, from their scripts. Read one at a time: a damaged pack with many entries on
    /// the same bytes never keeps them all in memory.
    fn maps(&mut self) -> BTreeMap<String, RawMap> {
        match self.layout {
            Layout::Ie1 => {
                let langs = self.nds.langs();
                let found = langs.into_iter().chain([""]).find_map(|lang| {
                    let folder = art::join_lang_path("data_iz/script", lang, "").trim_end_matches('/').to_string();
                    let names: BTreeSet<String> = self.nds.names_in(&folder).into_iter().filter(|n| map_id(n.as_bytes()).is_some() && n.ends_with(".mbld")).collect();
                    (!names.is_empty()).then_some((folder, names))
                });
                let (folder, names) = found.unwrap_or_default();
                names.iter().take(MOST_MAPS).filter_map(|n| self.file(&format!("{folder}/{n}"))).filter_map(|d| raw_map(&unpacked(d), Header::Long)).collect()
            }
            Layout::Ie2 => self.text_pack("data_iz/script", "mr_mbld").map(|p| p.numbers().into_iter().take(MOST_MAPS).filter_map(|k| raw_map(&p.get(k)?, Header::Long)).collect()).unwrap_or_default(),
        }
    }

    /// The chests of each map, among its things (`chests`).
    fn chests(&mut self, table: &[u8]) -> HashMap<String, Vec<Held>> {
        match self.layout {
            Layout::Ie1 => {
                let names = self.nds.names_in("data_iz/script");
                let names: BTreeSet<&String> = names.iter().filter(|n| n.ends_with("obj.dat")).collect();
                names.into_iter().take(MOST_MAPS).filter_map(|n| Some((map_id(n.as_bytes())?.to_string(), chests(&self.file(&format!("data_iz/script/{n}"))?, table)))).collect()
            }
            Layout::Ie2 => self.pack("data_iz/script/mrobj").map(|p| p.numbers().into_iter().take(MOST_MAPS).filter_map(|k| Some((map_of_number(k)?, chests(&p.get(k)?, table)))).collect()).unwrap_or_default(),
        }
    }

    fn scripts(&mut self) -> Option<Pack> {
        match self.layout {
            Layout::Ie1 => self.pack("data_iz/script/eve"),
            Layout::Ie2 => self.text_pack("data_iz/script", "eve"),
        }
    }

    /// The pictures of the maps, by map, as they are stored (art.rs `picture`).
    fn picture(&mut self, map: &str) -> Option<Vec<u8>> {
        let d = match self.layout {
            Layout::Ie1 => {
                let langs = self.nds.langs();
                langs.into_iter().chain([""]).find_map(|lang| self.file(&art::join_lang_path("data_iz/map2d", lang, &format!("{map}_mn.pac_")))).map(unpacked)
            }
            Layout::Ie2 => {
                let p = self.text_pack("data_iz/map2d", "map2d")?;
                let number = p.numbers().into_iter().find(|&k| map_of_number(k).as_deref() == Some(map))?;
                p.get(number)
            }
        }?;
        Some(d)
    }

    /// The maps that have a picture.
    fn pictured<'m>(&mut self, maps: impl Iterator<Item = &'m String>) -> HashSet<String> {
        match self.layout {
            Layout::Ie1 => maps.filter(|m| self.picture(m).is_some_and(|d| !d.is_empty())).cloned().collect(),
            Layout::Ie2 => self.text_pack("data_iz/map2d", "map2d").map(|p| p.index.iter().filter(|(_, (_, size))| *size > 0).filter_map(|(&k, _)| map_of_number(k)).collect()).unwrap_or_default(),
        }
    }
}

// --- Names of IE1's places ----------------------------------------------------------------------

/// IE1's scripts name the places in Japanese; the European cartridges translate them with three tables
/// of the main program: the Japanese names (addresses, up to a 0), for each its number, and just after
/// the first table the translated names (addresses, by number). The code reads the numbers' address
/// right before the Japanese names' one, which is how they are found.
fn translations(code: &[u8], base: u32) -> HashMap<Vec<u8>, String> {
    // The first name: « 正門エリア » (Shift-JIS).
    const FIRST: &[u8] = b"\x90\xb3\x96\xe5\x83\x47\x83\x8a\x83\x41\0";
    let word = |at: usize| u32_at(code, at);
    let offset = |address: u32| address.checked_sub(base).map(|a| a as usize).filter(|&a| a < code.len());
    let text = |address: u32| offset(address).map(|a| &code[a..]).map(|d| &d[..d.iter().position(|&c| c == 0).unwrap_or(0)]);
    let holding = |value: u32| (0..code.len() / 4).map(|i| i * 4).find(|&at| word(at) == Some(value));
    let read = || {
        let first = code.windows(FIRST.len()).position(|w| w == FIRST)?;
        let keys = holding(base.checked_add(first as u32)?)?;
        let count = (0..4096).take_while(|i| word(keys + 4 * i).is_some_and(|v| v != 0)).count();
        let numbers = offset(word(holding(base.checked_add(keys as u32)?)?.checked_sub(4)?)?)?;
        let names = keys + 4 * (count + 1);
        let pairs = (0..count).filter_map(|i| {
            let number = word(numbers + 4 * i)? as usize;
            let name = decode(text(word(names.checked_add(number.checked_mul(4)?)?)?)?);
            Some((text(word(keys + 4 * i)?)?.to_vec(), name)).filter(|(_, n)| !n.is_empty())
        });
        Some(pairs.collect())
    };
    read().unwrap_or_default()
}

// --- The world ----------------------------------------------------------------------------------

/// Where a point of a map is on its picture.
#[derive(Clone, Copy, PartialEq, Debug)]
struct View {
    origin: [f32; 2],
    scale: [f32; 2],
}

impl View {
    fn at(&self, p: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|i| ((self.origin[i] + p[i] * self.scale[i]).clamp(0.0, MAP_SIZE) * 10.0).round() / 10.0)
    }
}

/// A map's script, in the map's own positions.
#[derive(Default)]
struct RawMap {
    exits: Vec<(String, [f32; 2])>,
    /// The chests' numbers in the map.
    chests: Vec<(i32, [f32; 2])>,
    /// The scripts opened by a counter, the way IE3 opens its shops.
    counters: Vec<i32>,
}

fn raw_map(d: &[u8], header: Header) -> Option<(String, RawMap)> {
    let (rows, end) = records(d);
    let mut names: HashMap<u16, &str> = HashMap::new();
    for (index, _, s) in strings(d.get(end..)?, header) {
        if let Some(map) = map_id(s) {
            names.entry(index).or_insert(map);
        }
    }
    let map_at = |index: u16| names.get(&index).map(|m| m.to_string());
    let (mut id, mut map, mut area) = (None, RawMap::default(), None);
    for r in &rows {
        match r.op {
            MAP_NAME => id = map_at(r.index),
            EXIT => map.exits.extend(map_at(r.index).zip(r.point(0))),
            AREA => area = r.point(1),
            AREA_USE => {
                let Some(at) = area.take() else { continue };
                match r.int(0) {
                    Some(DOOR) => map.exits.extend(map_at(r.index).map(|to| (to, at))),
                    Some(CHEST) => map.chests.extend(r.int(1).map(|n| (n, at))),
                    Some(COUNTER) => map.counters.extend(r.int(1)),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    id.map(|id| (id, map))
}

/// A chest that holds something: (number in the map, in `treasurebox.dat`, item, count).
type Held = (i32, u32, u16, u16);

/// The chests of a map that hold something.
fn chests(objects: &[u8], table: &[u8]) -> Vec<Held> {
    let count = u32_at(objects, 0).unwrap_or(0) as usize;
    let all = objects.get(16..).unwrap_or_default().chunks_exact(OBJECT).take(count);
    all.filter(|o| o[1] == 3)
        .filter_map(|o| {
            let number = u32_at(o, 40)?;
            let at = (number as usize).checked_mul(16)?;
            Some((o[0] as i32, number, u16_at(table, at)?, u16_at(table, at + 2)?)).filter(|c| c.2 != 0)
        })
        .collect()
}

/// The names of the places and their views, by map.
type Labels = HashMap<String, (String, View)>;

/// Adds the names and views a map script gives; `name` reads the text of a name.
fn label(out: &mut Labels, script: &[u8], words: &[Word], name: impl Fn(&[u8]) -> String) {
    let word = |index: u16, arg: u16| words.iter().find(|(i, a, _)| (*i, *a) == (index, arg)).map(|&(.., s)| s);
    for r in records(script).0.iter().filter(|r| r.op == LABEL) {
        let Some(id) = word(r.index, 2).filter(|s| s.ends_with(b"_mn")).and_then(map_id) else { continue };
        let numbers: Option<Vec<f32>> = (3..7).map(|i| r.number(i)).collect();
        let Some(v) = numbers.filter(|v| v[2] != 0.0 && v[3] != 0.0) else { continue };
        let view = View { origin: [v[0], v[1]], scale: [v[2], v[3]] };
        out.entry(id.to_string()).or_insert_with(|| (word(r.index, 3).map(&name).unwrap_or_default(), view));
    }
}

/// Whether an IE1 or IE2 script is one of those that name a map.
fn names_a_map(number: u32, layout: Layout) -> bool {
    match layout {
        Layout::Ie1 => number / 1_000_000 == 83,
        Layout::Ie2 => number / 10_000 == 2504,
    }
}

/// The names and views of the maps of IE1 and IE2.
fn labels(scripts: &Pack, texts: &Pack, layout: Layout, names: &HashMap<Vec<u8>, String>) -> Labels {
    let mut out = HashMap::new();
    for k in texts.numbers().into_iter().filter(|&k| names_a_map(k, layout)) {
        let (Some(text), Some(script)) = (texts.get(k), scripts.get(k)) else { continue };
        label(&mut out, &script, &strings(script_text(&text), Header::Long), |key| names.get(key).cloned().unwrap_or_else(|| decode(key)));
    }
    out
}

/// A spot in a map's own positions: (map, position).
type RawSpot = (String, [f32; 2]);

/// The spots a player's script gives.
fn spots(script: &[u8], words: &[Word]) -> Vec<RawSpot> {
    let maps: Vec<(u16, &str)> = words.iter().filter(|(.., s)| s.len() == 7).filter_map(|&(i, _, s)| Some((i, map_id(s)?))).collect();
    let mut out: Vec<RawSpot> = Vec::new();
    for r in records(script).0.iter().filter(|r| r.op == CHARACTER && r.args.first().is_some_and(|a| a.0 == VARIABLE)).take(MOST_SPOTS) {
        // The map is the last one named before.
        let Some((map, at)) = maps.iter().rfind(|(i, _)| *i < r.index).zip(r.point(2)).map(|((_, m), at)| (m.to_string(), at)) else { continue };
        if !out.contains(&(map.clone(), at)) {
            out.push((map, at));
        }
    }
    out
}

/// The characters a map's script places by their number, and where.
fn people(script: &[u8]) -> Vec<(u16, [f32; 2])> {
    let one = |r: &Record| match r.args.first() {
        Some(&(NUMBER, who)) => Some((u16::try_from(who).ok()?, r.point(2)?)),
        _ => None,
    };
    records(script).0.iter().filter(|r| r.op == CHARACTER).filter_map(one).take(MOST_SPOTS).collect()
}

/// The names of the characters whose portrait is theirs, by number.
fn with_a_face(units: &[u8], uids: &[u8]) -> HashMap<u16, String> {
    let mut all: HashMap<u16, (String, u16)> = HashMap::new();
    for (u, uid) in units.chunks_exact(editor::UNIT).zip(uids.chunks_exact(2)) {
        all.entry(u16::from_le_bytes([uid[0], uid[1]])).or_insert_with(|| (decode(&u[..editor::NAME_SIZE]), u16_at(u, PORTRAIT).unwrap_or(0)));
    }
    let own = |(name, face): &(String, u16)| !name.is_empty() && *face != 0 && all.get(face).is_some_and(|f| f.0 == *name);
    all.iter().filter(|(_, u)| own(u)).map(|(&uid, u)| (uid, u.0.clone())).collect()
}

/// The map each script that names one is of, by the script's number.
fn maps_named(texts: &Pack, layout: Layout) -> Vec<(u32, String)> {
    let map = |k: u32| strings(script_text(&texts.get(k)?), Header::Long).iter().filter(|(.., s)| s.ends_with(b"_mn")).find_map(|(.., s)| map_id(s).map(String::from));
    texts.numbers().into_iter().filter(|&k| names_a_map(k, layout)).filter_map(|k| Some((k, map(k)?))).collect()
}

/// The part of the country of an IE2 map, as a line of `binderdata_area.dat`.
fn region_of(map: &str) -> usize {
    match map.get(2..4).and_then(|n| n.parse::<usize>().ok()) {
        Some(n @ 1..=8) if n != 4 => 1,
        Some(n @ 9..=16) => n - 7,
        Some(17) => 6, // the training centre under Osaka
        _ => 0,
    }
}

/// The map of an IE2 shop. The scripts that open them (`OPEN_SHOP`) are behind the counters of these maps, or belong to
/// the shopkeepers of the Fuji forest, to the robot of its laboratory and to M. Veteran.
fn ie2_shop_place(shop: u16) -> Option<String> {
    let map = match shop {
        1 => "mr02i02",
        2 | 30 => "mr02i07",
        3 => "mr02i01",
        4 => "mr02i13",
        31 => return ie2_shop_place(17),
        // The three shops of each town are in the order of its rooms.
        5..=25 => return Some(format!("mr{:02}i{:02}", 9 + (shop - 5) / 3, 1 + (shop - 5) % 3)),
        26 => "mr16b10",
        27 => "mr16b07",
        28 => "mr16b17",
        29 => "mr07b03",
        33 | 34 => "mr02i14",
        35 => "mr16i27",
        _ => return None,
    };
    Some(map.into())
}

/// The version an IE2 shop is of: three have another stock in each, on a line of their own.
fn ie2_shop_edition(shop: u16) -> Option<&'static str> {
    match shop {
        2 | 17 | 33 => Some("fire"),
        30 | 31 | 34 => Some("ice"),
        _ => None,
    }
}

/// What opens an IE2 shop that is not there from the start of its town (Counter::after).
fn ie2_shop_after(shop: u16) -> Option<&'static str> {
    match shop {
        1 => Some("cybertech"), // the shopping street is on the town's map once that team is beaten at the North Peak
        2 | 30 | 33 | 34 => Some("chapter10"),
        29 => Some("credits"),
        _ => None,
    }
}

/// The chapter of an IE2 scene, from its script's number: 22CCssss, or 2250ccss and 2251ccss for those of one version.
fn chapter_of_scene(script: u32) -> Option<u8> {
    let chapter = match script / 10_000 {
        2250 | 2251 => script % 10_000 / 100,
        n @ 2201..=2212 => n - 2200,
        _ => return None,
    };
    (1..=12).contains(&chapter).then_some(chapter as u8)
}

/// The matches the scenes of IE2's story start, each at its first scene.
fn ie2_scenes(scripts: &Pack) -> Vec<Scene> {
    let mut out: Vec<Scene> = Vec::new();
    for (number, chapter) in scripts.numbers().into_iter().filter_map(|n| Some((n, chapter_of_scene(n)?))) {
        let Some(script) = scripts.get(number) else { continue };
        for id in records(&script).0.iter().filter(|r| r.op == START_MATCH && r.args.len() == 1).filter_map(|r| u16::try_from(r.int(0)?).ok()) {
            if out.iter().all(|m| m.id != id) {
                out.push(Scene { id, chapter });
            }
        }
    }
    out
}

/// The map of each IE1 shop: the script that opens it is numbered like its map's.
fn ie1_shop_places(scripts: &Pack, texts: &Pack) -> HashMap<u16, String> {
    let mut out = HashMap::new();
    for k in scripts.numbers().into_iter().filter(|k| matches!(k / 1_000_000, 62 | 81)) {
        let Some(shop) = scripts.get(k).and_then(|d| records(&d).0.iter().find(|r| r.op == OPEN_SHOP)?.int(1)) else { continue };
        let Some(text) = texts.get(83_000_000 + k % 1_000_000) else { continue };
        if let Some(map) = strings(script_text(&text), Header::Long).iter().filter(|(.., s)| s.ends_with(b"_mn")).find_map(|(.., s)| map_id(s)) {
            out.entry(shop as u16).or_insert_with(|| map.to_string());
        }
    }
    out
}

/// What a cartridge says of its world, before it is put together.
struct Source {
    game: &'static str,
    /// The cartridge is Japanese.
    japanese: bool,
    maps: BTreeMap<String, RawMap>,
    labels: Labels,
    chests: HashMap<String, Vec<Held>>,
    /// The maps that have a picture.
    pictures: HashSet<String>,
    /// The players (without their spots), and where each may wait.
    players: Vec<(Scouted, Vec<RawSpot>)>,
    /// The characters of the story, a number, a name and a spot at a time.
    people: Vec<(u16, String, RawSpot)>,
    /// The shops, and the map each is in.
    shops: Vec<(Shop, Option<String>)>,
    items: Vec<Item>,
    techniques: Vec<Move>,
    teams: Vec<Side>,
}

fn stats_of(p: &editor::Player) -> Vec<[u16; 2]> {
    [[p.fp[0], p.fp[1]], [p.tp[0], p.tp[1]]].into_iter().chain(p.stats.iter().map(|s| [s[0] as u16, s[1] as u16])).collect()
}

fn growth_of(p: &editor::Player) -> Vec<u8> {
    [p.fp[2], p.tp[2]].into_iter().chain(p.stats.iter().map(|s| u16::from(s[2])))
        .map(|v| u8::try_from(v).ok().filter(|v| *v <= 5)).collect::<Option<Vec<_>>>().unwrap_or_default()
}

/// The world of an IE1 or IE2 cartridge.
pub fn read<R: Read + Seek>(nds: &mut NdsFile<R>) -> Result<World, String> {
    let layout = Layout::of_code(&nds.code());
    let tables = Tables::from_nds(nds).ok_or_else(|| fail("editor.notIe2"))?;
    let names = match layout {
        Layout::Ie1 => nds.arm9().ok().flatten().map(|(code, base)| translations(&code, base)).unwrap_or_default(),
        Layout::Ie2 => HashMap::new(),
    };
    let mut files = Files { nds, layout };
    let (Some(scripts), Some(texts)) = (files.scripts(), files.text_pack("data_iz/script", "evet")) else {
        return Err(fail("world.unreadable").into());
    };
    let maps: BTreeMap<String, RawMap> = files.maps();
    let labels = labels(&scripts, &texts, layout, &names);
    if maps.is_empty() || labels.is_empty() {
        return Err(fail("world.unreadable").into());
    }
    let table = files.file("data_iz/script/treasurebox.dat").unwrap_or_default();
    let chests = files.chests(&table);
    let pictures = files.pictured(maps.keys());
    let areas = files.file(&format!("{}/binderdata_area.dat", tables.logic_dir())).unwrap_or_default();
    let region = |map: &str| match (layout, region_of(map)) {
        (Layout::Ie2, n @ 1..) => areas.get(48 * n - 48 + 4..48 * n - 48 + 36).map(decode).unwrap_or_default(),
        _ => String::new(),
    };

    let japanese = tables.code.get(3) == Some(&b'J');
    let profile_words = files.file(&format!("{}/unitbase.STR", tables.logic_dir())).unwrap_or_default();
    // The players: a line of usearch.dat each, or two.
    let by_uid: HashMap<u16, editor::Player> = tables.players().into_iter().rev().map(|p| (p.uid, p)).collect();
    let mut players: Vec<(Scouted, Vec<RawSpot>)> = Vec::new();
    let mut seen: HashMap<u16, usize> = HashMap::new();
    let mut read_scripts: HashMap<u32, Vec<RawSpot>> = HashMap::new();
    for r in tables.usearch.chunks_exact(SEARCH).take(MOST_LINES) {
        let uid = u16_at(r, 0x2A).unwrap_or(0);
        let name = decode(&r[16..40]);
        if uid == 0 || name.is_empty() {
            continue;
        }
        let n = *seen.entry(uid).or_insert_with(|| {
            let p = by_uid.get(&uid);
            let nickname = decode(&r[..16]);
            let mut aliases = p.map(|p| player_aliases(japanese, &name, &nickname, &p.name, &p.short)).unwrap_or_default();
            if layout == Layout::Ie2 {
                // Both forms of this story character use different UIDs. Keep names localized by
                // reading the other record, rather than shipping a translation or matching appearances.
                if let Some(other) = story_identity(uid).and_then(|id| {
                    tables.uids.chunks_exact(2).position(|r| u16_at(r, 0) == Some(id))
                }).filter(|&i| i < tables.unit.len() / editor::UNIT) {
                    // One identity is an NPC, so it is absent from Tables::players().
                    let other = tables.player(other as u16);
                    extend_aliases(japanese, &name, &nickname, &mut aliases, [&other.name[..], &other.short[..]]);
                }
            }
            let player = Scouted {
                uid,
                name: name.clone(),
                nickname,
                profile: p.map(|p| profiles::profile(p.id, uid, &tables.unit, &tables.uids, &profile_words, false)).unwrap_or_default(),
                aliases,
                edition: (layout == Layout::Ie2).then(|| player_edition(uid, p.map(|p| p.team))).flatten(),
                position: p.map(|p| p.position.clone()).unwrap_or_default(),
                element: p.map(|p| p.element.clone()).unwrap_or_default(),
                female: p.is_some_and(|p| p.female),
                search: p.and_then(|p| p.search),
                recruitment: None,
                relation_links: Vec::new(),
                relation_conditions: Vec::new(),
                techniques: p.map(|p| p.techniques.iter().copied().filter(|t| t[0] != 0).collect()).unwrap_or_default(),
                stats: p.map(stats_of).unwrap_or_default(),
                growth: p.map(growth_of).unwrap_or_default(),
                spots: Vec::new(),
            };
            players.push((player, Vec::new()));
            players.len() - 1
        });
        // Later search rows for the same UID may use another name, not just another spot.
        let player = &mut players[n].0;
        let nickname = decode(&r[..16]);
        extend_aliases(japanese, &player.name, &player.nickname, &mut player.aliases, [name.as_str(), nickname.as_str()]);
        let number = u32_at(r, 0x34).unwrap_or(0);
        if number != 0 {
            let found = read_scripts.entry(number).or_insert_with(|| {
                scripts.get(number).zip(texts.get(number)).map(|(script, text)| spots(&script, &strings(script_text(&text), Header::Long))).unwrap_or_default()
            });
            for s in found {
                if !players[n].1.contains(s) {
                    players[n].1.push(s.clone());
                }
            }
        }
    }

    // The characters of the story who have a portrait of their own.
    let known = with_a_face(&tables.unit, &tables.uids);
    let mut standing: Vec<(u16, String, RawSpot)> = Vec::new();
    for (number, map) in maps_named(&texts, layout) {
        let numbers = match layout {
            Layout::Ie1 => vec![number - 3_000_000],
            Layout::Ie2 => vec![number - 20_000, number],
        };
        for script in numbers.into_iter().filter_map(|n| scripts.get(n)) {
            standing.extend(people(&script).into_iter().filter_map(|(uid, at)| Some((uid, known.get(&uid)?.clone(), (map.clone(), at)))));
        }
    }

    let ie1_shops = if layout == Layout::Ie1 { ie1_shop_places(&scripts, &texts) } else { HashMap::new() };
    let shops = tables.shops().into_iter().map(|shop| {
        let map = ie1_shops.get(&shop.id).cloned().or_else(|| ie2_shop_place(shop.id).filter(|_| layout == Layout::Ie2));
        (shop, map)
    });
    // A match's opponent is a team's own number (0x20), which its first line has.
    let numbers = tables.numbered_teams();
    let games = tables.matches();
    let member = |uid: u16| by_uid.get(&uid).map(|p| Member { uid, name: if p.short.is_empty() { p.name.clone() } else { p.short.clone() }, position: p.position.clone(), element: p.element.clone(), shirt: 0, at: None });
    let all = tables.teams();
    let mut teams = sides(
        all.iter().map(|t| (t.id, t.name.clone(), t.captain, t.formation.unwrap_or(0), t.places.as_slice())),
        tables.formation_table(),
        member,
        |id| games.iter().filter(|g| numbers.get(&g.opponent) == Some(&id)).map(|g| [g.number, g.level as u16]).collect(),
    );
    if layout == Layout::Ie2 {
        for team in &mut teams {
            team.edition = numbers.iter().find(|(_, id)| **id == team.id).and_then(|(&number, _)| team_edition(number));
        }
    }
    let source = Source {
        game: layout.game(),
        japanese,
        maps,
        labels,
        chests,
        pictures,
        players,
        people: standing,
        shops: shops.collect(),
        items: tables.items(),
        techniques: tables.techniques().into_iter().map(|t| Move { id: t.id, name: t.name, kind: t.kind, element: t.element, tp: t.tp, power: t.power, players: t.players, description: String::new(), capability: None, evolution: Vec::new() }).collect(),
        teams,
    };
    let mut world = build(source, region);
    move_details::fill(&mut world.techniques, &tables.command, &tables.strs, &[], false);
    world.stat_curves = stat_curves::read(&files.file("data_iz/logic/status_up.dat").unwrap_or_default());
    if layout == Layout::Ie2 {
        world.scenes = ie2_scenes(&scripts);
    }
    let words = files.file(&format!("{}/item.STR", tables.logic_dir())).unwrap_or_default();
    let effects = files.file(&format!("{}/i_detail.dat", tables.logic_dir())).unwrap_or_default();
    world.item_details = item_details::details(&world.items, &tables.item, &words, &effects, false);
    world.item_art = files.nds.langs().into_iter().chain([""]).find_map(|lang| {
        let file = |suffix| art::join_lang_path("data_iz/pic3d", lang, suffix);
        let (header, body) = (files.file(&file("io.pkh"))?, files.file(&file("io.pkb"))?);
        item_art::artwork(&tables.item, &header, &body, false)
    });
    Ok(world)
}

/// Puts a world together; `region` names the part of the country a map is in.
fn build(source: Source, region: impl Fn(&str) -> String) -> World {
    let Source { game, japanese, maps, labels, mut chests, pictures, players, people, shops, items, mut techniques, mut teams } = source;

    // The game has several maps of some places, one for each part of the story: the same name, scale
    // and chests (the numbers in the game's table) make one place, with the first one's picture.
    let mut place_of: HashMap<String, String> = HashMap::new();
    let mut known: Vec<(Option<View>, Vec<u32>)> = Vec::new();
    let reached: HashSet<&String> = maps.iter().filter(|(id, _)| labels.contains_key(*id)).flat_map(|(_, m)| m.exits.iter().map(|(to, _)| to)).collect();
    let mut places: Vec<Place> = Vec::new();
    for (id, map) in &maps {
        let held = chests.remove(id).unwrap_or_default();
        let label = labels.get(id);
        // A map the game never names is shown only for what it holds, when a known place leads to it.
        if label.is_none() && (held.is_empty() || !reached.contains(id)) {
            continue;
        }
        let pictured = label.is_some() && pictures.contains(id);
        let (name, view) = (label.map(|l| l.0.clone()).unwrap_or_default(), label.map(|l| l.1).filter(|_| pictured));
        let numbers: Vec<u32> = held.iter().map(|h| h.1).collect();
        let twin = (0..places.len()).find(|&i| !numbers.is_empty() && places[i].name == name && (known[i].0, &known[i].1) == (view, &numbers));
        let n = twin.unwrap_or_else(|| {
            places.push(Place { id: id.clone(), name, region: region(id), map: pictured, ..Place::default() });
            known.push((view, numbers));
            places.len() - 1
        });
        let place = &mut places[n];
        let own = place.id.clone();
        place_of.insert(id.clone(), own);
        let point = |at: [f32; 2]| view.map(|v| v.at(at));
        place.exits.extend(map.exits.iter().map(|(to, at)| Exit { to: to.clone(), at: point(*at) }));
        for (n, number, item, count) in held {
            if !place.chests.iter().any(|c| c.number == number) {
                let at = map.chests.iter().find(|(k, _)| *k == n).and_then(|(_, at)| point(*at));
                place.chests.push(Chest { number, item, count, at });
            }
        }
    }
    for p in &mut places {
        let mut exits: Vec<Exit> = Vec::new();
        for e in p.exits.drain(..) {
            let Some(to) = place_of.get(&e.to).filter(|to| **to != p.id) else { continue };
            if !exits.iter().any(|x| x.to == *to && x.at == e.at) {
                exits.push(Exit { to: to.clone(), at: e.at });
            }
        }
        p.exits = exits;
    }
    let spot = |(map, at): RawSpot| {
        let place = place_of.get(&map)?.clone();
        Some(Spot { place, at: labels.get(&map).filter(|_| pictures.contains(&map)).map(|l| l.1.at(at)) })
    };
    let players = players.into_iter().map(|(mut player, raw)| {
        for spot in raw.into_iter().filter_map(spot) {
            if !player.spots.contains(&spot) {
                player.spots.push(spot);
            }
        }
        // The price table has a line for everybody: it counts only for those who can be found.
        if player.spots.is_empty() {
            player.search = None;
            player.recruitment = None;
        }
        player
    });
    let players: Vec<Scouted> = players.filter(|p| !p.spots.is_empty() || !left_over(japanese, &p.name)).collect();
    let of_ie2 = |of: fn(u16) -> Option<&'static str>, shop: &Shop| (game == "ie2").then(|| of(shop.id)).flatten();
    let shops: Vec<Counter> = shops.into_iter().map(|(shop, map)| Counter { place: map.and_then(|m| place_of.get(&m).cloned()), edition: of_ie2(ie2_shop_edition, &shop), after: of_ie2(ie2_shop_after, &shop), shop }).collect();

    // A map with nothing in it, no shop and no way in is a scene of the story.
    let used: HashSet<String> = places.iter().flat_map(|p| p.exits.iter().map(|e| e.to.clone())).chain(players.iter().flat_map(|p| p.spots.iter().map(|s| s.place.clone()))).chain(shops.iter().filter_map(|s| s.place.clone())).collect();
    places.retain(|p| !p.exits.is_empty() || !p.chests.is_empty() || used.contains(&p.id));

    let kept: HashSet<&String> = places.iter().map(|p| &p.id).collect();
    let mut by_name: BTreeMap<(String, u16), Vec<Spot>> = BTreeMap::new();
    for (uid, name, raw) in people.into_iter().filter(|(_, name, _)| !left_over(japanese, name)) {
        let Some(spot) = spot(raw).filter(|s| kept.contains(&s.place)) else { continue };
        let spots = by_name.entry((name, uid)).or_default();
        if !spots.contains(&spot) {
            spots.push(spot);
        }
    }
    let people = by_name.into_iter().map(|((name, uid), spots)| Person { uid, name, spots }).collect();

    techniques.retain(|t| !t.name.is_empty());
    teams.retain(|t| !left_over(japanese, &t.name));
    World { game, shops, items: known_items(items, japanese), item_art: None, item_details: BTreeMap::new(), stat_curves: Vec::new(), scenes: Vec::new(), techniques, teams, places, players, people }
}

/// A name left in Japanese on a cartridge in another language: a record its game never shows.
fn left_over(japanese: bool, name: &str) -> bool {
    !japanese && name.chars().any(|c| matches!(c, '\u{3040}'..='\u{30FF}' | '\u{4E00}'..='\u{9FFF}'))
}

/// The two story identities share no UID or portrait. Their names are still read from the cartridge.
fn story_identity(uid: u16) -> Option<u16> {
    match uid { 1308 => Some(2151), 2151 => Some(1308), _ => None }
}

/// The two exclusive story teams (the same tables exist in both cartridges; match availability is
/// selected by game code). Team numbers, not language-specific names or table row indices.
fn team_edition(number: u16) -> Option<&'static str> {
    match number { 47 => Some("fire"), 48 => Some("ice"), _ => None }
}

/// Other edition-exclusive recruitments checked in the game. Generic team variants are inferred
/// from the original team number, not the name. The linked-version team is intentionally untagged.
fn player_edition(uid: u16, team: Option<u8>) -> Option<&'static str> {
    match uid {
        2470 | 2473 => Some("fire"),
        2471 | 2475 => Some("ice"),
        _ => team_edition(u16::from(team?)),
    }
}

/// Alternate names from `unitbase.dat` that differ from the search entry's `name`/`nickname`.
fn player_aliases(japanese: bool, name: &str, nickname: &str, unit_name: &str, unit_short: &str) -> Vec<String> {
    let mut out = Vec::new();
    extend_aliases(japanese, name, nickname, &mut out, [unit_name, unit_short]);
    out
}

fn extend_aliases<'a>(japanese: bool, name: &str, nickname: &str, out: &mut Vec<String>, candidates: impl IntoIterator<Item = &'a str>) {
    let mut seen: HashSet<String> = [name, nickname].into_iter().chain(out.iter().map(String::as_str))
        .map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    for candidate in candidates {
        let trimmed = candidate.trim();
        if trimmed.is_empty() || trimmed == "???" || left_over(japanese, trimmed) {
            continue;
        }
        let key = trimmed.to_lowercase();
        if seen.insert(key) {
            out.push(trimmed.to_string());
        }
    }
}

/// The items a player can know: the points found in chests, which the game keeps as nameless items,
/// get a kind of their own (`friendship`, `money`), and the reserved lines are left out.
fn known_items(items: Vec<Item>, japanese: bool) -> Vec<Item> {
    let named = items.into_iter().filter_map(|mut i| {
        match i.id {
            0 => return None,
            FRIENDSHIP | MONEY => {
                i.kind = if i.id == MONEY { "money" } else { "friendship" }.into();
                i.name = String::new();
            }
            _ if left_over(japanese, &i.name) => return None,
            _ => {}
        }
        Some(i)
    });
    named.collect()
}

/// A map's picture (art.rs `picture`) as a PNG.
fn png(pac: &[u8]) -> Option<Vec<u8>> {
    let (w, h, rgb) = art::picture(pac, 32)?;
    let h = h.min(MAP_SIZE as usize);
    art::png(w, h, &rgb[..w * h * 3], 3, 1).ok()
}

fn open(cartridge: &Path) -> Result<NdsFile, String> {
    NdsFile::open(cartridge).map_err(|_| String::from(fail("world.noCartridge")))
}

pub fn data(cartridge: &Path) -> Result<World, String> {
    read(&mut open(cartridge)?)
}

/// The picture of a place's map, as a PNG.
pub fn picture<R: Read + Seek>(nds: &mut NdsFile<R>, map: &str) -> Option<Vec<u8>> {
    let map = map_id(map.as_bytes()).filter(|id| id.len() == map.len())?;
    let layout = Layout::of_code(&nds.code());
    png(&Files { nds, layout }.picture(map)?)
}

pub fn picture_of(cartridge: &Path, map: &str) -> Result<Vec<u8>, String> {
    picture(&mut open(cartridge)?, map).ok_or_else(|| fail("world.unreadable").into())
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn u16s(v: &[u16]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    pub(super) fn u32s(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    pub(super) fn fixed(v: f32) -> (u8, i32) {
        (FIXED, (v * 4096.0) as i32)
    }

    pub(super) fn record(index: u16, op: u16, args: &[(u8, i32)]) -> Vec<u8> {
        let mut kinds = vec![0u8; args.len().div_ceil(2).next_multiple_of(4)];
        for (i, a) in args.iter().enumerate() {
            kinds[i / 2] |= a.0 << (4 * (i % 2));
        }
        let mut d = u16s(&[index, (8 + kinds.len() + 4 * args.len()) as u16, op]);
        d.extend([args.len() as u8, 0]);
        d.extend(kinds);
        d.extend(args.iter().flat_map(|a| a.1.to_le_bytes()));
        d
    }

    fn string(index: u16, arg: u16, text: &[u8]) -> Vec<u8> {
        let mut d = u16s(&[index, arg, (8 + text.len() + 1) as u16, 0]);
        d.extend(text);
        d.push(0);
        d
    }

    /// A script: its records, then its strings.
    pub(super) fn script(rows: &[Vec<u8>], texts: &[Vec<u8>]) -> Vec<u8> {
        let mut d = b"SSD\0".to_vec();
        d.resize(0x20, 0);
        d[0x10..0x14].copy_from_slice(&(rows.concat().len() as u32).to_le_bytes());
        d.extend(rows.concat());
        d.extend(texts.concat());
        d
    }

    fn pack(entries: &[(u32, Vec<u8>)]) -> Pack {
        let (mut pkh, mut body) = (b"PackNum\0".to_vec(), Vec::new());
        pkh.resize(0x30, 0);
        for (k, d) in entries {
            pkh.extend(u32s(&[*k, body.len() as u32, d.len() as u32]));
            body.extend(d);
        }
        Pack::parse(&pkh, body).unwrap()
    }

    #[test]
    fn maps_and_numbers() {
        assert_eq!(map_of_number(8302).as_deref(), Some("mr02b02"));
        assert_eq!(map_of_number(9001).as_deref(), Some("mr02i01"));
        assert_eq!(map_of_number(12), None);
        assert_eq!(map_id(b"mr02b02_mn"), Some("mr02b02"));
        for wrong in [&b"mr02x02"[..], b"mr0", b"mrabcde", b"\xff\xfe\xff\xfe\xff\xfe\xff"] {
            assert_eq!(map_id(wrong), None);
        }
    }

    #[test]
    fn teams_and_their_places() {
        let who = |uid: u16| (uid != 99).then(|| Member { uid, name: format!("P{uid}"), position: "MF".into(), element: "fire".into(), shirt: 0, at: None });
        let places: Vec<[u16; 2]> = (1..=11).map(|n| [n, n]).chain([[0, 0], [99, 3], [12, 18]]).collect();
        let fmt = editor::tests::tables().formation_table().to_vec();
        let named = |name: &str, places: &[[u16; 2]]| sides([(4, name.to_string(), 10, 1, places)].into_iter(), &fmt, who, |id| vec![[id, 20]]);
        let all = named("Raimon", &places);
        assert_eq!((all[0].players.len(), all[0].captain, all[0].matches.clone()), (12, 10, vec![[4, 20]]));
        assert_eq!((all[0].players[11].uid, all[0].players[11].shirt, all[0].players[11].at), (12, 18, None), "the bench has no place");
        // Its first eleven out of order: the shirts say who plays where.
        let mut mixed = places.clone();
        mixed.swap(0, 10);
        assert_eq!(named("Raimon", &mixed), all);
        for spare in ["", "???", "OSK-B01", "ÉQUIPE TEST 615"] {
            assert!(named(spare, &places).is_empty(), "{spare}");
        }
        assert!(named("Raimon", &places[..10]).is_empty(), "not a whole side");
    }

    #[test]
    fn a_map_script() {
        let mut exit = vec![fixed(1.5), fixed(0.0), fixed(-2.0)];
        exit.push((3, 0));
        let door = |n| vec![(1, n), (1, 2)];
        let area = |x| vec![(1, 0), fixed(x), fixed(0.0), fixed(4.0)];
        let d = script(
            &[record(1, MAP_NAME, &[(3, 0)]), record(2, EXIT, &exit), record(3, AREA, &area(7.0)), record(4, AREA_USE, &door(DOOR)), record(5, AREA, &area(9.0)), record(6, AREA_USE, &door(CHEST)), record(7, AREA_USE, &door(CHEST))],
            &[string(1, 0, b"mr02b02"), string(2, 3, b"mr02b03"), string(4, 1, b"mr02i11")],
        );
        let (id, map) = raw_map(&d, Header::Long).unwrap();
        assert_eq!(id, "mr02b02");
        assert_eq!(map.exits, [("mr02b03".to_string(), [1.5, -2.0]), ("mr02i11".to_string(), [7.0, 4.0])]);
        assert_eq!(map.chests, [(2, [9.0, 4.0])], "a use without an area is not a chest");
        // Cut anywhere, a script is never read past its end.
        for n in 0..d.len() {
            let _ = raw_map(&d[..n], Header::Long);
            let _ = raw_map(&d[..n], Header::Short);
        }
    }

    #[test]
    fn a_label_and_its_scale() {
        let args = [(1, 1), (3, 0), (3, 0), fixed(128.0), fixed(100.0), fixed(4.0), fixed(2.0), (1, 1)];
        let mut text = Vec::new();
        let words = [string(9, 2, b"mr02b02_mn"), string(9, 3, b"key")].concat();
        text.extend((words.len() as u32).to_le_bytes());
        text.extend(words);
        let scripts = pack(&[(83_000_100, script(&[record(9, LABEL, &args)], &[]))]);
        let texts = pack(&[(83_000_100, text)]);
        let known = HashMap::from([(b"key".to_vec(), "Tower".to_string())]);
        let l = labels(&scripts, &texts, Layout::Ie1, &known);
        let (name, view) = &l["mr02b02"];
        assert_eq!(name, "Tower");
        assert_eq!(view.at([10.0, -20.0]), [168.0, 60.0]);
        assert_eq!(view.at([1000.0, -1000.0]), [256.0, 0.0], "kept on the picture");
        assert!(labels(&scripts, &texts, Layout::Ie2, &known).is_empty(), "IE2's maps have other numbers");
        assert_eq!(labels(&scripts, &texts, Layout::Ie1, &HashMap::new())["mr02b02"].0, "key");
    }

    #[test]
    fn where_a_player_waits() {
        let place = |i, kind, x: f32| record(i, CHARACTER, &[(kind, 7), (1, 0), fixed(x), fixed(0.0), fixed(3.0)]);
        let s = script(&[place(5, VARIABLE, 1.0), place(12, VARIABLE, 2.0), place(13, 1, 9.0), place(14, VARIABLE, 2.0)], &[]);
        let text = [string(2, 0, b"mr02b03"), string(10, 0, b"mr02b04"), string(11, 0, b"mr02b05_mn"), string(20, 0, b"mr02b08")].concat();
        assert_eq!(spots(&s, &strings(&text, Header::Long)), [("mr02b03".to_string(), [1.0, 3.0]), ("mr02b04".to_string(), [2.0, 3.0])]);
    }

    #[test]
    fn who_stands_on_a_map() {
        let place = |kind, who, x: f32| record(1, CHARACTER, &[(kind, who), (1, 0), fixed(x), fixed(0.0), fixed(3.0)]);
        let s = script(&[place(NUMBER, 7, 1.0), place(VARIABLE, 7, 2.0), place(NUMBER, 70_000, 4.0), place(NUMBER, 8, 5.0), record(2, CHARACTER, &[(NUMBER, 9)])], &[]);
        assert_eq!(people(&s), [(7, [1.0, 3.0]), (8, [5.0, 3.0])], "known when it is written, with a place");
        let unit = |name: &[u8], face: u16| {
            let mut u = vec![0u8; editor::UNIT];
            u[..name.len()].copy_from_slice(name);
            u[PORTRAIT..PORTRAIT + 2].copy_from_slice(&face.to_le_bytes());
            u
        };
        // Their own portrait, their own under another number, none, somebody else's, no name, one that is not there.
        let units = [unit(b"Ann", 1), unit(b"Ann", 1), unit(b"Boy", 0), unit(b"Girl", 1), unit(b"", 5), unit(b"Lost", 99), unit(b"Boy", 0)].concat();
        let known: BTreeMap<_, _> = with_a_face(&units, &u16s(&[1, 2, 3, 4, 5, 6, 0])).into_iter().collect();
        assert_eq!(known, BTreeMap::from([(1, "Ann".to_string()), (2, "Ann".to_string())]));
        let text = |s: Vec<u8>| [(s.len() as u32).to_le_bytes().to_vec(), s].concat();
        let texts = pack(&[(83_000_100, text(string(1, 0, b"x_mn"))), (83_000_101, text(string(1, 0, b"mr02b02_mn"))), (25_040_001, text(string(1, 0, b"mr02b03_mn")))]);
        assert_eq!(maps_named(&texts, Layout::Ie1), [(83_000_101, "mr02b02".to_string())]);
    }

    #[test]
    fn chests_that_hold_something() {
        let object = |n: u8, kind: u8, number: u32| {
            let mut o = vec![0u8; OBJECT];
            (o[0], o[1]) = (n, kind);
            o[40..44].copy_from_slice(&number.to_le_bytes());
            o
        };
        let mut objects = u32s(&[4, 0, 0, 0]);
        objects.extend([object(1, 3, 1), object(2, 1, 1), object(3, 3, 2), object(4, 3, 99), object(5, 3, 1)].concat());
        let mut table = vec![0u8; 48];
        table[16..20].copy_from_slice(&u16s(&[11, 2]));
        assert_eq!(chests(&objects, &table), [(1, 1, 11, 2)], "no empty chest, other thing, line past the table or object past the count");
    }

    #[test]
    fn names_from_the_program() {
        const BASE: u32 = 0x0200_0000;
        // Names: two Japanese keys, their numbers (1, 0) and the translations by number.
        let mut d = b"\x90\xb3\x96\xe5\x83\x47\x83\x8a\x83\x41\0\0key2\0\0\0\0Gate\0\0\0\0Court\0\0\0".to_vec();
        let (key2, one, two) = (12, 20, 28);
        assert_eq!(d.len(), 36);
        let numbers = d.len() as u32;
        d.extend(u32s(&[1, 0]));
        let keys = d.len() as u32;
        d.extend(u32s(&[BASE, BASE + key2, 0, BASE + two, BASE + one]));
        d.extend(u32s(&[BASE + numbers, BASE + keys]));
        let names = translations(&d, BASE);
        assert_eq!(names[&b"\x90\xb3\x96\xe5\x83\x47\x83\x8a\x83\x41"[..]], "Gate");
        assert_eq!(names[&b"key2"[..]], "Court");
        assert!(translations(&d[..40], BASE).is_empty());
        assert!(translations(&[], BASE).is_empty());
    }

    #[test]
    fn regions_and_shops_of_ie2() {
        assert_eq!([region_of("mr02b02"), region_of("mr09b01"), region_of("mr16i20"), region_of("mr17d00"), region_of("mr99i03")], [1, 2, 9, 6, 0]);
        assert_eq!(ie2_shop_place(5).as_deref(), Some("mr09i01"));
        assert_eq!(ie2_shop_place(25).as_deref(), Some("mr15i03"));
        assert_eq!([1, 2, 30, 17, 31, 27].map(|n| ie2_shop_place(n).unwrap()), ["mr02i02", "mr02i07", "mr02i07", "mr13i01", "mr13i01", "mr16b07"]);
        assert_eq!([ie2_shop_place(0), ie2_shop_place(32), ie2_shop_place(36)], [None, None, None]);
        assert_eq!((ie2_shop_edition(2), ie2_shop_edition(30), ie2_shop_edition(1)), (Some("fire"), Some("ice"), None));
        assert_eq!((ie2_shop_after(1), ie2_shop_after(5)), (Some("cybertech"), None));
        assert_eq!([22_101_200, 22_501_102, 22_510_201, 25_030_702, 29_010_000].map(chapter_of_scene), [Some(10), Some(11), Some(2), None, None]);
        assert!(left_over(false, "\u{7194}\u{8840}") && !left_over(true, "\u{7194}\u{8840}") && !left_over(false, "Épée"));
    }

    #[test]
    fn player_aliases_keeps_distinct_names() {
        assert_eq!(player_aliases(false, "Mark Evans", "Mark", "mark evans", "Endou"), vec!["Endou"]);
        assert_eq!(player_aliases(false, "Mark Evans", "", "Mamoru Endou", "Endou"), vec!["Mamoru Endou", "Endou"]);
        assert!(player_aliases(false, "Mark Evans", "Mark", "???", "").is_empty());
        assert_eq!(player_aliases(false, "A", "B", "C", "c"), vec!["C"]);
        assert!(player_aliases(false, "Mark Evans", "Mark", "円堂守", "円堂").is_empty());
        assert_eq!(player_aliases(true, "Mark Evans", "Mark", "円堂守", "円堂"), vec!["円堂守", "円堂"]);
    }

    #[test]
    fn edition_and_story_variants_are_not_confused() {
        assert_eq!(team_edition(47), Some("fire"));
        assert_eq!(team_edition(48), Some("ice"));
        assert_eq!(team_edition(49), None);
        assert_eq!(player_edition(2270, Some(48)), Some("ice"));
        assert_eq!(player_edition(2089, Some(49)), None);
        assert_eq!(player_edition(2470, Some(1)), Some("fire"));
        assert_eq!(story_identity(2151), Some(1308));
        assert_eq!(story_identity(1308), Some(2151));
        let mut aliases = vec!["Second name".into()];
        extend_aliases(false, "First name", "Short", &mut aliases, ["second name", "Third name", "???"]);
        assert_eq!(aliases, vec!["Second name", "Third name"]);
    }

    #[test]
    fn a_map_name_is_checked_before_reading() {
        let rom = vec![0u8; 0x400];
        let mut nds = NdsFile::from_bytes(&rom).unwrap();
        for wrong in ["", "../../x", "mr02b02/../x", "mr02b0"] {
            assert_eq!(picture(&mut nds, wrong), None);
        }
        assert!(read(&mut nds).is_err());
    }

    /// With real cartridges: IE_TEST_ROM=…/ie1.nds cargo test --lib world -- --ignored --nocapture
    /// (IE_TEST_OUT=….json keeps what was read, out of the repository).
    #[test]
    #[ignore]
    fn real_cartridge() {
        let Some(mut nds) = std::env::var("IE_TEST_ROM").ok().and_then(|p| NdsFile::open(Path::new(&p)).ok()) else {
            eprintln!("IE_TEST_ROM not given or not there: skipped");
            return;
        };
        let start = std::time::Instant::now();
        let w = read(&mut nds).unwrap();
        let spots: usize = w.players.iter().map(|p| p.spots.len()).sum();
        let profiles = w.players.iter().filter(|p| !p.position.is_empty() && !p.profile.is_empty()).count();
        let named_players = w.players.iter().filter(|p| !p.position.is_empty()).count();
        assert!(profiles * 100 >= named_players * 95, "profiles from unitbase.STR");
        assert_eq!(w.stat_curves.len(), 6, "six base-stat growth curves from status_up.dat");
        assert!(w.players.iter().filter(|p| p.stats.len() == 9 && p.growth.len() == 9).count() * 100 >= named_players * 95, "player-specific growth indices");
        let chests: usize = w.places.iter().map(|p| p.chests.len()).sum();
        println!("{} in {:?}: {} places, {} players, {spots} spots, {chests} chests, {} characters", w.game, start.elapsed(), w.places.len(), w.players.len(), w.people.len());
        if w.game == "ie2" {
            let chapter = |id: u16| w.scenes.iter().find(|m| m.id == id).map(|m| m.chapter);
            assert_eq!((chapter(11), chapter(28), chapter(34)), (Some(10), Some(10), None), "the three matches against the Dark Emperors");
        }
        assert!(w.people.len() > 20, "the characters of the story");
        let art = w.item_art.as_ref().expect("item icons from the cartridge");
        let shown = w.items.iter().filter(|i| art.by_item.contains_key(&i.id)).count();
        assert!(shown > 100 && shown * 100 >= w.items.len() * 95, "named items have actual icons");
        println!("{shown} items with cartridge icons ({} distinct images)", art.images.len());
        let descriptions = w.item_details.values().filter(|d| !d.description.is_empty()).count();
        let equipment = w.item_details.values().filter(|d| d.bonuses.is_some()).count();
        assert!(descriptions * 100 >= w.items.len() * 95, "the descriptions in the cartridge's item text table");
        assert!(equipment > 100, "the signed statistics in the equipment table");
        println!("{descriptions} descriptions, {equipment} equipment bonus rows");
        let move_descriptions = w.techniques.iter().filter(|m| !m.description.is_empty()).count();
        assert!(move_descriptions * 100 >= w.techniques.len() * 95, "technique descriptions from command.STR");
        assert!(w.techniques.iter().any(|m| m.capability == Some("long")));
        assert!(w.techniques.iter().all(|m| m.capability != Some("chain")), "only IE3 has chains");
        assert!(w.techniques.iter().any(|m| m.capability == Some("block")));

        if nds.code().starts_with(b"BE") {
            let from = w.players.iter().find(|p| p.uid == 1308).expect("story identity");
            let to = w.players.iter().find(|p| p.uid == 2151).expect("playable identity");
            assert!(to.aliases.contains(&from.name), "search uses either story identity");
            assert_eq!(w.players.iter().find(|p| p.uid == 2270).and_then(|p| p.edition), Some("ice"));
            assert_eq!(w.players.iter().find(|p| p.uid == 2089).and_then(|p| p.edition), None);
        }
        for p in w.places.iter().filter(|p| p.map) {
            assert!(picture(&mut nds, &p.id).is_some(), "{}", p.id);
        }
        if let Ok(out) = std::env::var("IE_TEST_OUT") {
            std::fs::write(out, serde_json::to_vec(&w).unwrap()).unwrap();
        }
    }
}
