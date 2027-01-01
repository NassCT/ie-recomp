//! The native item icons of IE1, IE2 and IE3. The item's row names a picture in the small
//! numbered `pic3d/<language>/io` pack (the 3DS uses the same DS sprite format). There is no
//! asset in the launcher: both the mapping and the pictures come from the player's cartridge.

use super::{u16_at, u32_at, unpacked};
use crate::{art, avatar, editor, editor_3ds, save_edit};
use serde::Serialize;
use std::collections::BTreeMap;

const MAX_ICONS: usize = 4096;
const MAX_SLOT: usize = 4096;
/// Each point is drawn this many times over: shown smaller, at any scale of the window, all the
/// points keep the same width.
const SCALE: usize = 8;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Artwork {
    /// Items sharing an image keep the same icon number. Only encoded pictures are listed.
    pub by_item: BTreeMap<u16, u16>,
    pub images: BTreeMap<u16, String>,
}

/// Unlike the variable-offset packs, the icon pack has fixed slots and eight-byte rows (number,
/// used bytes). The remaining bytes in a slot are padding, not the next picture.
fn icon_pack(header: &[u8], body: &[u8]) -> BTreeMap<u16, String> {
    let count = u16_at(header, 0x16).unwrap_or(0) as usize;
    let stride = u32_at(header, 0x1C).unwrap_or(0) as usize;
    if !header.starts_with(b"PackNum") || u16_at(header, 0x12) != Some(2)
        || count > MAX_ICONS || !(1..=MAX_SLOT).contains(&stride) {
        return BTreeMap::new();
    }
    let Some(rows) = header.get(0x30..).and_then(|b| b.get(..count * 8)) else { return BTreeMap::new() };
    rows.chunks_exact(8).enumerate().filter_map(|(i, row)| {
        let id = u16::try_from(u32_at(row, 0)?).ok()?;
        let size = u32_at(row, 4)? as usize;
        if id == 0 || size == 0 || size > stride { return None; }
        let start = i.checked_mul(stride)?;
        let stored = body.get(start..start.checked_add(size)?)?;
        let png = picture(&unpacked(stored.to_vec()))?;
        Some((id, avatar::data_url(png)))
    }).collect()
}

/// A PAC: linear 4-bit pixels, 16 BGR555 colours, sprite dimensions. The first palette
/// index is transparent; the hardware sprite is not laid out as an 8x8 background tile map.
fn picture(d: &[u8]) -> Option<Vec<u8>> {
    if u32_at(d, 0)? != 3 { return None; }
    let section = |i: usize| {
        let at = u32_at(d, 4 + 8 * i)? as usize;
        let size = u32_at(d, 8 + 8 * i)? as usize;
        d.get(at..at.checked_add(size)?)
    };
    let (tex, pal, info) = (section(0)?, section(1)?, section(2)?);
    let (w, h) = (8usize.checked_shl(*info.get(2)? as u32)?, 8usize.checked_shl(*info.get(3)? as u32)?);
    if w == 0 || h == 0 || w > 64 || h > 64 || info.get(4) != Some(&3)
        || !(2..=64).contains(&pal.len()) || pal.len() % 2 != 0 || tex.len().checked_mul(2)? != w.checked_mul(h)? { return None; }
    let mut rgba = Vec::with_capacity(w * h * 4);
    for &byte in tex {
        for colour in [byte & 15, byte >> 4] {
            let rgb = super::nitro::colour(u16_at(pal, colour as usize * 2)?);
            rgba.extend(rgb);
            rgba.push(if colour == 0 { 0 } else { 255 });
        }
    }
    art::png(w, h, &rgba, 4, SCALE).ok()
}

pub(super) fn artwork(table: &[u8], header: &[u8], body: &[u8], ie3: bool) -> Option<Artwork> {
    let images = icon_pack(header, body);
    if images.is_empty() { return None; }
    let size = if ie3 { save_edit::IE3_ITEM_RECORD } else { editor::ITEM };
    let by_item = table.chunks_exact(size).take(u16::MAX as usize).enumerate().filter_map(|(id, r)| {
        // DS stores the image index at 0x26; the shuffled IE3 item record stores the same
        // little-endian value at 39 and 28, obfuscated with the other item fields.
        let icon = if ie3 {
            u16::from_le_bytes([editor_3ds::stat_byte(r[39]), editor_3ds::stat_byte(r[28])])
        } else { u16_at(r, 0x26)? };
        images.contains_key(&icon).then_some((id as u16, icon))
    }).collect();
    Some(Artwork { by_item, images })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn put(d: &mut [u8], at: usize, n: u32) { d[at..at + 4].copy_from_slice(&n.to_le_bytes()); }

    /// An artificial 8x8 sprite, not a game image.
    fn sprite() -> Vec<u8> {
        let mut d = vec![0; 108];
        for (i, n) in [3, 32, 32, 64, 32, 96, 12].into_iter().enumerate() { put(&mut d, i * 4, n); }
        d[32] = 0x10; // first point transparent, second red
        d[66] = 31;
        d[100] = 3;
        d
    }
    #[test]
    fn fixed_slots_and_shuffled_item_ids() {
        let mut h = vec![0; 64];
        h[..7].copy_from_slice(b"PackNum");
        h[0x12] = 2; h[0x16] = 2; put(&mut h, 0x1C, 128);
        for (i, id) in [9u32, 10].into_iter().enumerate() {
            put(&mut h, 48 + i * 8, id); put(&mut h, 52 + i * 8, 108);
        }
        let mut body = vec![0; 256];
        body[..108].copy_from_slice(&sprite());
        body[128..236].copy_from_slice(&sprite());
        let pic = picture(&sprite()).unwrap();
        let decoder = png::Decoder::new(&pic[..]);
        let mut reader = decoder.read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut pixels).unwrap();
        assert_eq!(&pixels[..4 * SCALE], &[0; 4 * SCALE]);
        assert_eq!(&pixels[4 * SCALE..8 * SCALE], &[255, 0, 0, 255].repeat(SCALE));
        // Some 3DS sprites omit unused palette entries or carry a little padding.
        let mut short = sprite();
        put(&mut short, 16, 4);
        assert!(picture(&short).is_some());
        short[32] = 0x20; // a reference outside that palette
        assert!(picture(&short).is_none());
        let mut ds = vec![0; 2 * editor::ITEM]; ds[editor::ITEM + 0x26] = 10;
        let a = artwork(&ds, &h, &body, false).unwrap();
        assert_eq!(a.by_item, BTreeMap::from([(1, 10)])); assert_eq!(a.images.len(), 2);
        let mut ctr = vec![0xAD; 2 * save_edit::IE3_ITEM_RECORD];
        ctr[save_edit::IE3_ITEM_RECORD + 39] = editor_3ds::stat_raw(9);
        assert_eq!(artwork(&ctr, &h, &body, true).unwrap().by_item, BTreeMap::from([(1, 9)]));
        put(&mut h, 60, 129);
        assert_eq!(icon_pack(&h, &body).len(), 1);
        assert!(artwork(&ds, &h[..30], &body, false).is_none());
    }
}
