//! Text, capability marks and evolution thresholds of the cartridge's techniques.
//! The live match still decides whether a marked command is available.
use super::{u16_at, Move};
use crate::{editor, save_edit, saves::from_eu_text};
use serde::Serialize;
use std::collections::BTreeMap;

const TEXT_LINE: usize = 32;
const GROWTH_ROW: usize = 41;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stage {
    pub label: String,
    pub uses: u8,
    /// Added to the command's base power before the game's other calculations.
    pub power_bonus: u8,
}

/// The letter the game puts after a technique's name. IE1 and IE2 have no chain: a shot with the flag 4 is, like a tackle
/// with the flag 2, what their code lets a defender answer a shot with ("Météore géant" has a B there).
fn capability(kind: &str, flag: u8, ie3: bool) -> Option<&'static str> {
    match (kind, flag, ie3) {
        ("shoot", 1, _) => Some("long"),
        ("block", 2, _) | ("shoot", 4, _) => Some("block"),
        ("shoot", 8, true) => Some("chain"),
        _ => None,
    }
}

/// IE3 encodes each group as increasing use counts and bonuses, after the group byte.
/// 255 in the count marks the end. Reject malformed or duplicate groups instead of
/// inventing stages. The DS games' evolution tables have not been verified this way.
fn growth(table: &[u8]) -> BTreeMap<u8, Vec<Stage>> {
    if table.len() % GROWTH_ROW != 0 { return BTreeMap::new(); }
    let mut groups = BTreeMap::new();
    for row in table.chunks_exact(GROWTH_ROW) {
        let group = row[0];
        let (mark, initial, max) = match group {
            1..=3 => ("L", 2, 4),
            101..=103 => ("+", 1, 2),
            201..=203 => ("V", 2, 2),
            _ => continue,
        };
        let mut stages = Vec::new();
        let mut previous = 0;
        for pair in row[1..].chunks_exact(2) {
            let (uses, power_bonus) = (pair[0], pair[1]);
            if uses == 0 || uses == 255 { break; }
            if uses <= previous || power_bonus == 255 || stages.len() >= max {
                stages.clear();
                break;
            }
            previous = uses;
            stages.push(Stage { label: format!("{mark}{}", initial + stages.len()), uses, power_bonus });
        }
        if groups.insert(group, stages).is_some() { return BTreeMap::new(); }
    }
    groups
}

pub(super) fn fill(moves: &mut [Move], commands: &[u8], words: &[u8], evolution: &[u8], ie3: bool) {
    let size = if ie3 { save_edit::IE3_COMMAND_RECORD } else { 28 };
    let stages = if ie3 { growth(evolution) } else { BTreeMap::new() };
    for m in moves {
        let at = usize::from(m.id) * size;
        let Some(row) = commands.get(at..at + size) else { continue };
        m.capability = capability(&m.kind, row[if ie3 { 0x13 } else { 0x0f }], ie3);
        if ie3 && m.kind != "skill" { m.evolution = stages.get(&row[0x14]).cloned().unwrap_or_default(); }
        if let Some(line) = u16_at(row, if ie3 { 0x1a } else { 0x16 }) {
            let start = usize::from(line) * TEXT_LINE;
            if let Some(raw) = words.get(start..(start + if ie3 { 128 } else { 96 }).min(words.len())) {
                let text = if ie3 { from_eu_text(raw) } else { editor::decode(raw) };
                m.description = text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>().trim().to_owned();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(id: u16, kind: &str) -> Move {
        Move { id, name: "Synthetic move".into(), kind: kind.into(), element: "fire".into(), tp: 20, power: 50, players: 1,
            description: String::new(), capability: None, evolution: Vec::new() }
    }

    #[test]
    fn exact_capability_flags_differ_by_game() {
        assert_eq!(capability("shoot", 1, false), Some("long"));
        assert_eq!(capability("shoot", 4, false), Some("block"));
        assert_eq!(capability("shoot", 8, false), None);
        assert_eq!(capability("shoot", 4, true), Some("block"));
        assert_eq!(capability("shoot", 8, true), Some("chain"));
        assert_eq!(capability("block", 2, false), Some("block"));
        assert_eq!(capability("skill", 4, true), None);
        assert_eq!(capability("shoot", 2, false), None);
    }

    #[test]
    fn descriptions_and_growth_are_read_for_the_matching_move_only() {
        let mut words = vec![0; 128];
        words[32..43].copy_from_slice(b"Test\nwords!");
        let mut evolution = vec![255; 2 * GROWTH_ROW];
        evolution[..5].copy_from_slice(&[201, 6, 2, 21, 8]);
        evolution[GROWTH_ROW..GROWTH_ROW + 5].copy_from_slice(&[1, 5, 3, 10, 8]);
        let mut commands = vec![0; 3 * save_edit::IE3_COMMAND_RECORD];
        let row = &mut commands[save_edit::IE3_COMMAND_RECORD..][..save_edit::IE3_COMMAND_RECORD];
        row[0x13] = 8; row[0x14] = 201; row[0x1a] = 1;
        let mut moves = [sample(1, "shoot"), sample(2, "skill")];
        fill(&mut moves, &commands, &words, &evolution, true);
        assert_eq!(moves[0].description, "Test\nwords!");
        assert_eq!(moves[0].capability, Some("chain"));
        assert_eq!(moves[0].evolution, [Stage { label: "V2".into(), uses: 6, power_bonus: 2 }, Stage { label: "V3".into(), uses: 21, power_bonus: 8 }]);
        assert!(moves[1].description.is_empty() && moves[1].evolution.is_empty());
        evolution[3] = 4;
        assert!(growth(&evolution).get(&201).unwrap().is_empty());
        assert!(growth(&evolution[..evolution.len()-1]).is_empty());
        let mut ds = vec![0; 56]; ds[28 + 0x0f] = 4; ds[28 + 0x16] = 1;
        let mut ds_move = sample(1, "shoot");
        fill(std::slice::from_mut(&mut ds_move), &ds, &words, &evolution, false);
        assert_eq!(ds_move.description, "Test\nwords!");
        assert_eq!(ds_move.capability, Some("block"));
        assert!(ds_move.evolution.is_empty());
    }

    /// IE3 writes what each letter stands for at the end of its descriptions: they have to agree for every technique.
    /// IE_TEST_3DS=….3ds cargo test --lib real_ie3_letters -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_ie3_letters() {
        let path = std::env::var("IE_TEST_3DS").expect("real IE3 cartridge path");
        let world = crate::world::ie3::read(&mut crate::cartridge_3ds::RomFs3ds::open(std::path::Path::new(&path)).unwrap(), Some("fr")).unwrap();
        let (mut wrong, mut seen) = (vec![], BTreeMap::<&str, usize>::new());
        for m in world.techniques.iter().filter(|m| m.kind != "skill" && !m.description.is_empty()) {
            let said = [("Tir de loin", "long"), ("Tir en chaîne", "chain"), ("Bloc", "block")].iter().find(|w| m.description.contains(w.0)).map(|w| w.1);
            *seen.entry(said.unwrap_or("none")).or_default() += 1;
            if said != m.capability { wrong.push((m.id, &m.name, &m.description, m.capability)); }
        }
        println!("{seen:?}, {} wrong: {wrong:?}", wrong.len());
        // "Trampoline du tonnerre" is said to block, without the flag: the game gives it no letter.
        assert!(wrong.iter().all(|w| w.0 == 218));
    }
}
