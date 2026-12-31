//! A team shared from one save to another, to play against it offline (IE1 and IE2; `shared_team_ie3.rs` for IE3).
//!
//! The games keep the teams received in their Contact Mode ("Teamshare") in the save: ten places,
//! played against in Multiplayer > Contact Mode > Match. This makes the card of a save's team as
//! the game does before it sends it, and puts a card in a place of another save. The format is the
//! engine's `docs/modding/SHARED-TEAMS.md`; its `tools/share_team.py` reads the same files.

use std::collections::HashSet;
use std::path::Path;

use serde::Serialize;

use crate::error::fail;
use crate::shared_team_ie3;
use crate::saves::from_save_text;
use crate::save_edit::{data_end, fix_crcs, kind, put16, put32, u16_at, u32_at, GameKind};

const FILE_MAGIC: &[u8; 8] = b"IETEAM1\0";
const FILE_HEAD: usize = 16; // the magic, then the game ("ie1", "ie2") in 8 bytes
const FILE_SIZE: usize = FILE_HEAD + CARD + 4;
const IE3_FILE_SIZE: usize = FILE_HEAD + shared_team_ie3::SHARED + 4;
/// The largest team file.
pub(crate) const MAX_FILE_SIZE: usize = if FILE_SIZE > IE3_FILE_SIZE { FILE_SIZE } else { IE3_FILE_SIZE };
const BLOCK_CRC: usize = 0x8C;
const BLOCK_SIZE: usize = 0x90;
pub const PLACES: usize = 10;
const CARD: usize = 0x834;
const FIRST_CARD: usize = 8;
const PLAYER: usize = 0x70;
const RECORDS: usize = 100;
const LINEUP: usize = 16;
const FEWEST_PLAYERS: usize = 11;
const CARD_PLAYERS: usize = 0xD4;
const CARD_TEAM: usize = 0x7D4;
const CARD_LINEUP: usize = 0x814;
const PROFILE: usize = 0x4C0;
const MESSAGE: usize = 0x80;
/// In the team's 0x40 bytes: the story's formation, then the multiplayer one.
const FORMATIONS: [usize; 2] = [0x22, 0x3E];
/// The formations of eleven players, in both games; the next ones are those of matches of four.
const ELEVENS: std::ops::RangeInclusive<u16> = 1..=27;
const CREST: usize = 0x2D;
/// The numbers a card may use: past the end of its table the game reads what is not one.
const KITS: u16 = 484;
/// In the team: boots and gloves; in a player: shirt, boots, bracelet, pendant.
const TEAM_ITEMS: [usize; 3] = [0x30, 0x32, 0x34];
pub(crate) const PLAYER_ITEMS: [usize; 4] = [0x0E, 0x10, 0x12, 0x14];
pub(crate) const ITEMS: u16 = 1024;
pub(crate) const PLAYER_MOVES: usize = 0x38;
pub(crate) const MOVES: u16 = 512;
/// Six techniques, two partners each.
pub(crate) const PARTNERS: usize = 0x1C;
/// Players' numbers stop before (`unitno.dat`: 2930 at most in IE1 and IE2; IE3 reads 12 bits).
pub(crate) const UIDS: u16 = 0x1000;
/// The crests a player chooses from, in the three games; the first one for a team that has none.
pub(crate) const CRESTS: std::ops::RangeInclusive<u8> = 101..=124;
/// The items the games offer for a win when they find nothing the sender lacks.
const GIFTS: [u16; 2] = [11, 21];

/// Where a game keeps what a card is made of.
struct Layout {
    name: &'static str,
    players: usize,
    team: usize,
    /// One bit for each player who ever joined.
    joined: usize,
    /// Bytes of play records kept for each place, after the ten cards (IE2 only).
    records: usize,
}

const IE1: Layout = Layout { name: "ie1", players: 0x124C, team: 0x3E0C, joined: 0x728, records: 0 };
const IE2: Layout = Layout { name: "ie2", players: 0x13F8, team: 0x3FB8, joined: 0x72C, records: 0x28 };

impl Layout {
    fn size(&self) -> usize {
        FIRST_CARD + PLACES * (CARD + self.records)
    }

    fn card(&self, place: usize) -> usize {
        FIRST_CARD + place * CARD
    }

    fn record(&self, place: usize) -> usize {
        FIRST_CARD + PLACES * CARD + place * self.records
    }
}

/// A received team, as the launcher lists it.
#[derive(Serialize, Debug, PartialEq, Eq, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    /// 0 to 9; 0 to 19 in IE3.
    pub place: usize,
    pub team: String,
    pub player: String,
    pub level: u8,
    pub play_minutes: u32,
    pub players: usize,
}

/// The layout of a save of IE1 or IE2 whose checksums are right.
fn layout_of(d: &[u8]) -> Result<&'static Layout, String> {
    let layout = match kind(d)? {
        GameKind::Ie1 => &IE1,
        GameKind::Ie2 => &IE2,
        GameKind::Ie3 => return Err(fail("sharedTeam.otherGame").into()),
    };
    // The block follows the game's data, which ends at the same place in every checked cartridge.
    let end = if layout.records == 0 { 0x7E04 } else { 0x7F4C };
    if data_end(d) != end || end + layout.size() > d.len() {
        return Err(fail("saveEdit.regionNotChecked").into());
    }
    Ok(layout)
}

fn lineup_at(d: &[u8], at: usize) -> Vec<u16> {
    (0..LINEUP).map(|i| u16_at(d, at + 2 * i)).filter(|&uid| uid != 0).collect()
}

/// Different players in the first eleven places: a game can be saved with one of them empty.
fn count_starters(d: &[u8], lineup: usize) -> usize {
    let uids: HashSet<u16> = (0..FEWEST_PLAYERS).map(|i| u16_at(d, lineup + 2 * i)).filter(|&uid| uid != 0).collect();
    uids.len()
}

/// The card of this save's team (the one that plays in the story), as the game would send it.
fn make_card(d: &[u8]) -> Result<(&'static Layout, Vec<u8>), String> {
    let layout = layout_of(d)?;
    let uids = lineup_at(d, layout.team + 0x40);
    let starters = count_starters(d, layout.team + 0x40);
    if starters < FEWEST_PLAYERS {
        return Err(fail("sharedTeam.fewPlayers").with("count", starters).with("min", FEWEST_PLAYERS).into());
    }
    let mut card = vec![0u8; CARD];
    let mut levels = 0u32;
    for (i, &uid) in uids.iter().enumerate() {
        let from = (0..RECORDS)
            .map(|k| layout.players + k * PLAYER)
            .find(|&at| u16_at(d, at + 4) == uid)
            .ok_or_else(|| String::from(fail("saveEdit.badValue").with("what", "team").with("value", uid)))?;
        let to = CARD_PLAYERS + i * PLAYER; // no gap when a place is empty, as the game does
        card[to..to + PLAYER].copy_from_slice(&d[from..from + PLAYER]);
        if i < FEWEST_PLAYERS {
            levels += u32::from(d[from + 0x4A]);
        }
    }
    let count = FEWEST_PLAYERS as u32;
    let mut copy = |to: usize, from: usize, n: usize| card[to..to + n].copy_from_slice(&d[from..from + n]);
    copy(0x01, PROFILE + 0x4A, 1); // chapter
    copy(0x03, PROFILE + 0x2C, 1); // place of the story
    copy(0x04, PROFILE + 0x1C, 4); // play time
    copy(0x08, PROFILE + 0x14, 4); // money
    copy(0x0C, PROFILE + 0x24, 2);
    copy(0x14, PROFILE + 0x88, 8); // the cartridge's wireless number
    copy(0x1C, PROFILE, 0x14); // the player's name
    copy(0x34, PROFILE, 0x14); // who sent it
    copy(0x4C, PROFILE + 0x90, MESSAGE);
    copy(CARD_TEAM, layout.team, 0x40);
    copy(CARD_LINEUP, layout.team + 0x40, 2 * LINEUP);
    card[0x02] = ((2 * levels + count) / (2 * count)) as u8; // the mean of the eleven, rounded
    let joined: u32 = d[layout.joined..layout.joined + 0x12C].iter().map(|b| b.count_ones()).sum();
    let won = u16_at(&block_of(d, layout)?, 4); // matches won against received teams
    put16(&mut card, 0x10, won);
    put16(&mut card, 0x12, joined as u16);
    put16(&mut card, 0xCC, GIFTS[0]);
    put16(&mut card, 0xCE, GIFTS[1]);
    if layout.records != 0 {
        card[0xD0] = 2; // sent once (IE2 counts it)
    }
    // The player's own save is not refused for its look: the first formation, the first crest.
    for at in FORMATIONS.map(|at| CARD_TEAM + at) {
        if !ELEVENS.contains(&u16_at(&card, at)) {
            put16(&mut card, at, *ELEVENS.start());
        }
    }
    if !CRESTS.contains(&card[CARD_TEAM + CREST]) {
        card[CARD_TEAM + CREST] = *CRESTS.start();
    }
    check_card(&card)?;
    Ok((layout, card))
}

/// Nothing the game would read past its end: a team file can come from anyone.
fn check_card(card: &[u8]) -> Result<(), String> {
    let uids = lineup_at(card, CARD_LINEUP);
    let records = (0..LINEUP).map(|i| CARD_PLAYERS + i * PLAYER).filter(|&at| u16_at(card, at + 4) != 0);
    let players: Vec<u16> = records.clone().map(|at| u16_at(card, at + 4)).collect();
    let (a, b): (HashSet<_>, HashSet<_>) = (uids.iter().collect(), players.iter().collect());
    let texts = [(0x1C, 0x18), (0x34, 0x18), (0x4C, MESSAGE), (CARD_TEAM, 0x20)];
    if count_starters(card, CARD_LINEUP) < FEWEST_PLAYERS
        || a.len() != uids.len()
        || b.len() != players.len()
        || a != b
        || records.clone().any(|at| !(1..=99).contains(&card[at + 0x4A]))
        || FORMATIONS.iter().any(|&at| !ELEVENS.contains(&u16_at(card, CARD_TEAM + at)))
        || !CRESTS.contains(&card[CARD_TEAM + CREST])
        || u16_at(card, CARD_TEAM + 0x26) >= KITS
        || TEAM_ITEMS.iter().any(|&at| u16_at(card, CARD_TEAM + at) >= ITEMS)
        || records.clone().any(|at| !known_things(card, at))
        || texts.iter().any(|&(at, n)| !card[at..at + n].contains(&0))
    {
        return Err(fail("sharedTeam.badFile").into());
    }
    Ok(())
}

fn is_ie3(d: &[u8]) -> Result<bool, String> {
    Ok(matches!(kind(d)?, GameKind::Ie3))
}

/// A player, their equipment, techniques and partners are in the game's tables (the same offsets in the three games).
pub(crate) fn known_things(d: &[u8], player: usize) -> bool {
    u16_at(d, player + 4) < UIDS
        && (0..12).all(|i| u16_at(d, player + PARTNERS + 2 * i) < UIDS)
        && PLAYER_ITEMS.iter().all(|&at| u16_at(d, player + at) < ITEMS)
        && (0..6).all(|i| u16_at(d, player + PLAYER_MOVES + 2 * i) < MOVES)
}

/// The team file of a save.
pub fn export(d: &[u8]) -> Result<Vec<u8>, String> {
    let (name, card) = if is_ie3(d)? {
        ("ie3", shared_team_ie3::export(d)?)
    } else {
        let (layout, card) = make_card(d)?;
        (layout.name, card)
    };
    let mut out = Vec::with_capacity(MAX_FILE_SIZE);
    out.extend_from_slice(FILE_MAGIC);
    out.extend_from_slice(name.as_bytes());
    out.resize(FILE_HEAD, 0);
    out.extend_from_slice(&card);
    let crc = crc32fast::hash(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    Ok(out)
}

/// The game ("ie1", "ie2", "ie3") and the card of a team file.
fn open_file(data: &[u8]) -> Result<(&'static str, &[u8]), String> {
    let not_a_team = || String::from(fail("sharedTeam.notATeam"));
    if data.len() < FILE_HEAD || &data[..8] != FILE_MAGIC || data[11..FILE_HEAD].iter().any(|&b| b != 0) {
        return Err(not_a_team());
    }
    let (name, size) = [("ie1", FILE_SIZE), ("ie2", FILE_SIZE), ("ie3", IE3_FILE_SIZE)]
        .into_iter()
        .find(|(name, _)| data[8..11] == *name.as_bytes())
        .ok_or_else(not_a_team)?;
    if data.len() != size {
        return Err(not_a_team());
    }
    if u32_at(data, size - 4) != crc32fast::hash(&data[..size - 4]) {
        return Err(fail("sharedTeam.badFile").into());
    }
    let card = &data[FILE_HEAD..size - 4];
    if name == "ie3" { shared_team_ie3::check(card)? } else { check_card(card)? }
    Ok((name, card))
}

/// The received teams of a save; an empty block when it never had one.
fn block_of(d: &[u8], layout: &Layout) -> Result<Vec<u8>, String> {
    let start = data_end(d);
    let block = &d[start..start + layout.size()];
    if u32_at(d, BLOCK_CRC) == 0 || u32_at(block, 0) != 1 {
        // 0xFF, or a block the game does not read: as ten teams it would be ten made of nothing.
        return Ok(vec![0; layout.size()]);
    }
    if u32_at(d, BLOCK_CRC) != crc32fast::hash(block) {
        return Err(fail("saveEdit.badChecksum").into());
    }
    Ok(block.to_vec())
}

fn put_block(d: &mut [u8], layout: &Layout, mut block: Vec<u8>) {
    put32(&mut block, 0, 1);
    let start = data_end(d);
    d[start..start + layout.size()].copy_from_slice(&block);
    put32(d, BLOCK_CRC, crc32fast::hash(&block));
    put32(d, BLOCK_SIZE, layout.size() as u32);
    fix_crcs(d); // the summary holds the block's
}

/// The teams received, by place.
pub fn list(d: &[u8]) -> Result<Vec<Team>, String> {
    if is_ie3(d)? {
        return shared_team_ie3::list(d);
    }
    let layout = layout_of(d)?;
    let block = block_of(d, layout)?;
    let code = String::from_utf8_lossy(&d[0x14..0x18]).into_owned();
    Ok((0..PLACES)
        .filter_map(|place| {
            let card = &block[layout.card(place)..layout.card(place) + CARD];
            (card[0] != 0).then(|| Team {
                place,
                team: from_save_text(&card[CARD_TEAM..CARD_TEAM + 0x20], &code),
                player: from_save_text(&card[0x1C..0x34], &code),
                level: card[2],
                play_minutes: u32_at(card, 4) / 3600,
                players: lineup_at(card, CARD_LINEUP).len(),
            })
        })
        .collect())
}

/// Puts the team of a file in the first free place; returns the place.
pub fn add(d: &mut [u8], file: &[u8]) -> Result<usize, String> {
    let (other, card) = open_file(file)?;
    if is_ie3(d)? {
        if other != "ie3" {
            return Err(fail("sharedTeam.otherGame").into());
        }
        return shared_team_ie3::add(d, card);
    }
    let layout = layout_of(d)?;
    if other != layout.name {
        return Err(fail("sharedTeam.otherGame").into());
    }
    let mut block = block_of(d, layout)?;
    let place = (0..PLACES)
        .find(|&p| block[layout.card(p)] == 0)
        .ok_or_else(|| String::from(fail("sharedTeam.full").with("max", PLACES)))?;
    let at = layout.card(place);
    block[at..at + CARD].copy_from_slice(card);
    block[at] = 1;
    // Never what a file asks for: it could be any item.
    put16(&mut block, at + 0xCC, GIFTS[0]);
    put16(&mut block, at + 0xCE, GIFTS[1]);
    if layout.records != 0 {
        // Its page of play records: only the play time is known.
        let at = layout.record(place);
        block[at..at + layout.records].fill(0);
        let minutes = u32_at(card, 4) / 3600;
        put16(&mut block, at + 0x18, (minutes / 60).min(999) as u16);
        put16(&mut block, at + 0x1A, (minutes % 60) as u16);
    }
    put_block(d, layout, block);
    Ok(place)
}

/// Frees a place.
pub fn remove(d: &mut [u8], place: usize) -> Result<(), String> {
    if is_ie3(d)? {
        return shared_team_ie3::remove(d, place);
    }
    let layout = layout_of(d)?;
    let mut block = block_of(d, layout)?;
    if place >= PLACES || block[layout.card(place)] == 0 {
        return Err(fail("sharedTeam.noTeam").into());
    }
    block[layout.card(place)..layout.card(place) + CARD].fill(0);
    block[layout.record(place)..layout.record(place) + layout.records].fill(0);
    put_block(d, layout, block);
    Ok(())
}

/// Reads a team file, refusing a large one before it is loaded.
pub fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let failed = |e: std::io::Error| String::from(fail("fs.readFailed").with("path", path.display()).detail(e));
    let file = std::fs::metadata(path).map_err(failed)?;
    if !file.is_file() || ![FILE_SIZE as u64, IE3_FILE_SIZE as u64].contains(&file.len()) {
        return Err(fail("sharedTeam.notATeam").into());
    }
    std::fs::read(path).map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::code_of;

    /// A made-up save with a lineup of `players`, of whom the first is uid 10.
    fn save(game: &str, players: u16, name: &[u8]) -> Vec<u8> {
        let (layout, magic, end) =
            if game == "ie1" { (&IE1, b"INAZUMA_11_EU\0\0\0YEEF", 0x7E04) } else { (&IE2, b"INAZUMA2_12_EU\0\0BEEF", 0x7F4C) };
        let mut d = vec![0xFFu8; 0x10000];
        d[..end].fill(0);
        d[4..0x18].copy_from_slice(magic);
        put32(&mut d, 0x18, 0x1915_0A04);
        put32(&mut d, 0x1C, 0x40);
        d[0x24] = 1;
        put32(&mut d, 0x48, 0x1915_0A04);
        put32(&mut d, 0x4C, end as u32 - 0x40);
        d[PROFILE..PROFILE + name.len()].copy_from_slice(name);
        put32(&mut d, PROFILE + 0x1C, 216_000 * 5 + 3600 * 7); // 5 h 07
        for i in 0..players {
            let at = layout.players + usize::from(i) * PLAYER;
            put32(&mut d, at, 1000 + u32::from(i));
            put16(&mut d, at + 4, 10 + i);
            d[at + 0x4A] = 20 + i as u8;
            put16(&mut d, layout.team + 0x40 + 2 * usize::from(i), 10 + i);
            d[layout.joined + usize::from(i)] = 1;
        }
        d[layout.team..layout.team + 6].copy_from_slice(b"Raimon");
        for at in FORMATIONS {
            put16(&mut d, layout.team + at, 1);
        }
        fix_crcs(&mut d);
        d
    }

    #[test]
    fn a_team_goes_to_another_save() {
        for (game, end, size) in [("ie1", 0x7E04, 0x5210), ("ie2", 0x7F4C, 0x53A0)] {
            let file = export(&save(game, 12, b"Ana")).unwrap();
            let mine = save(game, 12, b"Bo");
            assert_eq!(list(&mine).unwrap(), []);
            let mut d = mine.clone();
            assert_eq!(add(&mut d, &file).unwrap(), 0);
            let team = Team { place: 0, team: "Raimon".into(), player: "Ana".into(), level: 25, play_minutes: 307, players: 12 };
            assert_eq!(list(&d).unwrap(), [team]);
            // The game's data did not move, the block has the game's size and a right checksum.
            assert_eq!(d[0xC0..end], mine[0xC0..end]);
            assert_eq!(d[end + size..], mine[end + size..]);
            assert_eq!((u32_at(&d, BLOCK_CRC), u32_at(&d, BLOCK_SIZE)), (crc32fast::hash(&d[end..end + size]), size as u32));
            assert_eq!(u32_at(&d, end), 1);
            // The nine other places are free: 0xFF there would be nine teams made of nothing.
            assert!((1..PLACES).all(|p| d[end + FIRST_CARD + p * CARD] == 0));
            for place in 1..PLACES {
                assert_eq!(add(&mut d, &file).unwrap(), place);
            }
            assert_eq!(code_of(&add(&mut d, &file).unwrap_err()), Some("sharedTeam.full".into()));
            remove(&mut d, 4).unwrap();
            assert_eq!(list(&d).unwrap().len(), 9);
            assert_eq!(code_of(&remove(&mut d, 4).unwrap_err()), Some("sharedTeam.noTeam".into()));
            assert_eq!(code_of(&remove(&mut d, 10).unwrap_err()), Some("sharedTeam.noTeam".into()));
            assert_eq!(add(&mut d, &file).unwrap(), 4);
        }
    }

    #[test]
    fn refused() {
        let good = export(&save("ie1", 12, b"Ana")).unwrap();
        let mut ie2 = save("ie2", 12, b"Bo");
        let untouched = ie2.clone();
        let mut code = |file: &[u8]| code_of(&add(&mut ie2, file).unwrap_err()).unwrap();
        assert_eq!(code(&good), "sharedTeam.otherGame");
        assert_eq!(code(b"IETEAM1\0"), "sharedTeam.notATeam");
        let mut damaged = good.clone();
        damaged[100] ^= 1;
        assert_eq!(code(&damaged), "sharedTeam.badFile");
        // Right checksum, wrong inside: a player of the lineup who is not there, a name without an end.
        // One in two places, a level out of range, a place of the eleven empty.
        for (at, bytes) in [
            (CARD_PLAYERS + 0x4A, &[200u8][..]),
            (CARD_LINEUP + 4, &[0, 0][..]),
            (CARD_LINEUP, &[0xE7, 3][..]), 
            (CARD_TEAM, &[b'A'; 0x20][..]),
            (CARD_LINEUP, &[11, 0][..]),
            // No such formation, one of four players, none for the wireless modes; no such crest.
            (CARD_TEAM + FORMATIONS[0], &[0xFF, 0xFF][..]),
            (CARD_TEAM + FORMATIONS[0], &[0, 0][..]),
            (CARD_TEAM + FORMATIONS[0], &[28, 0][..]),
            (CARD_TEAM + FORMATIONS[1], &[0xFF, 0xFF][..]),
            (CARD_TEAM + CREST, &[100][..]),
            (CARD_TEAM + CREST, &[125][..]),
            // Past the end of the tables: kit, gloves, a player's boots and technique.
            (CARD_TEAM + 0x26, &[0xE4, 1][..]),
            (CARD_TEAM + 0x34, &[0, 4][..]),
            (CARD_PLAYERS + 0x10, &[0, 4][..]),
            (CARD_PLAYERS + PARTNERS + 22, &[0, 16][..]),
            (CARD_PLAYERS + PLAYER_MOVES + 10, &[0, 2][..]),
        ] {
            let mut bad = good.clone();
            bad[FILE_HEAD + at..FILE_HEAD + at + bytes.len()].copy_from_slice(bytes);
            let crc = crc32fast::hash(&bad[..FILE_SIZE - 4]);
            put32(&mut bad, FILE_SIZE - 4, crc);
            assert_eq!(code(&bad), "sharedTeam.badFile");
        }
        assert_eq!(ie2, untouched);
        assert_eq!(code_of(&export(&save("ie2", 10, b"Ana")).unwrap_err()), Some("sharedTeam.fewPlayers".into()));
    }

    #[test]
    fn a_file_does_not_choose_what_is_won() {
        let mut file = export(&save("ie1", 12, b"Ana")).unwrap();
        put32(&mut file, FILE_HEAD + 0xCC, 0xFFFF_003E);
        let crc = crc32fast::hash(&file[..FILE_SIZE - 4]);
        put32(&mut file, FILE_SIZE - 4, crc);
        let mut d = save("ie1", 12, b"Bo");
        add(&mut d, &file).unwrap();
        assert_eq!([u16_at(&d, 0x7E0C + 0xCC), u16_at(&d, 0x7E0C + 0xCE)], GIFTS);
    }

    /// With real saves (`IE_TEAM_SAVES`: a folder of .sav), the engine's tool makes the same file:
    /// `IE_TEAM_FILES` holds `<name>.ieteam` for each, and `<name>.sav`, the save with its own team added.
    #[test]
    fn same_files_as_the_engine_tool() {
        let (Ok(saves), Ok(files)) = (std::env::var("IE_TEAM_SAVES"), std::env::var("IE_TEAM_FILES")) else { return };
        let mut seen = 0;
        for entry in std::fs::read_dir(files).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "ieteam")) {
            let stem = entry.path().file_stem().unwrap().to_string_lossy().into_owned();
            let d = std::fs::read(Path::new(&saves).join(format!("{stem}.sav"))).unwrap();
            let file = export(&d).unwrap();
            assert!(file == std::fs::read(entry.path()).unwrap(), "{stem}");
            let mut added = d;
            add(&mut added, &file).unwrap();
            assert!(added == std::fs::read(entry.path().with_extension("sav")).unwrap(), "{stem}");
            seen += 1;
        }
        assert!(seen > 0);
    }
}
