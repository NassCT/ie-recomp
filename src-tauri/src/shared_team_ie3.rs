//! A team shared from one Inazuma Eleven 3 save to another (Nintendo 3DS), to play against it offline.
//!
//! The game keeps the teams received by StreetPass in the save: ten received, ten favourites. It only
//! plays against a favourite, so a friend's team goes there first. The format is the 3DS engine's
//! `docs/IE3-SAVE.md` ("Extra block"); its `tools/ie3_friends.py` writes the same bytes.
//! `shared_team.rs` calls this for an IE3 save or team file.

use std::collections::HashSet;

use crate::error::fail;
use crate::save_edit::{fix_crcs_ie3, put16, put32, u16_at, u32_at};
use crate::saves::from_eu_text;
use crate::shared_team::{known_things, Team, CRESTS, ITEMS, UIDS};

/// The extra block, after the game's data.
const BLOCK: usize = 0x5A68;
const VERSION: u32 = 2;
const HAS_EXTRA: usize = 0x25;
const MET: usize = BLOCK + 4;
const CARDS: usize = BLOCK + 8;
const FIGURES: usize = BLOCK + 0x9C48;
/// The player's own tournaments, then the one that came with each team.
const OWN_CUPS: usize = BLOCK + 0x9F68;
const OWN_PLACES: usize = 4;
const CUPS: usize = BLOCK + 0x9FD8;
const CUP: usize = 0x1C;
const PLACES: usize = 20;
const FIRST_FAVOURITE: usize = 10;

const CARD: usize = 0x7D0;
const FIGURE: usize = 0x28;
/// What a team file holds: the card, the figures of "Play Records", then a tournament (zeros without one).
pub(crate) const SHARED: usize = CARD + FIGURE + CUP;
const S_CUP: usize = CARD + FIGURE;

const PLAYER: usize = 0x6C;
const LINEUP: usize = 16;
const FEWEST_PLAYERS: usize = 11;
const P_UID: usize = 0x04;
const P_GOALS: usize = 0x06;
const P_GAMES: usize = 0x0A;
const P_LEVEL: usize = 0x4A;
/// One bit for each player who ever joined, at `JOINED`.
const JOINED_BYTES: usize = 0x148;

// In the save.
const JOINED: usize = 0x784;
const PLAYERS: usize = 0x11F8;
const RECORDS: usize = 100;
const TEAM: usize = 0x3C28;
const STORY_LINEUP: usize = 0x3C74;
/// "Connect team 1": the one the game sends.
const CONNECT_LINEUP: usize = 0x3CC4;

// In a card.
const C_LEVEL: usize = 0x02;
const C_PLAY_TIME: usize = 0x04;
const C_NAME: usize = 0x20;
const C_SENDER: usize = 0x38;
const C_GIFTS: usize = 0x90;
const C_FLAGS: usize = 0x95;
/// In the flags: a tournament came along.
const HAS_CUP: u8 = 2;
const C_PLAYERS: usize = 0x98;
const C_TEAM: usize = 0x758;
const C_LINEUP: usize = 0x7A4;
const C_TACTICS: usize = 0x7C4;
const TEAM_BYTES: usize = 0x4C;
/// In the team's bytes: the story's formation, the Connect team's, the crest.
const FORMATION: usize = 0x22;
const CONNECT_FORMATION: usize = 0x48;
const CREST: usize = 0x2D;
/// The formations of eleven players. With 0 or one of a match of four the team has nobody on the pitch; a number
/// far out of the table stops the game.
const ELEVENS: std::ops::RangeInclusive<u16> = 1..=49;
const KITS: u16 = 561;
/// Boots and gloves. An unknown pair of gloves stops the game before the match.
const TEAM_ITEMS: [usize; 4] = [0x30, 0x32, 0x34, 0x4A];

fn card_at(place: usize) -> usize {
    CARDS + place * CARD
}

/// The save has the list the game reads. `save_edit::kind` checked the four checksums.
fn check_block(d: &[u8]) -> Result<(), String> {
    if d[HAS_EXTRA] == 0 || u32_at(d, BLOCK) != VERSION {
        return Err(fail("saveEdit.regionNotChecked").into());
    }
    Ok(())
}

fn lineup_at(d: &[u8], at: usize) -> Vec<u16> {
    (0..LINEUP).map(|i| u16_at(d, at + 2 * i)).collect()
}

/// Different players in the first eleven places.
fn count_starters(lineup: &[u16]) -> usize {
    lineup[..FEWEST_PLAYERS].iter().filter(|&&uid| uid != 0).collect::<HashSet<_>>().len()
}

fn player_at(d: &[u8], uid: u16) -> Option<usize> {
    (0..RECORDS).map(|k| PLAYERS + k * PLAYER).find(|&at| u16_at(d, at + P_UID) == uid)
}

/// The team of a save, as the game would send it: its Connect team 1, or the story's without one.
pub(crate) fn export(d: &[u8]) -> Result<Vec<u8>, String> {
    check_block(d)?;
    let whole = |lineup: &[u16]| {
        let uids: Vec<u16> = lineup.iter().copied().filter(|&uid| uid != 0).collect();
        count_starters(lineup) == FEWEST_PLAYERS && uids.iter().collect::<HashSet<_>>().len() == uids.len()
    };
    // Without the players who are not in the save any more.
    let known = |at: usize| -> Vec<u16> {
        lineup_at(d, at).into_iter().map(|uid| if uid != 0 && player_at(d, uid).is_some() { uid } else { 0 }).collect()
    };
    let connect = known(CONNECT_LINEUP);
    let story = known(STORY_LINEUP);
    let sends_connect = whole(&connect);
    let lineup = if sends_connect { connect } else { story };
    if !whole(&lineup) {
        return Err(fail("sharedTeam.fewPlayers").with("count", count_starters(&lineup)).with("min", FEWEST_PLAYERS).into());
    }

    let mut card = vec![0u8; CARD];
    let mut levels = 0u32;
    let mut count = 0u32;
    for (i, &uid) in lineup.iter().enumerate().filter(|(_, &uid)| uid != 0) {
        let from = player_at(d, uid).ok_or_else(|| String::from(fail("saveEdit.badValue").with("what", "team").with("value", uid)))?;
        let to = C_PLAYERS + count as usize * PLAYER;
        card[to..to + PLAYER].copy_from_slice(&d[from..from + PLAYER]);
        put16(&mut card, C_LINEUP + 2 * i, uid);
        levels += u32::from(d[from + P_LEVEL]);
        count += 1;
    }
    let mut copy = |to: usize, from: usize, n: usize| card[to..to + n].copy_from_slice(&d[from..from + n]);
    copy(0x01, 0x51E, 1); // chapter
    copy(0x03, 0x500, 1); // place of the story
    copy(C_PLAY_TIME, 0x4F0, 4);
    copy(0x08, 0x4E8, 4); // prestige
    copy(0x0C, 0x4F8, 2); // matches won against received teams
    copy(0x10, MET, 2);
    copy(C_NAME, 0x4C8, 0x14);
    copy(C_SENDER, 0x4C8, 0x14);
    copy(0x50, 0x588, 0x40); // the presentation
    copy(0x96, 0x1048, 2);
    copy(C_TEAM, TEAM, TEAM_BYTES);
    card[0] = 1;
    card[C_FLAGS] = 1;
    card[C_LEVEL] = ((levels + count / 2) / count) as u8;
    let joined: u32 = d[JOINED..JOINED + JOINED_BYTES].iter().map(|b| b.count_ones()).sum();
    put16(&mut card, 0x12, joined as u16);
    let team = &mut card[C_TEAM..C_TEAM + TEAM_BYTES];
    if team.starts_with(b"Inazuma Jap") {
        team[7..0x1F].fill(0); // the game shortens the national team's name
    }
    if sends_connect {
        // As the game does: the formation of the team sent comes first.
        for i in 0..2 {
            team.swap(FORMATION + i, CONNECT_FORMATION + i);
        }
    }
    // The player's own save is not refused for its look: the first formation, the first crest.
    for at in [FORMATION, CONNECT_FORMATION] {
        if !ELEVENS.contains(&u16_at(team, at)) {
            put16(team, at, *ELEVENS.start());
        }
    }
    if !CRESTS.contains(&team[CREST]) {
        team[CREST] = *CRESTS.start();
    }
    card.extend_from_slice(&figures(d, joined));
    // The game asks which of the four to send; here, the first.
    let own = (0..OWN_PLACES).map(|i| &d[OWN_CUPS + i * CUP..][..CUP]).find(|cup| is_cup(cup) && cup_is_known(cup));
    card.extend_from_slice(own.unwrap_or(&[0; CUP]));
    if own.is_some() {
        card[C_FLAGS] |= HAS_CUP;
    }
    check(&card)?;
    Ok(card)
}

/// A place without a tournament has cup 0, whatever the rest.
fn is_cup(cup: &[u8]) -> bool {
    cup[0] >> 3 != 0
}

/// Cup 1 to 16 (the game's `TournamentTeam01.dat` to 16), one of its three names, seven opponents and three
/// prizes among its sixteen, then the name of who made it. The game's own check, plus the end of the name.
fn cup_is_known(cup: &[u8]) -> bool {
    (1..=16).contains(&(cup[0] >> 3)) && cup[0] >> 1 & 3 < 3 && cup[1..11].iter().all(|&n| n < 16) && cup[CUP - 1] == 0
}

/// The figures of "Play Records".
fn figures(d: &[u8], joined: u32) -> Vec<u8> {
    let mut f = vec![0u8; FIGURE];
    let mut players: Vec<[u16; 3]> = (0..RECORDS)
        .map(|k| PLAYERS + k * PLAYER)
        .map(|at| [u16_at(d, at + P_UID), u16_at(d, at + P_GOALS), u16_at(d, at + P_GAMES)])
        .filter(|p| p[0] != 0)
        .collect();
    f[0x22] = players.len() as u8;
    players.sort_by_key(|p| std::cmp::Reverse(p[2]));
    for (i, p) in players.iter().take(3).enumerate() {
        put16(&mut f, 0x0C + 4 * i, p[0]);
        put16(&mut f, 0x0E + 4 * i, p[2].min(9999));
    }
    players.sort_by_key(|p| std::cmp::Reverse(p[1])); // equal goals: the most matches first
    for (i, p) in players.iter().take(3).enumerate() {
        put16(&mut f, 4 * i, p[0]);
        put16(&mut f, 4 * i + 2, p[1].min(9999));
    }
    let minutes = u32_at(d, 0x4F0) / 3600;
    put16(&mut f, 0x18, (minutes / 60).min(999) as u16);
    put16(&mut f, 0x1A, (minutes % 60) as u16);
    put16(&mut f, 0x1C, u32_at(d, 0x564).min(9999) as u16); // 4v4 battles
    put16(&mut f, 0x1E, u16_at(d, 0x608).min(9999)); // matches won
    put16(&mut f, 0x20, joined.min(9999) as u16);
    let (won, lost) = (u32::from(u16_at(d, TEAM + 0x44)), u32::from(u16_at(d, TEAM + 0x46)));
    f[0x23] = (won * 100).checked_div(won + lost).unwrap_or(0) as u8; // duels won, in %
    f
}

/// Nothing the game would read past its end: a team file can come from anyone.
pub(crate) fn check(shared: &[u8]) -> Result<(), String> {
    let lineup = lineup_at(shared, C_LINEUP);
    let uids: Vec<u16> = lineup.iter().copied().filter(|&uid| uid != 0).collect();
    let records: Vec<usize> = (0..LINEUP).map(|i| C_PLAYERS + i * PLAYER).filter(|&at| u16_at(shared, at + P_UID) != 0).collect();
    let players: Vec<u16> = records.iter().map(|&at| u16_at(shared, at + P_UID)).collect();
    let (a, b): (HashSet<_>, HashSet<_>) = (uids.iter().collect(), players.iter().collect());
    let best = (0..6).map(|i| u16_at(shared, CARD + 4 * i));
    if shared.len() != SHARED
        || count_starters(&lineup) < FEWEST_PLAYERS
        || a.len() != uids.len()
        || b.len() != players.len()
        || a != b
        || best.into_iter().any(|uid| uid >= UIDS)
        || records.iter().any(|&at| !(1..=99).contains(&shared[at + P_LEVEL]))
        || [FORMATION, CONNECT_FORMATION].iter().any(|&at| !ELEVENS.contains(&u16_at(shared, C_TEAM + at)))
        || !CRESTS.contains(&shared[C_TEAM + CREST])
        || u16_at(shared, C_TEAM + 0x26) >= KITS
        || TEAM_ITEMS.iter().any(|&at| u16_at(shared, C_TEAM + at) >= ITEMS)
        || records.iter().any(|&at| !known_things(shared, at))
        || !(shared[S_CUP..] == [0; CUP] || cup_is_known(&shared[S_CUP..]))
        || [(C_NAME, 0x18), (C_SENDER, 0x18), (C_TEAM, 0x20)].iter().any(|&(at, n)| !shared[at..at + n].contains(&0))
    {
        return Err(fail("sharedTeam.badFile").into());
    }
    Ok(())
}

/// The teams received, by place: 0 to 9 received, 10 to 19 favourites.
pub(crate) fn list(d: &[u8]) -> Result<Vec<Team>, String> {
    check_block(d)?;
    Ok((0..PLACES)
        .filter_map(|place| {
            let card = &d[card_at(place)..card_at(place) + CARD];
            (card[0] != 0).then(|| Team {
                place,
                team: from_eu_text(&card[C_TEAM..C_TEAM + 0x20]),
                player: from_eu_text(&card[C_NAME..C_NAME + 0x18]),
                level: card[C_LEVEL],
                play_minutes: u32_at(card, C_PLAY_TIME) / 3600,
                players: lineup_at(card, C_LINEUP).iter().filter(|&&uid| uid != 0).count(),
            })
        })
        .collect())
}

/// Puts a team that passed `check` among the favourites: a match is not offered against the others.
pub(crate) fn add(d: &mut [u8], shared: &[u8]) -> Result<usize, String> {
    check_block(d)?;
    let place = (FIRST_FAVOURITE..PLACES)
        .find(|&p| d[card_at(p)] == 0)
        .ok_or_else(|| String::from(fail("sharedTeam.full").with("max", PLACES - FIRST_FAVOURITE)))?;
    clear(d, place);
    let at = card_at(place);
    d[at..at + CARD].copy_from_slice(&shared[..CARD]);
    let figures = FIGURES + place * FIGURE;
    d[figures..figures + FIGURE].copy_from_slice(&shared[CARD..S_CUP]);
    // Never what a file asks for: any item could be won. Nothing was won yet.
    put32(d, at + C_GIFTS, 0);
    d[at] = 1;
    d[at + 0x0E] = 0;
    d[at + C_FLAGS] = 1;
    let cup = &shared[S_CUP..];
    if is_cup(cup) {
        d[at + C_FLAGS] |= HAS_CUP;
        let theirs = CUPS + place * CUP;
        d[theirs..theirs + CUP].copy_from_slice(cup);
        // The game offers to keep it when a team becomes a favourite, which this one is already.
        let own = |i: usize| OWN_CUPS + i * CUP..OWN_CUPS + (i + 1) * CUP;
        if !(0..OWN_PLACES).any(|i| d[own(i)] == *cup) {
            if let Some(free) = (0..OWN_PLACES).find(|&i| !is_cup(&d[own(i)])) {
                d[own(free)].copy_from_slice(cup);
            }
        }
    }
    d[at + C_TACTICS..at + CARD].fill(0);
    fix_crcs_ie3(d);
    Ok(place)
}

/// Frees a place.
pub(crate) fn remove(d: &mut [u8], place: usize) -> Result<(), String> {
    check_block(d)?;
    if place >= PLACES || d[card_at(place)] == 0 {
        return Err(fail("sharedTeam.noTeam").into());
    }
    clear(d, place);
    fix_crcs_ie3(d);
    Ok(())
}

fn clear(d: &mut [u8], place: usize) {
    d[card_at(place)..card_at(place) + CARD].fill(0);
    d[FIGURES + place * FIGURE..FIGURES + (place + 1) * FIGURE].fill(0);
    d[CUPS + place * CUP..CUPS + (place + 1) * CUP].fill(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::code_of;
    use crate::shared_team;

    /// A made-up save with a story lineup of `players`, of whom the first is uid 10, and no Connect team.
    fn save(players: u16, name: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; 0x10000];
        d[4..20].copy_from_slice(b"INAZUMA_ELEVEN3\0");
        put32(&mut d, 0x18, 0x24);
        put32(&mut d, 0x1C, 0x40);
        d[0x24] = 1;
        d[HAS_EXTRA] = 1;
        put32(&mut d, 0x48, 0x1915_0A04);
        put32(&mut d, 0x4C, 0x5A28);
        put32(&mut d, 0x98, 0xA208);
        d[0x4C8..0x4C8 + name.len()].copy_from_slice(name);
        put32(&mut d, 0x4F0, 216_000 * 5 + 3600 * 7); // 5 h 07
        for i in 0..players {
            let at = PLAYERS + usize::from(i) * PLAYER;
            put16(&mut d, at + P_UID, 10 + i);
            put16(&mut d, at + P_GOALS, i);
            put16(&mut d, at + P_GAMES, 50 - i);
            d[at + P_LEVEL] = 20 + i as u8;
            put16(&mut d, STORY_LINEUP + 2 * usize::from(i), 10 + i);
        }
        d[TEAM..TEAM + 6].copy_from_slice(b"Raimon");
        put16(&mut d, TEAM + FORMATION, 5);
        put16(&mut d, TEAM + CONNECT_FORMATION, 9);
        put32(&mut d, BLOCK, VERSION);
        fix_crcs_ie3(&mut d);
        d
    }

    fn signed(mut file: Vec<u8>) -> Vec<u8> {
        let end = file.len() - 4;
        let crc = crc32fast::hash(&file[..end]);
        put32(&mut file, end, crc);
        file
    }

    #[test]
    fn a_team_goes_to_another_save() {
        let file = shared_team::export(&save(12, b"Ana")).unwrap();
        let mine = save(12, b"Bo");
        assert_eq!(shared_team::list(&mine).unwrap(), []);
        let mut d = mine.clone();
        assert_eq!(shared_team::add(&mut d, &file).unwrap(), FIRST_FAVOURITE);
        let team = Team { place: 10, team: "Raimon".into(), player: "Ana".into(), level: 26, play_minutes: 307, players: 12 };
        assert_eq!(shared_team::list(&d).unwrap(), [team]); // its checksums are right, or `list` fails
        assert_eq!(d[0xC8..BLOCK], mine[0xC8..BLOCK]);
        shared_team::remove(&mut d, 10).unwrap();
        assert_eq!(d, mine);
        for place in 10..20 {
            assert_eq!(shared_team::add(&mut d, &file).unwrap(), place);
        }
        assert_eq!(code_of(&shared_team::add(&mut d, &file).unwrap_err()), Some("sharedTeam.full".into()));
        assert_eq!(code_of(&shared_team::remove(&mut d, 20).unwrap_err()), Some("sharedTeam.noTeam".into()));
    }

    #[test]
    fn the_connect_team_is_sent_first() {
        let mut d = save(12, b"Ana");
        let formations = |card: &[u8]| (u16_at(card, C_TEAM + FORMATION), u16_at(card, C_TEAM + CONNECT_FORMATION));
        assert_eq!(formations(&export(&d).unwrap()), (5, 9));
        for i in 0..11u16 {
            put16(&mut d, CONNECT_LINEUP + 2 * usize::from(i), 21 - i);
        }
        fix_crcs_ie3(&mut d);
        let card = export(&d).unwrap();
        assert_eq!(formations(&card), (9, 5));
        assert_eq!((u16_at(&card, C_LINEUP), u16_at(&card, C_PLAYERS + P_UID)), (21, 21));
        assert_eq!(card[C_TEAM + CREST], *CRESTS.start());
        // A player on the bench who left the save is not sent.
        put16(&mut d, CONNECT_LINEUP + 22, 999);
        assert_eq!(export(&d).unwrap(), card);
        // The best scorer, the one who played most, 5 h 07.
        let f = &card[CARD..];
        assert_eq!([u16_at(f, 0), u16_at(f, 2), u16_at(f, 0x0C), u16_at(f, 0x0E), u16_at(f, 0x18), u16_at(f, 0x1A)], [21, 11, 10, 50, 5, 7]);
    }

    #[test]
    fn refused() {
        let good = shared_team::export(&save(12, b"Ana")).unwrap();
        let mut mine = save(12, b"Bo");
        let untouched = mine.clone();
        let mut code = |file: &[u8]| code_of(&shared_team::add(&mut mine, file).unwrap_err()).unwrap();
        assert_eq!(code(&good[..good.len() - 1]), "sharedTeam.notATeam");
        assert_eq!(code(b"IETEAM1\0ie3"), "sharedTeam.notATeam");
        let mut other = good.clone();
        other[10] = b'1';
        assert_eq!(code(&signed(other)), "sharedTeam.notATeam");
        let mut damaged = good.clone();
        damaged[100] ^= 1;
        assert_eq!(code(&damaged), "sharedTeam.badFile");
        for (at, bytes) in [
            (C_PLAYERS + P_LEVEL, &[200u8][..]),
            (C_LINEUP + 4, &[0, 0][..]),
            (C_LINEUP, &[11, 0][..]),
            (C_TEAM, &[b'A'; 0x20][..]),
            (CARD, &[0xFF, 0xFF][..]),
            (C_TEAM + FORMATION, &[0xFF, 0xFF][..]),
            (C_TEAM + FORMATION, &[0, 0][..]),
            (C_TEAM + FORMATION, &[50, 0][..]),
            (C_TEAM + CONNECT_FORMATION, &[0xFF, 0xFF][..]),
            (C_TEAM + CREST, &[100][..]),
            (C_TEAM + CREST, &[125][..]),
            (C_TEAM + 0x26, &[0x31, 2][..]),
            (C_TEAM + 0x34, &[0, 4][..]),
            (C_TEAM + 0x4A, &[0, 4][..]),
            (C_PLAYERS + 0x10, &[0, 4][..]),
            (C_PLAYERS + 0x1C, &[0, 16][..]),
            (C_PLAYERS + 0x38, &[0, 2][..]),
        ] {
            let mut bad = good.clone();
            bad[16 + at..16 + at + bytes.len()].copy_from_slice(bytes);
            assert_eq!(code(&signed(bad)), "sharedTeam.badFile");
        }
        assert_eq!(mine, untouched);
        assert_eq!(code_of(&shared_team::export(&save(10, b"Ana")).unwrap_err()), Some("sharedTeam.fewPlayers".into()));
        let mut old = save(12, b"Ana");
        put32(&mut old, BLOCK, 1);
        fix_crcs_ie3(&mut old);
        assert_eq!(code_of(&shared_team::list(&old).unwrap_err()), Some("saveEdit.regionNotChecked".into()));
    }

    #[test]
    fn a_file_does_not_choose_what_is_won() {
        let mut file = shared_team::export(&save(12, b"Ana")).unwrap();
        put32(&mut file, 16 + C_GIFTS, 0x0014_001E);
        file[16 + C_FLAGS] = 0xFF;
        let mut d = save(12, b"Bo");
        shared_team::add(&mut d, &signed(file)).unwrap();
        assert_eq!((u32_at(&d, card_at(10) + C_GIFTS), d[card_at(10) + C_FLAGS]), (0, 1));
    }

    #[test]
    fn a_tournament_comes_along() {
        let mut cup = *b"\x0A\x00\x01\x02\x03\x04\x05\x0F\x00\x01\x0FAna\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
        let mut friend = save(12, b"Ana");
        friend[OWN_CUPS + CUP..OWN_CUPS + 2 * CUP].copy_from_slice(&cup); // in the second place
        fix_crcs_ie3(&mut friend);
        let file = shared_team::export(&friend).unwrap();
        let mine = save(12, b"Bo");
        let mut d = mine.clone();
        shared_team::add(&mut d, &file).unwrap();
        shared_team::add(&mut d, &file).unwrap();
        assert_eq!((d[card_at(11) + C_FLAGS], &d[CUPS + 11 * CUP..CUPS + 12 * CUP]), (3, &cup[..]));
        // Kept once among the player's own, and it stays there when the teams go.
        assert_eq!((&d[OWN_CUPS..OWN_CUPS + CUP], &d[OWN_CUPS + CUP..CUPS]), (&cup[..], &[0; 3 * CUP][..]));
        shared_team::remove(&mut d, 10).unwrap();
        shared_team::remove(&mut d, 11).unwrap();
        d[OWN_CUPS..OWN_CUPS + CUP].fill(0);
        fix_crcs_ie3(&mut d);
        assert_eq!(d, mine);
        // Four of the player's own: none is replaced.
        for i in 0..OWN_PLACES {
            cup[1] = 1 + i as u8;
            d[OWN_CUPS + i * CUP..OWN_CUPS + (i + 1) * CUP].copy_from_slice(&cup);
        }
        fix_crcs_ie3(&mut d);
        let own = d[OWN_CUPS..CUPS].to_vec();
        shared_team::add(&mut d, &file).unwrap();
        assert_eq!(d[OWN_CUPS..CUPS], own);
        // No such cup, name, opponent or prize; a name without an end.
        for (at, value) in [(0, 0x02), (0, 0x88), (0, 0x0E), (1, 16), (7, 255), (8, 16), (10, 255), (CUP - 1, b'A')] {
            let mut bad = file.clone();
            bad[16 + S_CUP + at] = value;
            assert_eq!(code_of(&shared_team::add(&mut d, &signed(bad)).unwrap_err()), Some("sharedTeam.badFile".into()), "{at}");
        }
    }

    /// With real saves: `IE3_TEAM_SAVES` holds `mine.dat`, `friend.dat` and `new.dat`, what the engine's
    /// `tools/ie3_friends.py mine.dat --add friend.dat --place 11 -o new.dat` made.
    #[test]
    fn same_save_as_the_engine_tool() {
        let Ok(dir) = std::env::var("IE3_TEAM_SAVES") else { return };
        let read = |name: &str| std::fs::read(std::path::Path::new(&dir).join(name)).unwrap();
        let mut d = read("mine.dat");
        shared_team::add(&mut d, &shared_team::export(&read("friend.dat")).unwrap()).unwrap();
        let new = read("new.dat");
        let differs: Vec<String> = (0..d.len()).filter(|&i| d[i] != new[i]).map(|i| format!("{i:#x}")).collect();
        assert!(differs.is_empty(), "{differs:?}");
    }
}
