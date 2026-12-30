//! An item's own description and equipment bonuses, from item.STR and i_detail.dat.
//! No generated or pre-extracted texts: the records are read from the cartridge's language.
use super::u16_at;
use crate::{editor, editor_3ds, save_edit, saves::from_eu_text};
use serde::Serialize;
use std::collections::BTreeMap;

const DESCRIPTION_LINE: usize = 32;
const BONUS_SIZE: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemDetail {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// FP, TP, kick, body, control, guard, speed, stamina and guts; signed, as the game applies them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bonuses: Option<[i16; 9]>,
}

fn description(line: u16, text: &[u8], ie3: bool) -> String {
    let at = usize::from(line) * DESCRIPTION_LINE;
    let Some(raw) = text.get(at..(at + if ie3 { 256 } else { 128 }).min(text.len())) else { return String::new() };
    let value = if ie3 { from_eu_text(raw) } else { editor::decode(raw) };
    value.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>().trim().to_owned()
}

fn bonuses(effect: u16, table: &[u8]) -> Option<[i16; 9]> {
    if effect >> 14 != 1 { return None; }
    let at = usize::from(effect & 0x3ff) * BONUS_SIZE;
    let raw = table.get(at..at + BONUS_SIZE)?;
    let mut out = [0i16; 9];
    out[0] = u16_at(raw, 0)? as i16;
    out[1] = u16_at(raw, 2)? as i16;
    for (i, offset) in [4, 5, 7, 6, 8, 10, 9].into_iter().enumerate() {
        out[i + 2] = i16::from(raw[offset] as i8);
    }
    Some(out)
}

/// Only the items already named in the wiki are exposed. A missing description or
/// equipment row is left absent, rather than replaced by the one of another item.
pub(super) fn details(items: &[editor::Item], table: &[u8], words: &[u8], effects: &[u8], ie3: bool) -> BTreeMap<u16, ItemDetail> {
    let size = if ie3 { save_edit::IE3_ITEM_RECORD } else { editor::ITEM };
    items.iter().filter_map(|item| {
        let start = usize::from(item.id) * size;
        let rec = table.get(start..start + size)?;
        // The IE3 record's last two bytes are swapped and hidden, like its name and price.
        let line = if ie3 {
            u16::from_le_bytes([editor_3ds::stat_byte(rec[43]), editor_3ds::stat_byte(rec[42])])
        } else { u16_at(rec, 0x2e)? };
        let description = description(line, words, ie3);
        let bonuses = bonuses(item.value, effects);
        if description.is_empty() && bonuses.is_none() { return None; }
        Some((item.id, ItemDetail { description, bonuses }))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn item(id: u16, value: u16) -> editor::Item {
        editor::Item { id, name: "Synthetic item".into(), kind: "boots".into(), value, price: 20 }
    }

    #[test]
    fn descriptions_and_signed_equipment_bonuses_from_their_own_records() {
        let mut words = vec![0; 128];
        words[32..43].copy_from_slice(b"Test\nwords!");
        let mut effects = vec![0; 48];
        effects[16..20].copy_from_slice(&[0xFE, 0xFF, 3, 0]);
        effects[20..27].copy_from_slice(&[4, 5, 0xFA, 7, 8, 9, 10]);
        let items = [item(1, 0x4001), item(2, 0x4002), item(3, 20)];
        for ie3 in [false, true] {
            let size = if ie3 { save_edit::IE3_ITEM_RECORD } else { editor::ITEM };
            let mut table = vec![0; size * 4];
            for (id, line) in [(1usize, 1u16), (2, 2), (3, 900)] {
                let row = &mut table[id * size..][..size];
                let [lo, hi] = line.to_le_bytes();
                if ie3 {
                    row[43] = editor_3ds::stat_raw(lo);
                    row[42] = editor_3ds::stat_raw(hi);
                } else {
                    row[46] = lo;
                    row[47] = hi;
                }
            }
            let out = details(&items, &table, &words, &effects, ie3);
            assert_eq!(out[&1].description, "Test\nwords!");
            assert_eq!(out[&1].bonuses, Some([-2, 3, 4, 5, 7, -6, 8, 10, 9]));
            assert_eq!(out[&2].description, "");
            assert_eq!(out[&2].bonuses, Some([0; 9]));
            assert!(!out.contains_key(&3));
            assert!(details(&items, &table, &[], &[], ie3).is_empty());
        }
    }
}
