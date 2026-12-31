//! The Inazuma Eleven 3 editor's items, shops, formations, matches and match rules (editor_3ds.rs
//! has the players, techniques and teams). `fmt.pkb`, `games.dat` and `gamerule.dat` have the
//! records of Inazuma Eleven 2, so its code reads and changes them (editor.rs, `Tables::of_3ds`);
//! `item.dat` and `shop.dat` have their own (the 3DS engine's `docs/IE3-WORLD.md`).
//!
//! `fmt.pkb` and `games.dat` are one for every language; the others are in each language's folder,
//! and a change is made in all of them.

use crate::cartridge_3ds::{B123Index, RomFs3ds};
use crate::editor::{self, Formation, Item, Match, Rule, Shop, Tables};
use crate::editor_3ds::{copy_lang, stat_byte, stat_raw, table_path, u16_at, Copies, Edited};
use crate::error::fail;
use crate::save_edit::{ie3_item_name, ie3_lang_order, read_b123_table, IE3_ITEM_RECORD, ITEM_COUNT};
use crate::saves::from_eu_text;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};

const ITEM_KIND: usize = 32;
/// Low and high byte, each hidden as the name's.
const ITEM_VALUE: [usize; 2] = [31, 34];
const ITEM_PRICE: [usize; 2] = [35, 30];
/// `shop.dat`: 35 item numbers a shop (32 on DS).
const SHOP: usize = 70;
pub const SHOP_ITEMS: usize = SHOP / 2;
const TEAM: usize = crate::editor_3ds::TEAM_RECORD;

/// The tables, as the cartridge has them.
#[derive(Debug, Clone, Default)]
pub struct Play {
    pub fmt: Vec<u8>,
    pub games: Vec<u8>,
    pub rules: Copies,
    pub items: Copies,
    pub shops: Copies,
    /// `ShopName.dat`, read only.
    pub shop_names: Copies,
    /// `itemsortlist.dat`, read only: the order of the items in the game's lists.
    pub sorted: Copies,
    /// `bgm_collection.bin`, read only: the titles of the music (Team Ogre Attacks! alone has it).
    pub music: Copies,
    /// `usearch.dat` and `HeadhuntData.dat`, for the randomizer: the players to recruit and what they ask for.
    pub search: Copies,
    pub transfers: Vec<u8>,
    /// The players each match's script names (world/ie3.rs).
    pub scenes: HashMap<u32, HashSet<u16>>,
}

/// What the mod changes of them (`editor.json`), in every language. The names are not changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayEdits {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shops: Vec<Shop>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formations: Vec<Formation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub matches: Vec<Match>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
}

/// What the window sends: a list not sent keeps the mod's changes of its kind.
#[derive(Debug, Clone, Default)]
pub struct Sent {
    pub items: Option<Vec<Item>>,
    pub shops: Option<Vec<Shop>>,
    pub formations: Option<Vec<Formation>>,
    pub matches: Option<Vec<Match>>,
    pub rules: Option<Vec<Rule>>,
}

/// What the editor shows of them, shaped as for Inazuma Eleven 1 and 2 (`editor::Data`): each list
/// as the mod makes it, and the game's own records of those it changes.
#[derive(Debug, Clone, Default, Serialize)]
pub struct PlayData {
    pub items: Vec<Item>,
    pub game_items: Vec<Item>,
    pub shops: Vec<Shop>,
    pub game_shops: Vec<Shop>,
    /// The items a shop can sell (`goods`).
    pub shop_items: Vec<u16>,
    /// The formations' names, the first one numbered 1.
    pub formations: Vec<String>,
    pub formation_spots: Vec<Vec<[u16; 3]>>,
    pub formation_places: Vec<Formation>,
    pub game_formations: Vec<Formation>,
    pub matches: Vec<Match>,
    pub game_matches: Vec<Match>,
    pub rules: Vec<Rule>,
    pub game_rules: Vec<Rule>,
    /// [team number, its players whom the scenes of its matches name]: without one of them the game stops
    /// (None: a script that is not known). The teams that are no opponent are not in the list.
    pub scene_players: Vec<(u16, Option<Vec<u16>>)>,
    /// [team number, team name], for the opponents.
    pub team_numbers: Vec<(u16, String)>,
    /// [n, title] of the tracks a match can play (P<n>).
    pub music_titles: Vec<(u16, String)>,
}

fn bad(what: &str, value: impl std::fmt::Display) -> String {
    fail("editor.badValue").with("what", what).with("value", value).into()
}

fn hidden16(rec: &[u8], [lo, hi]: [usize; 2]) -> u16 {
    u16::from_le_bytes([stat_byte(rec[lo]), stat_byte(rec[hi])])
}

fn put_hidden16(rec: &mut [u8], at: [usize; 2], v: u16) {
    for (at, b) in at.into_iter().zip(v.to_le_bytes()) {
        rec[at] = stat_raw(b);
    }
}

fn item_of(rec: &[u8], id: u16) -> Item {
    let kind = match stat_byte(rec[ITEM_KIND]) {
        18 => 17, // the tactics that are special techniques
        k => k,
    };
    Item { id, name: ie3_item_name(rec), kind: editor::item_kind(kind).into(), value: hidden16(rec, ITEM_VALUE), price: hidden16(rec, ITEM_PRICE) }
}

/// The items that have a name.
pub(crate) fn items_of(table: &[u8]) -> Vec<Item> {
    let one = |(id, r): (usize, &[u8])| item_of(r, id as u16);
    table.chunks_exact(IE3_ITEM_RECORD).take(ITEM_COUNT).enumerate().skip(1).map(one).filter(|i| !i.name.trim().is_empty()).collect()
}

/// The shops that sell something, named by the lines of `ShopName.dat` ("0": a line without a shop).
pub(crate) fn shops_of(table: &[u8], names: &[u8]) -> Vec<Shop> {
    let names: Vec<String> = names.split(|&c| c == b'\n').map(|l| from_eu_text(l.strip_suffix(b"\r").unwrap_or(l))).collect();
    let one = |(id, r): (usize, &[u8])| Shop { id: id as u16, name: names.get(id).cloned().unwrap_or_default(), items: r.chunks_exact(2).map(|i| u16_at(i, 0)).filter(|&i| i != 0).collect() };
    table.chunks_exact(SHOP).take(u16::MAX as usize).enumerate().map(one).filter(|s| !s.items.is_empty() && s.name != "0").collect()
}

/// `bgm_collection.bin`: 144 bytes a track, its name (16 bytes, "P11") then its title. Those a match plays.
fn track_titles(table: &[u8]) -> Vec<(u16, String)> {
    let one = |r: &[u8]| Some((from_eu_text(&r[..16]).strip_prefix('P')?.parse().ok()?, from_eu_text(&r[16..])));
    table.chunks_exact(144).filter_map(one).filter(|(_, title)| !title.is_empty()).collect()
}

fn set_item(table: &mut [u8], it: &Item) -> Result<(), String> {
    let known = |r: &&mut [u8]| !ie3_item_name(r).trim().is_empty();
    let rec = table.chunks_exact_mut(IE3_ITEM_RECORD).nth(it.id as usize).filter(known).ok_or_else(|| bad("id", it.id))?;
    put_hidden16(rec, ITEM_VALUE, it.value);
    put_hidden16(rec, ITEM_PRICE, it.price);
    Ok(())
}

/// The items a shop can sell: those with a name that are in the game's order of items. Another one
/// (some boots a team wears, the formations) is an empty line that costs nothing (seen in the game).
fn goods(items: &[u8], sorted: &[u8]) -> Vec<u16> {
    let order: HashSet<u16> = sorted.chunks_exact(2).map(|b| u16_at(b, 0)).collect();
    items_of(items).into_iter().map(|i| i.id).filter(|id| order.is_empty() || order.contains(id)).collect()
}

/// The items a shop sells; the game lists them in its own order. What it sells already is accepted.
fn set_shop(table: &mut [u8], s: &Shop, goods: &[u16]) -> Result<(), String> {
    let rec = table.chunks_exact_mut(SHOP).nth(s.id as usize).ok_or_else(|| bad("id", s.id))?;
    if s.items.is_empty() || s.items.len() > SHOP_ITEMS {
        return Err(bad("items", s.items.len()));
    }
    if let Some(id) = s.items.iter().find(|&&i| i == 0 || (!goods.contains(&i) && !rec.chunks_exact(2).any(|b| u16_at(b, 0) == i))) {
        return Err(bad("item", id));
    }
    for (slot, i) in rec.chunks_exact_mut(2).zip(s.items.iter().copied().chain(std::iter::repeat(0))) {
        slot.copy_from_slice(&i.to_le_bytes());
    }
    Ok(())
}

/// No script in an editor.json: the game's (editor.rs `keep_u32`).
const KEEP_SCRIPT: u32 = u32::MAX;
/// The rules from this one on are those of the matches of four.
const FOUR_A_SIDE: u16 = 80;

pub(crate) fn small(rule: u16) -> bool {
    rule >= FOUR_A_SIDE
}

/// The script most matches have, with full teams then of four: no team's own scenes.
fn usual_scripts(matches: &[Match]) -> [Option<u32>; 2] {
    [false, true].map(|four| {
        let mut count = std::collections::BTreeMap::new();
        matches.iter().filter(|m| small(m.rule) == four).for_each(|m| *count.entry(m.script).or_insert(0) += 1);
        count.into_iter().max_by_key(|&(_, n)| n).filter(|&(_, n)| n > 1).map(|(s, _)| s)
    })
}

impl Play {
    pub fn read<R: Read + Seek>(b123: &B123Index, romfs: &mut RomFs3ds<R>, tree: &str) -> Play {
        let mut all = |name: &str| -> Copies {
            ie3_lang_order(None).into_iter().filter_map(|lang| read_b123_table(b123, romfs, &table_path(lang, tree, name)).map(|t| (lang.to_string(), t))).collect()
        };
        let (rules, items, shops, shop_names, sorted) = (all("gamerule.dat"), all("item.dat"), all("shop.dat"), all("ShopName.dat"), all("itemsortlist.dat"));
        let (search, music) = (all("usearch.dat"), all("bgm_collection.bin"));
        let mut one = |name: &str| read_b123_table(b123, romfs, &table_path("", tree, name)).unwrap_or_default();
        let (fmt, games, transfers) = (one("fmt.pkb"), one("games.dat"), one("HeadhuntData.dat"));
        Play { fmt, games, rules, items, shops, shop_names, sorted, music, search, transfers, scenes: crate::world::ie3::scene_players(b123, romfs, tree) }
    }

    /// The items as the cartridge has them (the same numbers and kinds in every language).
    pub(crate) fn game_items(&self) -> Vec<Item> {
        copy_lang(&self.items, None).map(|(_, t)| items_of(t)).unwrap_or_default()
    }

    fn goods(&self, lang: Option<&str>) -> Vec<u16> {
        let of = |copies| copy_lang(copies, lang).map_or(&[][..], |(_, t)| t.as_slice());
        goods(of(&self.items), of(&self.sorted))
    }

    /// The players of the team `number` that the scenes of its matches name; None when one of its matches
    /// has a script that is not known.
    pub(crate) fn named_in_scenes(&self, matches: &[Match], number: u16) -> Option<HashSet<u16>> {
        let usual = usual_scripts(matches);
        let scripts = matches.iter().filter(|m| m.opponent == number && !usual.contains(&Some(m.script)));
        scripts.map(|m| self.scenes.get(&m.script)).try_fold(HashSet::new(), |mut all, s| {
            all.extend(s?);
            Some(all)
        })
    }

    /// The tables Inazuma Eleven 2's code reads, with one language's rules and teams.
    fn ds(&self, rules: &[u8], team: &[u8]) -> Tables {
        // The number and the name are at the same place in its shorter record.
        let team = team.chunks_exact(TEAM).flat_map(|r| &r[..editor::TEAM]).copied().collect();
        Tables::of_3ds(self.fmt.clone(), self.games.clone(), rules.to_vec(), team)
    }

    /// The tables with the edits, for each language that has them. `teams`: `team.pkb`.
    pub fn apply(&self, edits: &PlayEdits, teams: &Copies) -> Result<Vec<Edited<'_>>, String> {
        let mut out = Vec::new();
        let team = copy_lang(teams, None).map_or(&[][..], |(_, t)| t.as_slice());
        let rules = copy_lang(&self.rules, None).map_or(&[][..], |(_, t)| t.as_slice());
        let mut ds = self.ds(rules, team);
        let usual = usual_scripts(&ds.matches());
        for m in &edits.matches {
            let mut m = m.clone();
            // The scenes of a story match call its own opponent's players: with another team the
            // game stops at the kick-off (seen on match 8). The match takes the script of the friendly matches.
            if ds.games.len() / editor::MATCH > m.id as usize {
                let game = ds.game_match(m.id);
                let its_own = m.opponent == game.opponent && small(m.rule) == small(game.rule);
                if !its_own && [game.script, KEEP_SCRIPT].contains(&m.script) {
                    m.script = usual[usize::from(small(m.rule))].unwrap_or(m.script);
                } else if its_own && usual.contains(&Some(m.script)) {
                    m.script = game.script; // its own opponent again: its scenes too
                }
            }
            ds.set_match(&m)?;
        }
        edits.formations.iter().try_for_each(|f| ds.set_formation(f))?;
        for (file, game, now) in [("fmt.pkb", &self.fmt, ds.fmt), ("games.dat", &self.games, ds.games)] {
            out.push(Edited { file, lang: String::new(), game: game.as_slice(), now });
        }
        for (lang, table) in &self.rules {
            let mut ds = Tables::of_3ds(Vec::new(), Vec::new(), table.clone(), Vec::new());
            for r in &edits.rules {
                ds.set_rule(r)?;
                end_with_the_time(&mut ds.gamerule[r.id as usize * editor::RULE..][..editor::RULE]);
            }
            out.push(Edited { file: "gamerule.dat", lang: lang.clone(), game: table.as_slice(), now: ds.gamerule });
        }
        for (lang, table) in &self.items {
            let mut now = table.clone();
            edits.items.iter().try_for_each(|i| set_item(&mut now, i))?;
            out.push(Edited { file: "item.dat", lang: lang.clone(), game: table.as_slice(), now });
        }
        for (lang, table) in &self.shops {
            let mut now = table.clone();
            let goods = self.goods(Some(lang));
            edits.shops.iter().try_for_each(|s| set_shop(&mut now, s, &goods))?;
            out.push(Edited { file: "shop.dat", lang: lang.clone(), game: table.as_slice(), now });
        }
        Ok(out)
    }

    /// The lists, with the names of `lang` when the cartridge has it.
    pub fn data(&self, edits: &PlayEdits, teams: &Copies, lang: Option<&str>) -> Result<PlayData, String> {
        let tables = self.apply(edits, teams)?;
        let now = |file: &str, lang: &str| tables.iter().find(|e| e.file == file && e.lang == lang).map_or(&[][..], |e| e.now.as_slice());
        let of = |copies: &Copies| copy_lang(copies, lang).cloned().unwrap_or_default();
        let mut d = PlayData::default();

        let (item_lang, item) = of(&self.items);
        d.items = items_of(now("item.dat", &item_lang));
        d.game_items = items_of(&item).into_iter().filter(|i| edits.items.iter().any(|e| e.id == i.id)).collect();
        d.shop_items = self.goods(lang);
        let ((shop_lang, shop), names) = (of(&self.shops), of(&self.shop_names).1);
        d.shops = shops_of(now("shop.dat", &shop_lang), &names);
        d.game_shops = shops_of(&shop, &names).into_iter().filter(|s| edits.shops.iter().any(|e| e.id == s.id)).collect();

        let ((rule_lang, rule), team) = (of(&self.rules), of(teams).1);
        let game = self.ds(&rule, &team);
        let mut ds = self.ds(now("gamerule.dat", &rule_lang), &team);
        (ds.fmt, ds.games) = (now("fmt.pkb", "").to_vec(), now("games.dat", "").to_vec());
        (d.formations, d.formation_spots, d.formation_places) = (game.formations(), ds.formation_spots(), ds.formation_list());
        d.game_formations = edits.formations.iter().map(|f| game.formation(f.id)).collect();
        (d.matches, d.game_matches) = (ds.matches(), edits.matches.iter().map(|m| game.game_match(m.id)).collect());
        let members: HashMap<u16, Vec<u16>> = team.chunks_exact(TEAM).map(|r| crate::editor_3ds::team_of(r, 0)).map(|t| (t.number, t.places.iter().map(|p| p[0]).filter(|&u| u != 0).collect())).collect();
        let ours = game.matches();
        let opponents: std::collections::BTreeSet<u16> = ours.iter().map(|m| m.opponent).collect();
        d.scene_players = opponents.into_iter().filter_map(|n| Some((n, members.get(&n)?))).map(|(n, all)| (n, self.named_in_scenes(&ours, n).map(|named| all.iter().copied().filter(|u| named.contains(u)).collect()))).collect();
        // The text is in this console's letters.
        let named = |mut r: Rule| {
            r.objective = from_eu_text(&rule[r.id as usize * editor::RULE..][0x20..editor::RULE]);
            r
        };
        d.rules = ds.rules().into_iter().map(named).collect();
        d.game_rules = edits.rules.iter().filter(|r| (r.id as usize + 1) * editor::RULE <= rule.len()).map(|r| named(game.rule(r.id))).collect();
        d.team_numbers = team.chunks_exact(TEAM).map(|r| crate::editor_3ds::team_of(r, 0)).map(|t| (t.number, t.name)).filter(|(_, n)| !n.trim().is_empty()).collect();
        d.music_titles = track_titles(&of(&self.music).1);
        Ok(d)
    }
}

impl PlayEdits {
    /// Each list sent replaces the mod's changes of its kind (what is as the game has it is dropped
    /// when the mod is written).
    pub fn take(&mut self, sent: Sent) {
        fn put<T>(to: &mut Vec<T>, sent: Option<Vec<T>>) {
            if let Some(sent) = sent {
                *to = sent;
            }
        }
        put(&mut self.items, sent.items);
        put(&mut self.shops, sent.shops);
        put(&mut self.formations, sent.formations);
        put(&mut self.matches, sent.matches);
        put(&mut self.rules, sent.rules);
    }

    /// Drops the records of `table` that change nothing; returns how many are left. Those of a table
    /// the cartridge does not give stay.
    pub(crate) fn keep_changed(&mut self, tables: &[Edited<'_>]) -> usize {
        // `id`: the record's number in the file.
        let changed = |file: &str, size: usize, id: usize| {
            let mut read = tables.iter().filter(|e| e.file == file && !e.game.is_empty()).peekable();
            read.peek().is_none() || read.any(|e| e.game.chunks_exact(size).nth(id) != e.now.chunks_exact(size).nth(id))
        };
        self.items.retain(|i| changed("item.dat", IE3_ITEM_RECORD, i.id as usize));
        self.shops.retain(|s| changed("shop.dat", SHOP, s.id as usize));
        self.formations.retain(|f| changed("fmt.pkb", editor::FORMATION, (f.id as usize).wrapping_sub(1)));
        self.matches.retain(|m| changed("games.dat", editor::MATCH, m.id as usize));
        self.rules.retain(|r| changed("gamerule.dat", editor::RULE, r.id as usize));
        self.items.len() + self.shops.len() + self.formations.len() + self.matches.len() + self.rules.len()
    }
}

/// `gamerule.dat` 0x06: extra time (its two halves), then the shoot-out.
const AFTER_TIME: u8 = 0x04 | 0x08 | 0x10;
/// Objective kind: hold out to the end.
const HOLD: u8 = 7;

/// When one side only has to hold out, the match ends with its time, as in the game's own rules of this kind.
/// With the flags of a story match it went on to extra time and the shoot-out, which decided it (seen on match 19).
fn end_with_the_time(rule: &mut [u8]) {
    if (rule[0] == HOLD) != (rule[2] == HOLD) {
        rule[6] &= !AFTER_TIME;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Objective;
    use crate::save_edit::tests::hide_ie3_item_name;

    fn put16(d: &mut [u8], at: usize, v: u16) {
        d[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }

    /// Made-up tables, with other bytes around what is changed: three items (the first without a
    /// name), two shops, one formation, two matches of two teams, one rule.
    fn play() -> (Play, Copies) {
        let mut items = vec![0xAD; IE3_ITEM_RECORD];
        for name in ["Water", "Boots"] {
            let mut r = hide_ie3_item_name(name.as_bytes());
            r[ITEM_KIND] = stat_raw(1);
            r[33] = 0x5A;
            put_hidden16(&mut r, ITEM_PRICE, 300);
            put_hidden16(&mut r, ITEM_VALUE, 25);
            items.extend(r);
        }
        let mut shops = vec![0; 2 * SHOP];
        put16(&mut shops, SHOP, 1);
        put16(&mut shops, SHOP + 2, 2);
        let mut fmt = vec![7; editor::FORMATION];
        fmt[5..0x30].fill(0);
        fmt[5..10].copy_from_slice(b"4-4-2");
        let mut games = vec![0; 2 * editor::MATCH];
        for (r, (team, half, music)) in games.chunks_exact_mut(editor::MATCH).zip([(9, 1, 33), (8, 2, 35)]) {
            (r[0], r[3], r[4], r[0x0A], r[0x0C], r[0x0E], r[0x0F], r[0x10], r[0x12]) = (team, 10, 66, 1, 77, half, 1, 0x80, music);
        }
        let mut rules = vec![0; 8 * editor::RULE];
        let r = &mut rules[4 * editor::RULE..5 * editor::RULE];
        (r[0], r[1], r[2], r[3], r[6]) = (1, 1, 1, 1, 0x23);
        put16(r, 8, 1800);
        r[0x20..0x23].copy_from_slice(b"Win");
        let mut team = vec![0; 2 * TEAM];
        for (r, (number, name)) in team.chunks_exact_mut(TEAM).zip([(8, b"Red"), (9, b"Sea")]) {
            r[..3].copy_from_slice(name);
            put16(r, 0x20, number);
        }
        // A track of a match, one of a place, one without a title.
        let mut music = vec![0; 3 * 144];
        for (r, (name, title)) in music.chunks_exact_mut(144).zip([(&b"P33"[..], &b"\xD9t\xBA"[..]), (b"M206", b"House"), (b"P35", b"")]) {
            r[..name.len()].copy_from_slice(name);
            r[16..16 + title.len()].copy_from_slice(title);
        }
        let two = |t: &Vec<u8>| -> Copies { vec![("en".into(), t.clone()), ("fr".into(), t.clone())] };
        (Play { fmt, games, rules: two(&rules), items: two(&items), shops: two(&shops), shop_names: vec![("en".into(), b"0\r\nPort\r\n".to_vec())], sorted: vec![], music: vec![("en".into(), music)], ..Default::default() }, two(&team))
    }

    fn differ(a: &[u8], b: &[u8]) -> Vec<usize> {
        assert_eq!(a.len(), b.len());
        (0..a.len()).filter(|&i| a[i] != b[i]).collect()
    }

    #[test]
    fn a_side_that_holds_out_ends_the_match_with_its_time() {
        let (mut p, teams) = play();
        for (_, t) in &mut p.rules {
            t[4 * editor::RULE + 6] = 0x3F;
        }
        let game = p.data(&PlayEdits::default(), &teams, None).unwrap().rules[0].clone();
        for (us, them, flags) in [(7, 6, 0x23), (8, 7, 0x23), (7, 7, 0x3F), (6, 8, 0x3F), (1, 1, 0x3F)] {
            let sides = [Objective { kind: us, count: 1 }, Objective { kind: them, count: 1 }];
            let e = PlayEdits { rules: vec![Rule { objectives: Some(sides), ..game.clone() }], ..Default::default() };
            let tables = p.apply(&e, &teams).unwrap();
            let rules: Vec<_> = tables.iter().filter(|t| t.file == "gamerule.dat").collect();
            assert_eq!(rules.len(), 2);
            for t in rules {
                assert_eq!(t.now[4 * editor::RULE + 6], flags, "{us} against {them}, {}", t.lang);
            }
        }
    }

    #[test]
    fn a_change_writes_its_own_bytes_in_every_language() {
        let (p, teams) = play();
        let mut e = PlayEdits::default();
        let d = p.data(&e, &teams, Some("fr")).unwrap();
        assert_eq!(d.items.iter().map(|i| (i.id, i.name.as_str(), i.kind.as_str(), i.value, i.price)).collect::<Vec<_>>(), [(1, "Water", "drink", 25, 300), (2, "Boots", "drink", 25, 300)]);
        assert_eq!(d.shops, [Shop { id: 1, name: "Port".into(), items: vec![1, 2] }]);
        assert_eq!((d.formations[0].as_str(), d.formation_places[0].places.len()), ("4-4-2", 11));
        assert_eq!(d.matches.iter().map(|m| (m.id, m.opponent, m.level, m.rule, m.start_half, m.keep_recruited, m.music)).collect::<Vec<_>>(), [(0, 9, 10, 4, 1, Some(true), 33), (1, 8, 10, 4, 2, Some(true), 35)]);
        assert_eq!((d.rules.len(), d.rules[0].id, d.rules[0].objective.as_str()), (1, 4, "Win"));
        assert_eq!(d.music_titles, [(33, "Été".to_string())]);
        assert_eq!(d.team_numbers, [(8, "Red".to_string()), (9, "Sea".to_string())]);

        let sent = Sent { items: Some(d.items.clone()), shops: Some(d.shops.clone()), formations: Some(d.formation_places.clone()), matches: Some(d.matches.clone()), rules: Some(d.rules.clone()) };
        e.take(sent);
        let tables = p.apply(&e, &teams).unwrap();
        assert!(tables.iter().all(|t| t.game == t.now), "sent back as they are, nothing changes");
        assert_eq!((e.keep_changed(&tables), &e), (0, &PlayEdits::default()));

        e.take(Sent {
            items: Some(vec![Item { price: 0x1234, ..d.items[0].clone() }]),
            shops: Some(vec![Shop { items: vec![2], ..d.shops[0].clone() }]),
            matches: Some(vec![Match { opponent: 8, level: 40, start_half: 2, ..d.matches[0].clone() }]),
            rules: Some(vec![Rule { first_half: Some(600), objectives: Some([Objective { kind: 6, count: 2 }; 2]), ..d.rules[0].clone() }]),
            formations: Some(vec![{
                let mut f = d.formation_places[0].clone();
                f.places[0][0] = [100, 200];
                f
            }]),
        });
        let tables = p.apply(&e, &teams).unwrap();
        for t in &tables {
            let at = differ(t.game, &t.now);
            let want: Vec<usize> = match t.file {
                "item.dat" => vec![IE3_ITEM_RECORD + 30, IE3_ITEM_RECORD + 35],
                "shop.dat" => vec![SHOP, SHOP + 2],
                "games.dat" => vec![0, 3, 0x0E],
                "gamerule.dat" => [0, 1, 2, 3, 8, 9].map(|b| 4 * editor::RULE + b).to_vec(),
                _ => (0x48..0x50).collect(),
            };
            assert_eq!(at, want, "{} {}", t.lang, t.file);
        }
        assert_eq!(tables.len(), 8, "two tables for every language, three for each of the two");
        assert_eq!(e.clone().keep_changed(&tables), 5);
        let now = p.data(&e, &teams, Some("en")).unwrap();
        assert_eq!((now.items[0].price, now.game_items[0].price, now.shops[0].items.len(), now.matches[0].level, now.game_matches[0].level), (0x1234, 300, 1, 40, 10));
        // An editor.json comes back the same.
        assert_eq!(serde_json::from_str::<PlayEdits>(&serde_json::to_string(&e).unwrap()).unwrap(), e);
    }

    #[test]
    fn values_the_game_does_not_have_are_refused() {
        let (p, teams) = play();
        let d = p.data(&PlayEdits::default(), &teams, None).unwrap();
        let shop = |items: Vec<u16>| PlayEdits { shops: vec![Shop { id: 1, name: String::new(), items }], ..Default::default() };
        let game = |m: Match| PlayEdits { matches: vec![m], ..Default::default() };
        let item = |id| PlayEdits { items: vec![Item { id, ..d.items[0].clone() }], ..Default::default() };
        for e in [
            shop(vec![]),
            shop(vec![3]),
            shop(vec![0]),
            shop(vec![1; SHOP_ITEMS + 1]),
            item(0),
            item(9),
            game(Match { opponent: 3, ..d.matches[0].clone() }),
            game(Match { music: 99, ..d.matches[0].clone() }),
            game(Match { rule: 8, ..d.matches[0].clone() }),
            game(Match { level: 0, ..d.matches[0].clone() }),
            game(Match { id: 9, ..d.matches[0].clone() }),
            PlayEdits { formations: vec![Formation { id: 2, ..d.formation_places[0].clone() }], ..Default::default() },
        ] {
            assert!(p.apply(&e, &teams).is_err(), "{e:?}");
        }
        assert!(p.apply(&shop(vec![1; SHOP_ITEMS]), &teams).is_ok());
        // Only what the game can list, and what the shop has already.
        let mut p = p;
        p.sorted = vec![("en".into(), vec![0, 0, 1, 0])];
        assert_eq!(p.data(&PlayEdits::default(), &teams, None).unwrap().shop_items, [1]);
        put16(&mut p.shops[0].1, SHOP + 2, 0);
        put16(&mut p.shops[1].1, SHOP + 2, 0);
        assert!(p.apply(&shop(vec![1]), &teams).is_ok() && p.apply(&shop(vec![1, 2]), &teams).is_err());
    }

    #[test]
    fn another_opponent_comes_without_the_scenes_of_the_first() {
        let (mut p, teams) = play();
        // Two friendly matches with the script 7, one of the story with its own.
        let mut third = p.games[..editor::MATCH].to_vec();
        p.games[0x14] = 7;
        p.games[editor::MATCH + 0x14] = 7;
        third[0x14] = 99;
        p.games.extend(third);
        let d = p.data(&PlayEdits::default(), &teams, None).unwrap();
        let after = |m: Match| {
            let e = PlayEdits { matches: vec![m], ..Default::default() };
            p.data(&e, &teams, None).unwrap().matches[2].script
        };
        assert_eq!(after(Match { opponent: 8, ..d.matches[2].clone() }), 7);
        assert_eq!(after(Match { opponent: 8, script: KEEP_SCRIPT, ..d.matches[2].clone() }), 7, "an older editor.json");
        assert_eq!(after(Match { level: 50, ..d.matches[2].clone() }), 99, "the same opponent keeps his scenes");
        assert_eq!(after(Match { script: 7, ..d.matches[2].clone() }), 99, "the first opponent again, his scenes again");
        // Records of a table the cartridge does not give are kept.
        let mut e = PlayEdits { rules: d.rules.clone(), items: d.items.clone(), ..Default::default() };
        p.rules.clear();
        p.items.clear();
        assert_eq!(p.data(&e, &teams, None).unwrap().game_rules, []);
        let tables = p.apply(&e, &teams).unwrap();
        assert_eq!(e.keep_changed(&tables), d.rules.len() + d.items.len());
    }

    /// `IE3_ROM=<dump>`: the lists of a real cartridge; sent back as they are, they change nothing.
    #[test]
    #[ignore]
    fn reads_the_cartridge() {
        let mut romfs = RomFs3ds::open(std::path::Path::new(&std::env::var("IE3_ROM").unwrap())).unwrap();
        let b123 = B123Index::open(&mut romfs).unwrap().unwrap();
        let u = crate::editor_3ds::Units::read(&b123, &mut romfs).unwrap();
        for lang in ["fr", "en", "de"] {
            let d = u.play.data(&PlayEdits::default(), &u.teams, Some(lang)).unwrap();
            assert_eq!(usual_scripts(&d.matches), [Some(0x0206_F390), Some(0x0206_F3F4)]);
            assert!(d.shops.iter().flat_map(|s| &s.items).all(|i| d.shop_items.contains(i)));
            assert!(u.play.items.iter().all(|(_, t)| t.len() / IE3_ITEM_RECORD <= ITEM_COUNT));
            println!("{lang}: {} items, {} shops, {} formations, {} matches, {} rules, {} teams", d.items.len(), d.shops.len(), d.formations.len(), d.matches.len(), d.rules.len(), d.team_numbers.len());
            println!("{:?}\n{:?}", d.formations, d.formation_places.iter().map(|f| f.roles.iter().map(|r| r.to_string()).collect::<String>()).collect::<Vec<_>>());
            println!("{:?}\n{:?}\n{:?}\n{:?}", d.items[0], d.shops[0], d.matches.iter().take(6).collect::<Vec<_>>(), d.rules.iter().map(|r| (r.id, &r.objective)).collect::<Vec<_>>());
            let mut e = PlayEdits::default();
            e.take(Sent { items: Some(d.items), shops: Some(d.shops), formations: Some(d.formation_places), matches: Some(d.matches), rules: Some(d.rules) });
            assert!(u.play.apply(&e, &u.teams).unwrap().iter().all(|t| t.game == t.now));
        }
        // `IE3_DATA_OUT`: the lists as JSON. `IE3_EDITS` (an editor.json) and `IE3_MOD_OUT`: its mod, to try in the game.
        if let Ok(out) = std::env::var("IE3_DATA_OUT") {
            std::fs::write(out, serde_json::to_vec(&u.play.data(&PlayEdits::default(), &u.teams, Some("en")).unwrap()).unwrap()).unwrap();
        }
        if let (Ok(edits), Ok(out)) = (std::env::var("IE3_EDITS"), std::env::var("IE3_MOD_OUT")) {
            let edits = serde_json::from_slice(&std::fs::read(edits).unwrap()).unwrap();
            println!("{} records changed", crate::editor_3ds::write_mod(&u, "AXGP", std::path::Path::new(&out), &edits).unwrap());
        }
    }
}
