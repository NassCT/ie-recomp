//! The launcher's illustrations, read from the player's own cartridge (roadmap 2.3.e-4): nothing
//! of the game ships with the launcher. The pictures are the ending stills of the game
//! (`data_iz/pic2d/ending/fr/eduNN.pac_`, the top screen), written as `art/aNN.png` in the local
//! folder at their size (256 × 192; the interface enlarges them smoothly). The interface shows a neutral gradient until
//! they are there (src/lib/art.tsx).
//!
//! Formats (the engine's `tools/ntr/image.py`, `tools/ntr/lz10.py`): the cartridge's file system
//! (FNT at 0x40, FAT at 0x48), LZ10 compression, and the game's 2D picture: u32 count, then
//! (offset, size) of each section: palette (BGR555), map (u16 per 8 × 8 cell: tile, h/v flip in
//! bits 10/11, palette bank in 12-15) and tiles (4 bpp, 8 bpp when the palette has more than 128
//! colours). The stills are 32 cells wide.

use crate::error::fail;
use std::path::{Path, PathBuf};

/// The stills: `aNN` comes from `eduNN.pac_`.
pub const COUNT: usize = 26;
const DIR: &str = "data_iz/pic2d/ending/fr";
const SCALE: usize = 1;

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    d.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]))
}
fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// The bytes of a file of the cartridge, by its path (`a/b/c.ext`).
pub fn rom_file<'a>(rom: &'a [u8], path: &str) -> Option<&'a [u8]> {
    let (fnt, fat) = (u32_at(rom, 0x40)?, u32_at(rom, 0x48)?);
    let mut dir = 0usize; // directory id - 0xF000
    let parts: Vec<&str> = path.split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        let sub = fnt + u32_at(rom, fnt + dir * 8)?;
        let mut id = u16_at(rom, fnt + dir * 8 + 4)? as usize;
        let mut at = sub;
        let mut found = None;
        loop {
            let len = *rom.get(at)? as usize;
            if len == 0 {
                break;
            }
            let (n, is_dir) = (len & 0x7F, len & 0x80 != 0);
            let name = rom.get(at + 1..at + 1 + n)?;
            at += 1 + n;
            if is_dir {
                let child = u16_at(rom, at)? as usize;
                at += 2;
                if !last && name.eq_ignore_ascii_case(part.as_bytes()) {
                    found = Some(child - 0xF000);
                    break;
                }
            } else {
                if last && name.eq_ignore_ascii_case(part.as_bytes()) {
                    let (start, end) = (u32_at(rom, fat + id * 8)?, u32_at(rom, fat + id * 8 + 4)?);
                    return rom.get(start..end);
                }
                id += 1;
            }
        }
        dir = found?;
    }
    None
}

/// LZ10 (0x10, u24 size, then flags MSB first: 1 = (length - 3, distance - 1) on 2 bytes).
pub fn lz10(d: &[u8]) -> Option<Vec<u8>> {
    if d.first() != Some(&0x10) {
        return None;
    }
    let size = u32_at(d, 0)? >> 8;
    let mut out = Vec::with_capacity(size);
    let mut at = 4;
    while out.len() < size {
        let flags = *d.get(at)?;
        at += 1;
        for bit in 0..8 {
            if out.len() >= size {
                break;
            }
            if flags & (0x80 >> bit) == 0 {
                out.push(*d.get(at)?);
                at += 1;
            } else {
                let (a, b) = (*d.get(at)? as usize, *d.get(at + 1)? as usize);
                at += 2;
                let (len, dist) = ((a >> 4) + 3, ((a & 0xF) << 8 | b) + 1);
                let from = out.len().checked_sub(dist)?;
                for k in 0..len {
                    let c = out[from + k];
                    out.push(c);
                }
            }
        }
    }
    out.truncate(size);
    Some(out)
}

/// RGB pixels (width, height, rows of RGB bytes) of a 2D picture `cols` cells wide.
pub fn picture(pac: &[u8], cols: usize) -> Option<(usize, usize, Vec<u8>)> {
    let n = u32_at(pac, 0)?;
    if !(3..=8).contains(&n) {
        return None;
    }
    let section = |i: usize| -> Option<&[u8]> { pac.get(u32_at(pac, 4 + 8 * i)?..)?.get(..u32_at(pac, 8 + 8 * i)?) };
    let (pal, map, tiles) = (section(0)?, section(1)?, section(2)?);
    let colours: Vec<[u8; 3]> = pal
        .chunks_exact(2)
        .map(|c| {
            let v = u16::from_le_bytes([c[0], c[1]]) as u32;
            [((v & 31) * 255 / 31) as u8, ((v >> 5 & 31) * 255 / 31) as u8, ((v >> 10 & 31) * 255 / 31) as u8]
        })
        .collect();
    let bpp = if pal.len() > 0x100 { 8 } else { 4 };
    let cells = map.len() / 2;
    let rows = cells.div_ceil(cols);
    let (w, h) = (cols * 8, rows * 8);
    let mut rgb = vec![0u8; w * h * 3];
    for i in 0..cells {
        let e = u16_at(map, i * 2)? as usize;
        let (t, hf, vf, bank) = (e & 0x3FF, e >> 10 & 1 == 1, e >> 11 & 1 == 1, e >> 12);
        let size = 8 * bpp;
        let Some(tb) = tiles.get(t * size..t * size + size) else { continue };
        for y in 0..8 {
            for x in 0..8 {
                let (sx, sy) = (if hf { 7 - x } else { x }, if vf { 7 - y } else { y });
                let c = if bpp == 8 { tb[sy * 8 + sx] as usize } else { bank * 16 + (tb[sy * 4 + sx / 2] >> (4 * (sx & 1)) & 15) as usize };
                let px = colours.get(c).copied().unwrap_or([0, 0, 0]);
                let (ox, oy) = (i % cols * 8 + x, i / cols * 8 + y);
                rgb[(oy * w + ox) * 3..][..3].copy_from_slice(&px);
            }
        }
    }
    Some((w, h, rgb))
}

/// PNG of RGB pixels, each one `scale` × `scale`.
fn png(w: usize, h: usize, rgb: &[u8], scale: usize) -> Result<Vec<u8>, String> {
    let mut big = Vec::with_capacity(w * h * 3 * scale * scale);
    for y in 0..h {
        let mut row = Vec::with_capacity(w * 3 * scale);
        for x in 0..w {
            for _ in 0..scale {
                row.extend_from_slice(&rgb[(y * w + x) * 3..][..3]);
            }
        }
        for _ in 0..scale {
            big.extend_from_slice(&row);
        }
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, (w * scale) as u32, (h * scale) as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&big).map_err(|e| e.to_string())?;
    drop(writer);
    Ok(out)
}

/// Writes `aNN.png` for each still into `dir` (a half-written folder is never left: the pictures
/// go to `dir.new`, then take its place). Returns how many were written.
pub fn extract(rom: &[u8], dir: &Path) -> Result<usize, String> {
    let tmp = dir.with_extension("new");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| String::from(fail("fs.createFailed").with("path", tmp.display()).detail(e)))?;
    let mut count = 0;
    for n in 0..COUNT {
        let Some(file) = rom_file(rom, &format!("{DIR}/edu{n:02}.pac_")) else { continue };
        let pac = lz10(file).unwrap_or_else(|| file.to_vec());
        let Some((w, h, rgb)) = picture(&pac, 32) else { continue };
        let path = tmp.join(format!("a{n:02}.png"));
        std::fs::write(&path, png(w, h, &rgb, SCALE)?).map_err(|e| String::from(fail("fs.writeFailed").with("path", path.display()).detail(e)))?;
        count += 1;
    }
    let _ = std::fs::remove_dir_all(dir);
    std::fs::rename(&tmp, dir).map_err(|e| String::from(fail("fs.writeFailed").with("path", dir.display()).detail(e)))?;
    Ok(count)
}

/// The folder of the illustrations, if they are there.
pub fn ready(dir: &Path) -> Option<PathBuf> {
    dir.join("a00.png").is_file().then(|| dir.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lz10_round() {
        // "abcabcabc": 3 literals, then (length 6, distance 3).
        let d = [0x10, 9, 0, 0, 0b0001_0000, b'a', b'b', b'c', 0x30, 0x02];
        assert_eq!(lz10(&d).unwrap(), b"abcabcabc");
        assert!(lz10(b"xyz").is_none());
    }

    #[test]
    fn small_picture() {
        // 1 cell, 4 bpp: palette of 2 colours, map (tile 0, bank 0, h flip), one tile.
        let pal = [0x00, 0x00, 0x1F, 0x00]; // black, red
        let map = 0x0400u16.to_le_bytes(); // tile 0, h flip
        let mut tile = [0u8; 32];
        tile[0] = 0x01; // x = 0 of row 0: colour 1
        let mut pac = vec![0u8; 0x20];
        pac[0..4].copy_from_slice(&3u32.to_le_bytes());
        for (i, (o, s)) in [(0x20, 4), (0x40, 2), (0x60, 32)].iter().enumerate() {
            pac[4 + 8 * i..8 + 8 * i].copy_from_slice(&(*o as u32).to_le_bytes());
            pac[8 + 8 * i..12 + 8 * i].copy_from_slice(&(*s as u32).to_le_bytes());
        }
        pac.resize(0x80, 0);
        pac[0x20..0x24].copy_from_slice(&pal);
        pac[0x40..0x42].copy_from_slice(&map);
        pac[0x60..0x80].copy_from_slice(&tile);
        let (w, h, rgb) = picture(&pac, 1).unwrap();
        assert_eq!((w, h), (8, 8));
        assert_eq!(&rgb[7 * 3..8 * 3], &[255, 0, 0]); // flipped: x = 7
        assert_eq!(&rgb[0..3], &[0, 0, 0]);
    }

    /// With a real cartridge: IE_TEST_ROM=…/ie2.nds cargo test --lib art -- --ignored
    #[test]
    #[ignore]
    fn real_cartridge() {
        let rom = std::fs::read(std::env::var("IE_TEST_ROM").unwrap()).unwrap();
        let dir = std::env::temp_dir().join(format!("ie-art-{}", std::process::id()));
        assert_eq!(extract(&rom, &dir).unwrap(), COUNT);
        let img = std::fs::read(dir.join("a05.png")).unwrap();
        assert_eq!(&img[1..4], b"PNG");
        if let Ok(keep) = std::env::var("IE_TEST_ART_OUT") {
            let _ = std::fs::remove_dir_all(&keep);
            std::fs::rename(&dir, keep).unwrap();
        } else {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
