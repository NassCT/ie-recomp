//! The wiki's data of Inazuma Eleven 3, from the archive of a European 3DS cartridge
//! (`archive_op.fa`). The game keeps the DS games' formats (`super`), with these differences:
//! - **the maps' packs** (`script/mr`, `script/mrobj`, `map2d/map2d`) number their files by the CRC-32
//!   of their name (`mr02b02.mbld`, `mr02b02obj.dat`, `mr02b02_mn.pac_`), without the `PackNum` header.
//!   Lightning Bolt and Bomb Blast call the first two `mr_sb` and `mrobj_sb`;
//! - **the strings of the scripts** follow the script itself, after a shorter header (`Header::Short`);
//! - **a place's name and scale**: the scripts 3504xxxx of the pack `eve`;
//! - **where a player waits**: the script 33000000 + the player's number;
//! - **shops**: a counter of a map (`COUNTER`) opens the script 350704NN of the shop NN. A merchant without a counter
//!   is a character: his script 36MMMMNN (model, then number) opens the shop (`BUY`), and the script 3502xxxx, of the map
//!   3504xxxx names, places him;
//! - **the characters of the story**: placed by the scripts 3502xxxx and 3504xxxx, as on DS. Those who are not players
//!   have their names in `unitbase_npc.dat`, by the numbers of `unitno_npc.dat`; a passer-by's is empty;
//! - **what a recruit asks for**: the players of the relations map have a line in `JinmyakuData.dat`, level and points,
//!   confirmed against `JinmyakuLV.dat`; those of the transfers a line of `HeadhuntData.dat`, level and points, whose
//!   number, from 1, is in `usearch.dat`;
//! - **items**: every byte of `item.dat` is hidden the way the names are (`ie3_item_name`).

use super::*;
use crate::cartridge_3ds::{B123Index, RomFs3ds};
use crate::editor_3ds::{self, table_path, Edits};
use crate::editor_3ds_tables::{items_of, shops_of};
use crate::save_edit::{ie3_lang_order, ie3_tree_order, read_b123_table};
use crate::saves::from_eu_text;

/// The scripts of the pack `eve`.
const LABELS: u32 = 3504;
const PLAYERS: u32 = 33_000_000;
const PLACED: u32 = 3502;
const TALKS: u32 = 36_000_000;
/// Opens the list of a shop, with `BUY` first, then the shop.
const SHOP_LIST: u16 = 0x307E;
const BUY: i32 = 10;
/// The second argument of a counter that opens the shop 0.
const SHOPS: i32 = 400;

const SEARCH_LINE: usize = 44; // usearch.dat: … player (0x24), price line (0x26), way to recruit (0x2B)
/// The way to recruit of the players who wait somewhere.
const WAITS: u8 = 0x12;
/// The price lines from this one on are all the same (level 5, 10 points): filler.
const NO_PRICE: u8 = 215;
const NPC_LINE: usize = 80; // unitbase_npc.dat: a Japanese name (16 bytes), the name shown (16)…
const AREA_LINE: usize = 44; // BinderData_AREA.dat: group, number, name (32 bytes)…

// What a damaged cartridge can make the reading take, far above what the game has.
const LARGEST_FILE: usize = 1 << 20;

/// An opened cartridge.
struct Cartridge<'a, R> {
    romfs: &'a mut RomFs3ds<R>,
    archive: B123Index,
}

/// `<name>.pkh` (the entries: number, start, size) and where `<name>.pkb` is: its files are read one at
/// a time, the scripts being larger than what is worth keeping.
struct Pack3ds {
    index: Entries,
    body: (u64, u32),
}

impl<R: Read + Seek> Cartridge<'_, R> {
    fn file(&mut self, path: &str) -> Option<Vec<u8>> {
        read_b123_table(&self.archive, self.romfs, path)
    }

    fn pack(&mut self, path: &str) -> Option<Pack3ds> {
        let index = entries(&self.file(&format!("{path}.pkh"))?);
        Some(Pack3ds { index, body: self.archive.locate(&format!("{path}.pkb"))? })
    }

    fn numbered(&mut self, pack: &Pack3ds, number: u32) -> Option<Vec<u8>> {
        let &(start, size) = pack.index.get(&number)?;
        if size > LARGEST_FILE || start.checked_add(size)? > pack.body.1 as usize {
            return None;
        }
        self.romfs.read_range(pack.body.0 + start as u64, size).ok().map(unpacked)
    }

    fn named(&mut self, pack: &Pack3ds, name: &str) -> Option<Vec<u8>> {
        self.numbered(pack, crc32fast::hash(name.as_bytes()))
    }

    /// The maps' pictures.
    fn pictures(&mut self) -> Option<Pack3ds> {
        ie3_tree_order(self.romfs.product_code()).into_iter().find_map(|tree| self.pack(&format!("{tree}/data_iz/map2d/map2d")))
    }
}

fn picture_name(map: &str) -> String {
    format!("{map}_mn.pac_")
}

/// Every name a map can have.
fn map_names() -> impl Iterator<Item = String> {
    (0..100).flat_map(|region| ['b', 'd', 'i'].into_iter().flat_map(move |kind| (0..100).map(move |n| format!("mr{region:02}{kind}{n:02}"))))
}

/// The number, in `BinderData_AREA.dat`, of the part of the world a map is in: the players who can be
/// scouted have both. 0: not known, or a place of its own (the caravan, the future, the academies).
fn area_of(map: &str) -> u16 {
    match map.get(2..4).and_then(|n| n.parse::<u16>().ok()) {
        Some(1 | 2 | 7 | 19) => 1,
        Some(20) => 2,
        Some(n @ 9..=15) => n - 6,
        Some(16) => 27,
        Some(n @ 21..=23) => n - 10,
        Some(24) => 16,
        Some(n @ 25..=26) => n - 11,
        Some(n @ 27..=28) => n - 10,
        Some(n @ 29..=33) => n - 8,
        Some(34) => 28,
        _ => 0,
    }
}

/// A count followed by two little-endian numbers in each row.
fn pairs(d: &[u8]) -> Vec<[u16; 2]> {
    let count = u16_at(d, 0).unwrap_or(0) as usize;
    d.get(2..).unwrap_or_default().chunks_exact(4).take(count.min(MOST_LINES))
        .map(|l| [u16::from_le_bytes([l[0], l[1]]), u16::from_le_bytes([l[2], l[3]])]).collect()
}

struct RelationNode<'a> {
    uid: u16,
    level: u16,
    cost: u16,
    condition: Option<&'a [u8]>,
}

/// The relations map has the same number and order of entries as JinmyakuLV.dat, including
/// non-player nodes. Each has an 18-byte prefix: level, friendship points, coordinates and
/// player UID. Two kinds have extra data (type 2: four bytes; type 3: a six-byte header and
/// a length-delimited condition text). Return the validated nodes and the start of the edges.
fn relation_nodes<'a>(levels: &[u8], data: &'a [u8]) -> Option<(Vec<RelationNode<'a>>, usize)> {
    let count = u16_at(levels, 0)? as usize;
    if count > MOST_LINES || levels.len() != 2 + count * 4 || u16_at(data, 0)? as usize != count { return None; }
    let mut at = 2usize;
    let mut nodes = Vec::with_capacity(count);
    for [uid, level] in pairs(levels) {
        let prefix = data.get(at..at.checked_add(18)?)?;
        if u16_at(prefix, 2)? != level || u16_at(prefix, 10)? != uid { return None; }
        let cost = u16_at(prefix, 4)?;
        at += 18;
        let mut condition = None;
        let extra = match u16_at(prefix, 12)? {
            0 | 1 | 5 => 0,
            2 => 4,
            3 => {
                let size = u16_at(data, at.checked_add(4)?)? as usize;
                let start = at.checked_add(6)?;
                condition = Some(data.get(start..start.checked_add(size)?)?);
                6 + size
            }
            _ => return None,
        };
        at = at.checked_add(extra)?;
        if at > data.len() { return None; }
        nodes.push(RelationNode { uid, level, cost, condition });
    }
    Some((nodes, at))
}

/// Discard all prices on a mismatch rather than associating a price with the wrong player.
fn relation_prices(levels: &[u8], data: &[u8]) -> Option<HashMap<u16, [u16; 2]>> {
    let (nodes, _) = relation_nodes(levels, data)?;
    let mut prices = HashMap::new();
    for RelationNode { uid, level, cost, .. } in nodes {
        if uid != 0 && (1..=99).contains(&level) {
            if prices.insert(uid, [level, cost]).is_some_and(|old| old != [level, cost]) { return None; }
        }
    }
    Some(prices)
}

/// Adjacent nodes of a player in the cartridge's undirected connection graph, not an
/// inferred order of recruitment. Treasure or other anonymous nodes do not name a player.
#[derive(Default, Debug, PartialEq)]
struct RelationNeighbours {
    players: Vec<u16>,
    conditions: Vec<String>,
}

fn relation_neighbours(levels: &[u8], data: &[u8]) -> Option<HashMap<u16, RelationNeighbours>> {
    let (nodes, at) = relation_nodes(levels, data)?;
    let count = u16_at(data, at)? as usize;
    if count > MOST_LINES { return None; }
    let start = at.checked_add(2)?;
    let edges = data.get(start..start.checked_add(count.checked_mul(2)?)?)?;
    let mut seen = HashSet::new();
    let mut result: HashMap<u16, RelationNeighbours> = HashMap::new();
    for edge in edges.chunks_exact(2) {
        let (a, b) = (edge[0], edge[1]);
        if a == b || !seen.insert((a.min(b), a.max(b))) { return None; }
        let (first, second) = (nodes.get(a as usize)?, nodes.get(b as usize)?);
        for (one, other) in [(first, second), (second, first)] {
            if one.uid == 0 { continue; }
            let neighbours = result.entry(one.uid).or_default();
            if other.uid != 0 && other.uid != one.uid && !neighbours.players.contains(&other.uid) {
                neighbours.players.push(other.uid);
            }
            if let Some(raw) = other.condition {
                let text = from_eu_text(raw).trim().to_string();
                if !text.is_empty() && !neighbours.conditions.contains(&text) {
                    neighbours.conditions.push(text);
                }
            }
        }
    }
    Some(result)
}

/// The level of each recruit, and the points when they are known (0: not known).
fn asked(relations: &[u8], relation_data: &[u8], transfers: &[u8], search: &[u8]) -> HashMap<u16, [u16; 2]> {
    let prices = pairs(transfers);
    let transfer = |l: &[u8]| {
        let line = Some(l[0x26]).filter(|&n| l[0x2B] == WAITS && n < NO_PRICE)?;
        Some((u16_at(l, 0x24)?, *prices.get(usize::from(line).checked_sub(1)?)?))
    };
    let mut asked: HashMap<u16, [u16; 2]> = search.chunks_exact(SEARCH_LINE).take(MOST_LINES).filter_map(transfer).collect();
    let relation_costs = relation_prices(relations, relation_data).unwrap_or_default();
    asked.extend(pairs(relations).into_iter().map(|[player, level]| (player, relation_costs.get(&player).copied().unwrap_or([level, 0]))));
    asked.retain(|&player, a| player != 0 && (1..=99).contains(&a[0]));
    asked
}

/// The scripts of the characters a script places.
fn talks(script: &[u8]) -> Vec<u32> {
    let one = |r: &Record| match r.args[..] {
        [(NUMBER, model @ 0..=9_999), (NUMBER, number @ 0..=99), ..] => Some(TALKS + model as u32 * 100 + number as u32),
        _ => None,
    };
    records(script).0.iter().filter(|r| r.op == CHARACTER).take(MOST_SPOTS).filter_map(one).collect()
}

/// The shop a character opens.
fn sold_by(script: &[u8]) -> Option<u16> {
    records(script).0.iter().filter(|r| r.op == SHOP_LIST).find_map(|r| match r.args[..] {
        [(NUMBER, BUY), (NUMBER, shop), ..] => u16::try_from(shop).ok(),
        _ => None,
    })
}

/// The names of the characters who are not players, by number.
fn npc_names(lines: &[u8], numbers: &[u8]) -> HashMap<u16, String> {
    let named = lines.chunks_exact(NPC_LINE).zip(numbers.chunks_exact(2)).map(|(l, n)| (u16::from_le_bytes([n[0], n[1]]), from_eu_text(&l[16..32]).trim().to_string()));
    let mut out = HashMap::new();
    for (number, name) in named.filter(|(number, name)| *number != 0 && !unnamed(name)) {
        out.entry(number).or_insert(name);
    }
    out
}

/// The players each script of a match (`script/mch`, numbered by the matches of `games.dat`) names: a team without
/// one of them stops the game when the scene comes. Any number of a record that could be a player's is taken.
pub(crate) fn scene_players<R: Read + Seek>(archive: &B123Index, romfs: &mut RomFs3ds<R>, tree: &str) -> HashMap<u32, HashSet<u16>> {
    // The first argument of these two is a line of the script, not a player.
    const JUMPS: [u16; 2] = [0x6001, 0x6002];
    let mut out = HashMap::new();
    for lang in ie3_lang_order(None) {
        let path = format!("{lang}/{tree}/data_iz/script/mch");
        let Some(index) = read_b123_table(archive, romfs, &format!("{path}.pkh")).map(|d| entries(&d)) else { continue };
        let Some((at, length)) = archive.locate(&format!("{path}.pkb")) else { continue };
        for (number, (start, size)) in index {
            if size > LARGEST_FILE || start.checked_add(size).is_none_or(|end| end > length as usize) {
                continue;
            }
            let Ok(script) = romfs.read_range(at + start as u64, size).map(unpacked) else { continue };
            // A script that is not read whole is not known: its team is then left alone.
            if !read_whole(&script) {
                continue;
            }
            let args = records(&script).0.into_iter().filter(|r| !JUMPS.contains(&r.op)).flat_map(|r| r.args);
            out.insert(number, args.filter(|&(kind, _)| kind == NUMBER).filter_map(|(_, v)| u16::try_from(v).ok()).collect());
        }
        break;
    }
    out
}

/// A name the game keeps for a record without one.
fn unnamed(name: &str) -> bool {
    name.chars().all(|c| c == '?')
}

/// The three playable forms of the same story identity use distinct UIDs and stats.
/// Do not collapse them: searching either identity should find all the relevant forms.
/// The aliases themselves are read from the cartridge's selected language.
fn story_aliases(players: &mut [Scouted]) {
    const FORMS: [u16; 3] = [2151, 3004, 3937];
    let names: Vec<_> = players.iter().filter(|p| FORMS.contains(&p.uid))
        .map(|p| (p.name.clone(), p.nickname.clone())).collect();
    for player in players.iter_mut().filter(|p| FORMS.contains(&p.uid)) {
        super::extend_aliases(false, &player.name, &player.nickname, &mut player.aliases,
            names.iter().flat_map(|(name, short)| [name.as_str(), short.as_str()]));
    }
}

/// The world of an IE3 cartridge, in the language `lang` when it has it.
pub fn read<R: Read + Seek>(romfs: &mut RomFs3ds<R>, lang: Option<&str>) -> Result<World, String> {
    let unreadable = || String::from(fail("world.unreadable"));
    let tables = editor_3ds::read(romfs, lang, &Edits::default())?.ok_or_else(unreadable)?;
    let archive = B123Index::open(romfs).ok().flatten().ok_or_else(unreadable)?;
    let trees = ie3_tree_order(romfs.product_code());
    let mut files = Cartridge { romfs, archive };
    let places = trees.into_iter().flat_map(|tree| ie3_lang_order(Some(&tables.lang)).into_iter().map(move |lang| (tree, lang)));
    let (tree, lang, scripts) = places.into_iter().find_map(|(tree, lang)| Some((tree, lang, files.pack(&format!("{lang}/{tree}/data_iz/script/eve"))?))).ok_or_else(unreadable)?;
    let folder = format!("{tree}/data_iz/script");

    let mut labels = Labels::new();
    let mut numbers: Vec<u32> = scripts.index.keys().copied().filter(|k| k / 10_000 == LABELS).collect();
    numbers.sort_unstable();
    let mut placed: Vec<(u32, String)> = Vec::new(); // the map each script 3502xxxx is of
    for number in numbers {
        let Some(script) = files.numbered(&scripts, number) else { continue };
        let words = strings(&script[records(&script).1..], Header::Short);
        label(&mut labels, &script, &words, from_eu_text);
        let map = words.iter().map(|w| w.2).filter(|s| s.ends_with(b"_mn")).find_map(map_id);
        placed.extend(map.map(|map| (PLACED * 10_000 + number % 10_000, map.to_string())));
    }

    let (mut maps, mut chests_of, mut shop_maps) = (BTreeMap::new(), HashMap::new(), HashMap::new());
    let of_maps = files.pack(&format!("{folder}/mr")).or_else(|| files.pack(&format!("{folder}/mr_sb"))).ok_or_else(unreadable)?;
    let things = files.pack(&format!("{folder}/mrobj")).or_else(|| files.pack(&format!("{folder}/mrobj_sb")));
    let table = files.file(&format!("{folder}/treasurebox.dat")).unwrap_or_default();
    let known = map_names().map(|name| (crc32fast::hash(format!("{name}.mbld").as_bytes()), name)).filter(|(number, _)| of_maps.index.contains_key(number));
    for (number, name) in known.take(MOST_MAPS) {
        let Some((id, map)) = files.numbered(&of_maps, number).and_then(|d| raw_map(&d, Header::Short)) else { continue };
        if let Some(d) = things.as_ref().and_then(|p| files.named(p, &format!("{name}obj.dat"))) {
            chests_of.insert(id.clone(), chests(&d, &table));
        }
        // A map without a name may be left out of the wiki: the shop is in the one that has one.
        for shop in map.counters.iter().filter(|_| labels.contains_key(&id)).filter_map(|n| u16::try_from(n.checked_sub(SHOPS)?).ok()) {
            shop_maps.entry(shop).or_insert_with(|| id.clone());
        }
        maps.insert(id, map);
    }
    if maps.is_empty() || labels.is_empty() {
        return Err(unreadable());
    }
    let mut sellers: HashMap<u32, Option<u16>> = HashMap::new(); // a character can be in several maps
    for (number, map) in placed.iter().filter(|(_, map)| maps.contains_key(map) && labels.contains_key(map)).take(MOST_MAPS) {
        for talk in files.numbered(&scripts, *number).map(|d| talks(&d)).unwrap_or_default() {
            let shop = *sellers.entry(talk).or_insert_with(|| files.numbered(&scripts, talk).and_then(|d| sold_by(&d)));
            if let Some(shop) = shop {
                shop_maps.entry(shop).or_insert_with(|| map.clone());
            }
        }
    }
    let mut text = |name: &str| files.file(&table_path(lang, tree, name)).unwrap_or_default();
    let mut who = npc_names(&text("unitbase_npc.dat"), &text("unitno_npc.dat"));
    for p in tables.players.iter().filter(|p| !unnamed(&p.name)) {
        who.entry(p.uid).or_insert_with(|| p.name.clone());
    }
    let mut standing: Vec<(u16, String, RawSpot)> = Vec::new();
    for (number, map) in placed.iter().take(MOST_MAPS) {
        for script in [*number, *number + (LABELS - PLACED) * 10_000] {
            let found = files.numbered(&scripts, script).map(|d| people(&d)).unwrap_or_default();
            standing.extend(found.into_iter().filter_map(|(uid, at)| Some((uid, who.get(&uid)?.clone(), (map.clone(), at)))));
        }
    }
    let pictures = files.pictures().map(|p| maps.keys().filter(|m| p.index.contains_key(&crc32fast::hash(picture_name(m).as_bytes()))).cloned().collect()).unwrap_or_default();

    let prices = files.file(&format!("{tree}/data_iz/logic/HeadhuntData.dat")).unwrap_or_default();
    let mut text = |name: &str| files.file(&table_path(lang, tree, name)).unwrap_or_default();
    let profile_units = text("unitbase.dat");
    let profile_uids = text("unitno.dat");
    let profile_words = text("unitbase.STR");
    let relation_levels = text("JinmyakuLV.dat");
    let relation_data = text("JinmyakuData.dat");
    let relations: HashSet<u16> = pairs(&relation_levels).into_iter().filter(|[uid, level]| *uid != 0 && (1..=99).contains(level)).map(|[uid, _]| uid).collect();
    let asked = asked(&relation_levels, &relation_data, &prices, &text("usearch.dat"));
    let mut relation_neighbours = relation_neighbours(&relation_levels, &relation_data).unwrap_or_default();
    let fmt = files.file(&format!("{tree}/data_iz/logic/fmt.pkb")).unwrap_or_default();
    let by_uid: HashMap<u16, &editor_3ds::Player> = tables.players.iter().rev().filter(|p| !unnamed(&p.name)).map(|p| (p.uid, p)).collect();
    let member = |uid: u16| by_uid.get(&uid).map(|p| Member { uid, name: if p.short.is_empty() { p.name.clone() } else { p.short.clone() }, position: p.position.clone(), element: p.element.clone(), shirt: 0, at: None });
    let teams = sides(tables.teams.iter().map(|t| (t.id, t.name.clone(), t.captain, t.formation, t.places.as_slice())), &fmt, member, |_| Vec::new());
    let mut players = Vec::new();
    for p in tables.players {
        let script = files.numbered(&scripts, PLAYERS + p.uid as u32);
        let raw = script.map(|d| spots(&d, &strings(&d[records(&d).1..], Header::Short))).unwrap_or_default();
        // The records kept for later are named "???".
        if raw.is_empty() && unnamed(&p.name) {
            continue;
        }
        let stats = p.stats.as_ref().map(|s| s.values.iter().map(|v| v.map(u16::from)).collect()).unwrap_or_default();
        let growth = p.stats.as_ref().and_then(|s| s.growth).map(|g| g.to_vec()).unwrap_or_default();
        let learnt = p.stats.map(|s| s.techniques).unwrap_or_default();
        let neighbours = relation_neighbours.remove(&p.uid).unwrap_or_default();
        let player = Scouted {
            uid: p.uid,
            name: p.name,
            nickname: p.short,
            profile: super::profiles::profile(p.id, p.uid, &profile_units, &profile_uids, &profile_words, true),
            aliases: Vec::new(),
            edition: None,
            position: p.position,
            element: p.element,
            female: p.female,
            search: asked.get(&p.uid).copied(),
            recruitment: relations.contains(&p.uid).then_some("relations"),
            relation_links: neighbours.players,
            relation_conditions: neighbours.conditions,
            techniques: learnt.iter().filter(|t| t.id != 0).map(|t| [t.id, t.level as u16]).collect(),
            stats,
            growth,
            spots: Vec::new(),
        };
        players.push((player, raw));
    }

    let mut text = |name: &str| files.file(&table_path(lang, tree, name)).unwrap_or_default();
    let (item_table, goods, names, areas) = (text("item.dat"), text("shop.dat"), text("ShopName.dat"), text("BinderData_AREA.dat"));
    let items = items_of(&item_table);
    let area_names: HashMap<u16, String> = areas.chunks_exact(AREA_LINE).filter_map(|l| Some((u16_at(l, 2)?, from_eu_text(&l[4..36])))).collect();
    let source = Source {
        game: "ie3",
        japanese: false,
        maps,
        labels,
        chests: chests_of,
        pictures,
        players,
        people: standing,
        shops: shops_of(&goods, &names).into_iter().map(|s| (s.clone(), shop_maps.get(&s.id).cloned())).collect(),
        items,
        techniques: tables.techniques.into_iter().map(|t| Move { id: t.id, name: t.name, kind: t.kind, element: t.element, tp: t.tp, power: t.power, players: 1 + t.partners.min(2), description: String::new(), capability: None, evolution: Vec::new() }).collect(),
        teams,
    };
    let mut world = build(source, |map| match area_of(map) {
        0 => String::new(),
        n => area_names.get(&n).cloned().unwrap_or_default(),
    });
    story_aliases(&mut world.players);
    let commands = files.file(&table_path(lang, tree, "command.dat")).unwrap_or_default();
    let command_words = files.file(&table_path(lang, tree, "command.STR")).unwrap_or_default();
    let evolution = files.file(&format!("{tree}/data_iz/logic/lvup_command.dat")).unwrap_or_default();
    super::move_details::fill(&mut world.techniques, &commands, &command_words, &evolution, true);
    world.stat_curves = super::stat_curves::read(&files.file(&format!("{tree}/data_iz/logic/status_up.dat")).unwrap_or_default());
    let words = files.file(&table_path(lang, tree, "item.STR")).unwrap_or_default();
    let effects = files.file(&table_path(lang, tree, "i_detail.dat")).unwrap_or_default();
    world.item_details = super::item_details::details(&world.items, &item_table, &words, &effects, true);
    world.item_art = std::iter::once(tree).chain(trees).flat_map(|tree| {
        ie3_lang_order(Some(lang)).into_iter().map(move |lang| (tree, lang))
    }).find_map(|(tree, lang)| {
        let folder = format!("{lang}/{tree}/data_iz/pic3d");
        let (header, body) = (files.file(&format!("{folder}/io.pkh"))?, files.file(&format!("{folder}/io.pkb"))?);
        super::item_art::artwork(&item_table, &header, &body, true)
    });
    Ok(world)
}

/// The picture of a place's map, as a PNG.
pub fn picture<R: Read + Seek>(romfs: &mut RomFs3ds<R>, map: &str) -> Option<Vec<u8>> {
    let map = map_id(map.as_bytes()).filter(|id| id.len() == map.len())?;
    let archive = B123Index::open(romfs).ok()??;
    let mut files = Cartridge { romfs, archive };
    let pack = files.pictures()?;
    png(&files.named(&pack, &picture_name(map))?)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{fixed, record, script, u16s, u32s};
    use super::*;
    use crate::cartridge_3ds::tests::{synthetic_3ds_with_romfs, synthetic_b123};
    use crate::save_edit::tests::hide_ie3_item_name;

    fn string(index: u16, arg: u8, text: &[u8]) -> Vec<u8> {
        let mut d = index.to_le_bytes().to_vec();
        d.extend([arg, (4 + text.len() + 1) as u8]);
        d.extend(text);
        d.push(0);
        d
    }

    /// (`.pkh`, `.pkb`), numbered after a header or by names.
    fn pack(header: bool, files: &[(u32, Vec<u8>)]) -> [Vec<u8>; 2] {
        let (mut pkh, mut pkb) = (if header { b"PackNum 20080626".to_vec() } else { Vec::new() }, Vec::new());
        pkh.resize(if header { 0x30 } else { 0 }, 0);
        for (k, d) in files {
            pkh.extend(u32s(&[*k, pkb.len() as u32, d.len() as u32]));
            pkh.extend(if header { vec![] } else { vec![0; 4] });
            pkb.extend(d);
        }
        [pkh, pkb]
    }

    fn crc(name: &str) -> u32 {
        crc32fast::hash(name.as_bytes())
    }

    fn item(name: &[u8], bytes: &[(usize, u8)]) -> Vec<u8> {
        let mut r = hide_ie3_item_name(name);
        for &(at, v) in bytes {
            r[at] = v.rotate_right(6) ^ 0xAD;
        }
        r
    }

    fn search_line(player: u16, price: u8, way: u8) -> Vec<u8> {
        let mut l = vec![0; SEARCH_LINE];
        l[0x24..0x26].copy_from_slice(&player.to_le_bytes());
        (l[0x26], l[0x2B]) = (price, way);
        l
    }

    /// The smallest picture: 16 colours, a line of 32 cells, a tile.
    fn pac() -> Vec<u8> {
        [u32s(&[3, 28, 32, 60, 64, 124, 32]), vec![0; 32 + 64 + 32]].concat()
    }

    /// A cartridge of two places (no game data): a street with a chest, a door and a player, a shop.
    fn cartridge(maps: &str, things: &str) -> Vec<u8> {
        let area = |i, x| record(i, AREA, &[(1, 0), fixed(x), fixed(0.0), fixed(4.0)]);
        let door = [area(4, 7.0), record(5, AREA_USE, &[(1, DOOR), (1, 1)])].concat();
        let street = script(&[record(1, MAP_NAME, &[(3, 0)]), area(2, 9.0), record(3, AREA_USE, &[(1, CHEST), (1, 1)]), door], &[string(1, 5, b"mr09b01"), string(5, 7, b"mr09i01")]);
        let shop = script(&[record(1, MAP_NAME, &[(3, 0)]), area(2, 1.0), record(3, AREA_USE, &[(1, COUNTER), (1, SHOPS + 1)])], &[string(1, 5, b"mr09i01")]);
        let label = |map: &[u8], name: &[u8]| script(&[record(9, LABEL, &[(1, 1), (3, 0), (3, 0), fixed(100.0), fixed(50.0), fixed(2.0), fixed(2.0)])], &[string(9, 2, map), string(9, 3, name)]);
        let waits = script(&[record(5, CHARACTER, &[(VARIABLE, 7), (1, 0), fixed(3.0), fixed(0.0), fixed(-5.0)])], &[string(2, 0, b"mr09b01")]);
        // Two characters of the street: a merchant (the shop 2) and one who sells what the shop 1 does, whose counter counts.
        let merchants = [26, 27].map(|n| record(n as u16, CHARACTER, &[(1, 1732), (1, n), fixed(1.0), fixed(0.0), fixed(1.0)]));
        let places = script(&merchants, &[]);
        // On the street too: a passer-by, a player, then somebody without a name.
        let crowd = [1733, 9, 8].map(|n| record(1, CHARACTER, &[(1, n), (1, 0), fixed(2.0), fixed(0.0), fixed(2.0)]));
        let crowd = script(&[merchants.concat(), crowd.concat()], &[]);
        // The merchant is also in a map the cartridge does not have, before, and in the shop, after.
        let sells = script(&[record(1, SHOP_LIST, &[(1, 1)]), record(2, SHOP_LIST, &[(VARIABLE, BUY), (1, 1)]), record(3, SHOP_LIST, &[(1, BUY), (VARIABLE, 1)]), record(4, SHOP_LIST, &[(1, BUY), (1, 2)])], &[]);
        let other = script(&[record(1, SHOP_LIST, &[(1, 7), (1, BUY)]), record(2, SHOP_LIST, &[(1, BUY), (1, 1)])], &[]);
        let eve = pack(true, &[(35_040_001, label(b"mr09b01_mn", b"Street")), (35_040_002, label(b"mr09i01_mn", b"Shop")), (33_000_007, waits), (35_040_000, label(b"mr09b03_mn", b"Gone")), (35_020_000, places.clone()), (35_020_001, crowd), (35_020_002, places), (36_173_226, sells), (36_173_227, other)]);
        let mr = pack(false, &[(crc("mr09b01.mbld"), street), (crc("mr09i01.mbld"), shop)]);
        let mut chest = vec![0u8; OBJECT];
        (chest[0], chest[1], chest[40]) = (1, 3, 1);
        let objects = pack(false, &[(crc("mr09b01obj.dat"), [u32s(&[1, 0, 0, 0]), chest].concat())]);
        let pictures = pack(false, &[(crc("mr09b01_mn.pac_"), pac()), (crc("mr09b02_mn.pac_"), vec![1; 8])]);
        let mut unitbase = vec![0u8; 4 * 104];
        for (n, name) in [(1, &b"Ann"[..]), (2, b"???"), (3, b"Bob")] {
            unitbase[n * 104..n * 104 + name.len()].copy_from_slice(name);
        }
        let mut npc = vec![0u8; 3 * NPC_LINE];
        npc[NPC_LINE + 16..NPC_LINE + 22].copy_from_slice(b"Pedlar");
        npc[2 * NPC_LINE + 16] = b' ';
        let mut commands = vec![0; 2 * crate::save_edit::IE3_COMMAND_RECORD];
        let command = &mut commands[crate::save_edit::IE3_COMMAND_RECORD..];
        command[0] = 7; // a special shot
        command[4] = 12;
        command[6] = 60;
        command[crate::save_edit::IE3_COMMAND_NAME_IDX_OFFSET] = 1;
        let mut command_names = vec![0; 2 * crate::save_edit::IE3_COMMAND_STR_RECORD];
        command_names[crate::save_edit::IE3_COMMAND_STR_RECORD..][..9].copy_from_slice(b"Test shot");
        let items = [item(b"", &[]), item(b"Juice", &[(32, 1), (35, 45)]), item(b"Shot", &[(32, 15), (31, 72), (34, 1), (35, 64), (30, 6)]), item(b"Plan", &[(32, 18)])].concat();
        // 70 bytes a shop, as in the game: the first shop with something to sell is at 70, not at 64.
        let mut shops = vec![0u8; 4 * 70];
        shops[70..74].copy_from_slice(&u16s(&[1, 2]));
        shops[138..142].copy_from_slice(&u16s(&[3, 1])); // the 35th item of the shop 1, then the first of the shop 2
        shops[210..212].copy_from_slice(&u16s(&[2])); // a line without a shop
        let mut areas = u16s(&[1, 3]);
        areas.extend(b"Nara");
        areas.resize(AREA_LINE, 0);
        let (tree, text) = ("inazuma3/data_iz", "fr/inazuma3/data_iz");
        let files: Vec<(String, Vec<u8>)> = [(format!("{text}/script/eve"), eve), (format!("{tree}/script/{maps}"), mr), (format!("{tree}/script/{things}"), objects), (format!("{tree}/map2d/map2d"), pictures)]
            .into_iter()
            .flat_map(|(path, [pkh, pkb])| [(format!("{path}.pkh"), pkh), (format!("{path}.pkb"), pkb)])
            .chain([
                (format!("{tree}/script/treasurebox.dat"), [vec![0; 16], u16s(&[2, 3]), vec![0; 12]].concat()),
                (format!("{text}/logic/unitbase.dat"), unitbase),
                (format!("{text}/logic/unitno.dat"), u16s(&[0, 7, 8, 9])),
                ("en/inazuma3_ogre/data_iz/logic/command.dat".to_string(), commands),
                ("en/inazuma3_ogre/data_iz/logic/command.STR".to_string(), command_names),
                (format!("{text}/logic/unitbase_npc.dat"), npc),
                (format!("{text}/logic/unitno_npc.dat"), u16s(&[0, 1732, 1733])),
                (format!("{text}/logic/item.dat"), items),
                (format!("{text}/logic/shop.dat"), shops),
                (format!("{text}/logic/ShopName.dat"), b"-\r\nCorner shop\r\nPedlar\r\n0\r\n".to_vec()),
                (format!("{text}/logic/BinderData_AREA.dat"), areas),
                (format!("{text}/logic/usearch.dat"), [search_line(7, 2, WAITS), search_line(9, 2, WAITS)].concat()),
                (format!("{text}/logic/JinmyakuLV.dat"), u16s(&[1, if maps == "mr" { 9 } else { 7 }, 12])),
                (format!("{tree}/logic/HeadhuntData.dat"), u16s(&[2, 5, 50, 5, 60])),
            ])
            .collect();
        let files: Vec<(&str, &[u8])> = files.iter().map(|(p, d)| (p.as_str(), d.as_slice())).collect();
        synthetic_3ds_with_romfs(0x0004_0000_000F_7F00, "CTR-P-AXSP", &[("archive_op.fa", &synthetic_b123(&files))])
    }

    #[test]
    fn a_whole_cartridge() {
        // Team Ogre Attacks!'s packs of maps, then those of the two other versions.
        for (maps, things) in [("mr", "mrobj"), ("mr_sb", "mrobj_sb")] {
            let rom = cartridge(maps, things);
            let mut romfs = RomFs3ds::from_bytes(&rom).unwrap();
            let w = read(&mut romfs, Some("de")).unwrap();
            let street = Place {
                id: "mr09b01".into(),
                name: "Street".into(),
                region: "Nara".into(),
                map: true,
                exits: vec![Exit { to: "mr09i01".into(), at: Some([114.0, 58.0]) }],
                chests: vec![Chest { number: 1, item: 2, count: 3, at: Some([118.0, 58.0]) }],
            };
            let shop = Place { id: "mr09i01".into(), name: "Shop".into(), region: "Nara".into(), ..Place::default() };
            assert_eq!(w.places, [street, shop], "the shop has no picture");
            assert_eq!(w.players.iter().map(|p| (p.uid, p.name.as_str(), p.spots.clone())).collect::<Vec<_>>(), [(7, "Ann", vec![Spot { place: "mr09b01".into(), at: Some([106.0, 40.0]) }]), (9, "Bob", vec![])]);
            assert_eq!(w.players.iter().map(|p| p.search).collect::<Vec<_>>(), [Some(if maps == "mr" { [5, 60] } else { [12, 0] }), None], "a transfer, then a player of the relations map; Bob waits nowhere");
            assert_eq!(w.techniques.iter().map(|m| (m.id, m.name.as_str(), m.kind.as_str(), m.tp, m.power)).collect::<Vec<_>>(), [(1, "Test shot", "shoot", 12, 60)], "techniques are available in the wiki");
            assert_eq!(w.items.iter().map(|i| (i.id, i.name.as_str(), i.kind.as_str(), i.value, i.price)).collect::<Vec<_>>(), [(1, "Juice", "drink", 0, 45), (2, "Shot", "manual", 328, 1600), (3, "Plan", "tactic", 0, 0)]);
            assert_eq!(w.shops, [Counter { shop: Shop { id: 1, name: "Corner shop".into(), items: vec![1, 2, 3] }, place: Some("mr09i01".into()), edition: None, after: None }, Counter { shop: Shop { id: 2, name: "Pedlar".into(), items: vec![1] }, place: Some("mr09b01".into()), edition: None, after: None }]);
            let at = |place: &str, at| Spot { place: place.into(), at };
            assert_eq!(w.people, [Person { uid: 9, name: "Bob".into(), spots: vec![at("mr09b01", Some([104.0, 54.0]))] }, Person { uid: 1732, name: "Pedlar".into(), spots: vec![at("mr09b01", Some([102.0, 52.0])), at("mr09i01", None)] }]);
            assert!(picture(&mut romfs, "mr09b01").unwrap().starts_with(b"\x89PNG"));
            assert_eq!(picture(&mut romfs, "mr09b02"), None, "not a picture");
            assert_eq!(picture(&mut romfs, "../mr09b01"), None);
        }
    }

    #[test]
    fn parts_of_the_world() {
        assert_eq!(["mr02b01", "mr09b01", "mr16b01", "mr21b01", "mr24b01", "mr25b01", "mr26b01", "mr28b01", "mr33b01", "mr88b01"].map(area_of), [1, 3, 27, 11, 16, 14, 15, 18, 25, 0]);
    }

    #[test]
    fn relation_costs_follow_the_level_table_and_skip_condition_data() {
        // Four artificial nodes: two recruits, a condition and a treasure. The
        // condition's text mentions no actual cartridge data.
        let levels = u16s(&[4, 7, 8, 0, 8, 0, 8, 9, 16]);
        let node = |uid, level, cost, kind| u16s(&[0x0800, level, cost, 10, 20, uid, kind, 0, 1]);
        let mut data = u16s(&[4]);
        data.extend(node(7, 8, 65, 1));
        data.extend(node(0, 8, 65, 3));
        data.extend(u16s(&[2, 1, 5])); data.extend(b"hello");
        data.extend(node(0, 8, 65, 2)); data.extend(u16s(&[0, 1]));
        data.extend(node(9, 16, 150, 5));
        data.extend(u16s(&[3]));
        data.extend([0, 1, 0, 3, 1, 2]); // undirected edges by node index
        assert_eq!(relation_prices(&levels, &data).unwrap(), HashMap::from([(7, [8, 65]), (9, [16, 150])]));
        assert_eq!(asked(&levels, &data, &[], &[]), HashMap::from([(7, [8, 65]), (9, [16, 150])]));
        assert_eq!(relation_neighbours(&levels, &data).unwrap(), HashMap::from([
            (7, RelationNeighbours { players: vec![9], conditions: vec!["hello".into()] }),
            (9, RelationNeighbours { players: vec![7], conditions: vec![] }),
        ]));
        assert!(relation_neighbours(&levels, &data[..data.len() - 1]).is_none());
        let mut bad_edge = data.clone();
        let last = bad_edge.len() - 1;
        bad_edge[last] = 4;
        assert!(relation_neighbours(&levels, &bad_edge).is_none());
        assert!(relation_prices(&levels, &bad_edge).is_some());
        bad_edge[last] = 1; // self edge
        assert!(relation_neighbours(&levels, &bad_edge).is_none());
        bad_edge[last] = 0; // reversed duplicate
        assert!(relation_neighbours(&levels, &bad_edge).is_none());
        assert!(relation_prices(&levels, &data[..data.len() - 12]).is_none());
        let mut wrong = data.clone(); wrong[12] = 8; // the first UID no longer matches
        assert!(relation_prices(&levels, &wrong).is_none());
        assert_eq!(asked(&levels, &wrong, &[], &[]), HashMap::from([(7, [8, 0]), (9, [16, 0])]));
        let mut bad = data; bad[42] = 0xff; bad[43] = 0xff; // unbounded condition text is refused
        assert!(relation_prices(&levels, &bad).is_none());
    }

    #[test]
    fn what_a_recruit_asks_for() {
        let search = [search_line(1, 1, WAITS), search_line(2, 2, WAITS), search_line(3, 2, 2), search_line(4, 0, WAITS), search_line(5, 3, WAITS), search_line(6, 1, WAITS)].concat();
        // Two lines counted of three; a player of the relations map (6) keeps the level of its own table.
        let prices = u16s(&[2, 5, 50, 8, 90, 9, 99]);
        let sorted = |m: HashMap<u16, [u16; 2]>| m.into_iter().collect::<BTreeMap<_, _>>().into_iter().collect::<Vec<_>>();
        assert_eq!(sorted(asked(&u16s(&[4, 6, 12, 0, 4, 9, 0, 10, 100]), &[], &prices, &search)), [(1, [5, 50]), (2, [8, 90]), (6, [12, 0])]);
        let many = [u16s(&[300]), u16s(&[5, 60]).repeat(300)].concat();
        assert_eq!(asked(&[], &[], &many, &[search_line(1, NO_PRICE - 1, WAITS), search_line(2, NO_PRICE, WAITS)].concat()).keys().collect::<Vec<_>>(), [&1]);
        assert!(asked(&[9], &[], &[], &search[..50]).is_empty());
    }

    #[test]
    fn a_damaged_pack() {
        assert!(entries(b"PackNum").is_empty() && entries(&[0; 15]).is_empty());
        {
            let rom = cartridge("mr", "mrobj");
            let mut romfs = RomFs3ds::from_bytes(&rom).unwrap();
            let archive = B123Index::open(&mut romfs).unwrap().unwrap();
            let mut files = Cartridge { romfs: &mut romfs, archive };
            let pack = |size| Pack3ds { index: HashMap::from([(1, (4, size)), (2, (usize::MAX, 8))]), body: (0, u32::MAX) };
            assert!(files.numbered(&pack(8), 1).is_some());
            assert!(files.numbered(&pack(LARGEST_FILE + 1), 1).is_none() && files.numbered(&pack(8), 2).is_none());
            assert!(files.numbered(&Pack3ds { body: (0, 11), ..pack(8) }, 1).is_none(), "past the end of the pack");
        }
        let mut rom = cartridge("mr", "mrobj");
        // Numbers that point past the end, all over it.
        for i in (0..rom.len() - 4).step_by(332) {
            let kept: [u8; 4] = rom[i..i + 4].try_into().unwrap();
            rom[i..i + 4].copy_from_slice(&0x7FFF_FFFFu32.to_le_bytes());
            if let Ok(mut romfs) = RomFs3ds::from_bytes(&rom) {
                let _ = read(&mut romfs, None);
                let _ = picture(&mut romfs, "mr09b01");
            }
            rom[i..i + 4].copy_from_slice(&kept);
        }
    }

    #[test]
    fn story_forms_keep_their_records_but_share_cartridge_names() {
        let form = |uid, name: &str, nickname: &str, technique| Scouted {
            uid, name: name.into(), nickname: nickname.into(), profile: String::new(), aliases: vec![], edition: None,
            position: "FW".into(), element: "fire".into(), female: false, search: None, recruitment: None, relation_links: Vec::new(), relation_conditions: Vec::new(),
            techniques: vec![[technique, 1]], stats: vec![], growth: vec![], spots: vec![],
        };
        let mut players = vec![form(2151, "First form", "First", 1), form(3004, "Second form", "Second", 2),
            form(3937, "Second form", "Second", 3), form(3005, "Other", "Other", 4)];
        story_aliases(&mut players);
        assert_eq!(players[0].aliases, ["Second form", "Second"]);
        assert_eq!(players[1].aliases, ["First form", "First"]);
        assert_eq!(players[2].aliases, players[1].aliases);
        assert!(players[3].aliases.is_empty());
        assert_eq!(players.iter().map(|p| p.techniques[0][0]).collect::<Vec<_>>(), [1, 2, 3, 4]);
    }

    /// With a real cartridge: IE_TEST_3DS=…/ie3.3ds IE_TEST_LANG=fr cargo test --lib world -- --ignored
    /// --nocapture (IE_TEST_OUT=….json keeps what was read, out of the repository).
    #[test]
    #[ignore]
    fn real_3ds_cartridge() {
        let Some(mut romfs) = std::env::var("IE_TEST_3DS").ok().and_then(|p| RomFs3ds::open(Path::new(&p)).ok()) else {
            eprintln!("IE_TEST_3DS not given or not there: skipped");
            return;
        };
        let start = std::time::Instant::now();
        let w = read(&mut romfs, std::env::var("IE_TEST_LANG").ok().as_deref()).unwrap();
        let spots: usize = w.players.iter().map(|p| p.spots.len()).sum();
        let profiles = w.players.iter().filter(|p| !p.position.is_empty() && !p.profile.is_empty()).count();
        let named_players = w.players.iter().filter(|p| !p.position.is_empty()).count();
        assert!(profiles * 100 >= named_players * 95, "profiles from unitbase.STR");
        assert_eq!(w.stat_curves.len(), 6, "six base-stat growth curves from status_up.dat");
        assert!(w.players.iter().filter(|p| p.stats.len() == 9 && p.growth.len() == 9).count() * 100 >= named_players * 95, "player-specific growth indices");
        let chests: usize = w.places.iter().map(|p| p.chests.len()).sum();
        println!("{} in {:?}: {} places, {} players, {spots} spots, {chests} chests", w.game, start.elapsed(), w.places.len(), w.players.len());
        assert!(w.techniques.len() > 100, "the cartridge's named techniques must reach the wiki");
        assert!(w.techniques.iter().any(|m| m.kind == "shoot"));
        println!("{} named techniques", w.techniques.len());
        let move_descriptions = w.techniques.iter().filter(|m| !m.description.is_empty()).count();
        assert!(move_descriptions * 100 >= w.techniques.len() * 95, "technique descriptions from command.STR");
        assert!(w.techniques.iter().filter(|m| !m.evolution.is_empty()).count() > 100, "evolution groups from lvup_command.dat");
        assert!(w.techniques.iter().any(|m| m.evolution.iter().any(|stage| stage.uses == 90 && stage.power_bonus == 16)));
        if romfs.product_code().contains("AXGP") {
            let relations: Vec<_> = w.players.iter().filter(|p| p.recruitment == Some("relations")).filter_map(|p| p.search).collect();
            assert!(relations.len() > 100 && relations.iter().all(|p| p[1] > 0), "prices from the relations map");
            assert!(relations.iter().any(|p| p == &[8, 65]), "the price seen in the game");
            println!("{} relation recruits with prices", relations.len());
            assert!(w.players.iter().filter(|p| !p.relation_links.is_empty()).count() > 100, "direct player connections");
            assert!(w.players.iter().any(|p| !p.relation_conditions.is_empty()), "localized condition text");
        }
        if let (Some(first), Some(second)) = (w.players.iter().find(|p| p.uid == 2151), w.players.iter().find(|p| p.uid == 3004)) {
            assert!(first.aliases.contains(&second.name), "the two forms can be found under either name");
            assert!(second.aliases.contains(&first.name));
        }

        let art = w.item_art.as_ref().expect("item icons from the cartridge");
        let shown = w.items.iter().filter(|i| art.by_item.contains_key(&i.id)).count();
        assert!(shown > 100 && shown * 100 >= w.items.len() * 95, "named items have actual icons");
        println!("{shown} items with cartridge icons ({} distinct images)", art.images.len());
        let descriptions = w.item_details.values().filter(|d| !d.description.is_empty()).count();
        let equipment = w.item_details.values().filter(|d| d.bonuses.is_some()).count();
        assert!(descriptions * 100 >= w.items.len() * 95, "the descriptions in the cartridge's item text table");
        assert!(equipment > 100, "the signed statistics in the equipment table");
        println!("{descriptions} descriptions, {equipment} equipment bonus rows");

        for p in w.places.iter().filter(|p| p.map) {
            assert!(picture(&mut romfs, &p.id).is_some(), "{}", p.id);
        }
        if let Ok(out) = std::env::var("IE_TEST_OUT") {
            std::fs::write(out, serde_json::to_vec(&w).unwrap()).unwrap();
        }
    }
}
