//! The player's own profile from unitbase.STR, addressed by the unitbase.dat
//! row. A live UID is verified against unitno.dat before using the row's pointer.
use super::u16_at;
use crate::{editor, save_edit, saves::from_eu_text};

pub(super) fn profile(id: u16, expected_uid: u16, units: &[u8], uids: &[u8], words: &[u8], ie3: bool) -> String {
    let line = usize::from(id);
    if expected_uid == 0 || u16_at(uids, line * 2) != Some(expected_uid) { return String::new(); }
    let record = if ie3 { save_edit::IE3_UNIT_RECORD } else { editor::UNIT };
    let stride = if ie3 { 256 } else { 128 };
    let Some(row) = units.get(line * record..(line + 1) * record) else { return String::new() };
    let Some(index) = u16_at(row, record - 2) else { return String::new() };
    let at = usize::from(index) * stride;
    let Some(raw) = words.get(at..at + stride) else { return String::new() };
    let value = if ie3 { from_eu_text(raw) } else { editor::decode(raw) };
    value.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect::<String>().trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_uses_the_matching_uid_and_the_right_record_size() {
        for ie3 in [false, true] {
            let size = if ie3 { save_edit::IE3_UNIT_RECORD } else { editor::UNIT };
            let stride = if ie3 { 256 } else { 128 };
            let mut units = vec![0; 2 * size];
            units[2 * size - 2] = 2;
            let ids = [8, 0, 7, 0];
            let mut words = vec![0; 3 * stride];
            words[2 * stride..2 * stride + 11].copy_from_slice(b"Test\nplayer");
            assert_eq!(profile(1, 7, &units, &ids, &words, ie3), "Test\nplayer");
            assert!(profile(1, 8, &units, &ids, &words, ie3).is_empty());
            assert!(profile(1, 7, &units[..size], &ids, &words, ie3).is_empty());
            assert!(profile(1, 7, &units, &ids, &words[..words.len()-1], ie3).is_empty());
        }
    }
}
