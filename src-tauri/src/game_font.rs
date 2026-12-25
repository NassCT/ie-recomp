//! The game's own lettering, for the launcher's Arcade look (Settings › Launcher › Theme). Nothing of the
//! game ships with the launcher: the font is read from the player's cartridge (`data_iz/font/*.NFTR`, the DS's
//! bitmap font format; the engine's `tools/ntr/font.py`) and given to the page as a TrueType font, each lit
//! pixel drawn as a square. Without a DS cartridge of Europe, the launcher keeps its own fonts.

use crate::nds::NdsFile;
use std::collections::BTreeMap;
use std::io::{Read, Seek};

/// Units of the font per pixel of the game's.
const PX: i32 = 100;
/// Pixels in the font's size: `font-size: 12px` shows the game's pixels one for one.
const EM: i32 = 12;
/// How much further a lit run goes, to the right and up, in the thin lettering: at the sizes of a page its lines, a
/// twelfth of the letter, would be too light to read.
const HEAVIER: (i32, i32) = (35, 15);
/// More than any font of the games has.
const MAX_GLYPHS: usize = 8192;
/// And more blocks: a broken file may name thousands, each over the same letters.
const MAX_BLOCKS: usize = 256;
const MAX_CELL: usize = 32;

/// The European cartridges' own order of the accented letters, from code 161 (`\0`: unused).
const EUROPE: &str = "ÙÚÛÜ¿ÍÏÐÑÒÓÔÕÖØ\0àáâãäœæçèéêëìíîïðñòóôõö„ùúûüý€ÿÀÁÂÃÄŒÆÇÈÉÊËÌÎÝ¡";

/// The letter of a code of the game's text; none for the codes only the game uses.
fn letter(code: u16) -> Option<char> {
    match code {
        0x20..=0x7E => char::from_u32(code as u32),
        161..=223 => EUROPE.chars().nth(code as usize - 161).filter(|c| *c != '\0'),
        _ => None,
    }
}

struct Glyph {
    advance: i32,
    /// Lit runs of a row: left, right (excluded), top above the baseline; in pixels.
    runs: Vec<(i32, i32, i32)>,
}

fn u16_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize)
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// The letters of an NFTR font. `None` when the file is not one, or is cut.
fn read(d: &[u8]) -> Option<BTreeMap<char, Glyph>> {
    if d.get(..4)? != b"RTFN" {
        return None;
    }
    let finf = u16_at(d, 0x0C)?;
    if d.get(finf..finf + 4)? != b"FNIF" {
        return None;
    }
    let (cglp, mut cwdh, mut cmap) = (u32_at(d, finf + 16)?, u32_at(d, finf + 20)?, u32_at(d, finf + 24)?);
    let (w, h) = (*d.get(cglp)? as usize, *d.get(cglp + 1)? as usize);
    let (size, baseline, depth) = (u16_at(d, cglp + 2)?, *d.get(cglp + 4)? as i32, *d.get(cglp + 6)? as usize);
    if !(1..=8).contains(&depth) || w > MAX_CELL || h > MAX_CELL || size != (w * h * depth).div_ceil(8) {
        return None;
    }

    // Each block names the next one, further in the file: one that does not is not followed.
    let mut widths = BTreeMap::new();
    for _ in 0..MAX_BLOCKS {
        if cwdh == 0 {
            break;
        }
        let (first, last, next) = (u16_at(d, cwdh)?, u16_at(d, cwdh + 2)?, u32_at(d, cwdh + 4)?);
        for g in first..=last.min(first + MAX_GLYPHS) {
            let at = cwdh + 8 + 3 * (g - first);
            let m = d.get(at..at + 3)?;
            widths.insert(g, (m[0] as i8 as i32, m[2] as i32));
        }
        cwdh = if next > cwdh { next } else { 0 };
    }
    // Only the codes that are letters are kept.
    let mut codes: BTreeMap<char, usize> = BTreeMap::new();
    let mut keep = |code: usize, g: usize| {
        if let Some(c) = letter(code as u16) {
            codes.entry(c).or_insert(g);
        }
    };
    for _ in 0..MAX_BLOCKS {
        if cmap == 0 {
            break;
        }
        let (first, last, kind, next) = (u16_at(d, cmap)?, u16_at(d, cmap + 2)?, u16_at(d, cmap + 4)?, u32_at(d, cmap + 8)?);
        let data = cmap + 12;
        match kind {
            0 => {
                let base = u16_at(d, data)?;
                (first..=last).for_each(|c| keep(c, base + c - first));
            }
            1 => {
                for c in first..=last {
                    keep(c, u16_at(d, data + 2 * (c - first))?);
                }
            }
            2 => {
                for k in 0..u16_at(d, data)? {
                    keep(u16_at(d, data + 2 + 4 * k)?, u16_at(d, data + 4 + 4 * k)?);
                }
            }
            _ => return None,
        }
        cmap = if next > cmap { next } else { 0 };
    }

    let mut out = BTreeMap::new();
    for (c, g) in codes {
        let Some(&(left, advance)) = widths.get(&g) else { continue };
        let at = cglp + 8 + g * size;
        let bits = d.get(at..at + size)?;
        let lit = |x: usize, y: usize| {
            (0..depth).any(|b| {
                let bit = (y * w + x) * depth + b;
                bits[bit / 8] >> (7 - bit % 8) & 1 == 1
            })
        };
        let mut runs = Vec::new();
        for y in 0..h {
            let mut x = 0;
            while x < w {
                let start = x;
                while x < w && lit(x, y) {
                    x += 1;
                }
                if x > start {
                    runs.push((start as i32 + left, x as i32 + left, baseline - y as i32));
                }
                x += 1;
            }
        }
        out.insert(c, Glyph { advance, runs });
    }
    (!out.is_empty()).then_some(out)
}

struct Table(Vec<u8>);
impl Table {
    fn u16(&mut self, v: i32) -> &mut Self {
        self.0.extend((v as u16).to_be_bytes());
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn all(values: &[i32]) -> Self {
        let mut t = Table(Vec::new());
        values.iter().for_each(|v| {
            t.u16(*v);
        });
        t
    }
}

fn checksum(d: &[u8]) -> u32 {
    d.chunks(4).fold(0u32, |sum, c| {
        let mut word = [0; 4];
        word[..c.len()].copy_from_slice(c);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// A TrueType font of these letters (glyph 0, for a missing one, is empty: the page takes it from its next font).
fn truetype(letters: &BTreeMap<char, Glyph>, (wider, taller): (i32, i32)) -> Vec<u8> {
    let empty = Glyph { advance: EM / 2, runs: Vec::new() };
    let glyphs: Vec<&Glyph> = std::iter::once(&empty).chain(letters.values()).collect();
    let (ascent, descent) = (11 * PX, -3 * PX);

    let (mut glyf, mut loca, mut hmtx) = (Table(Vec::new()), Table(Vec::new()), Table(Vec::new()));
    let (mut most, mut widest) = (0, 0);
    let mut bounds = (0, 0, 0, 0);
    for g in &glyphs {
        loca.u32(glyf.0.len() as u32);
        let x0 = g.runs.iter().map(|r| r.0).min().unwrap_or(0) * PX;
        let x1 = g.runs.iter().map(|r| r.1 * PX + wider).max().unwrap_or(0);
        let y1 = g.runs.iter().map(|r| r.2 * PX + taller).max().unwrap_or(0);
        let y0 = g.runs.iter().map(|r| r.2 - 1).min().unwrap_or(0) * PX;
        hmtx.u16(g.advance * PX).u16(x0);
        widest = widest.max(g.advance * PX);
        if g.runs.is_empty() {
            continue;
        }
        most = most.max(g.runs.len());
        bounds = (bounds.0.min(x0), bounds.1.min(y0), bounds.2.max(x1), bounds.3.max(y1));
        glyf.u16(g.runs.len() as i32).u16(x0).u16(y0).u16(x1).u16(y1);
        for k in 0..g.runs.len() as i32 {
            glyf.u16(4 * k + 3);
        }
        glyf.u16(0);
        // Every point on the curve, its place in two bytes.
        glyf.0.extend(std::iter::repeat_n(1u8, 4 * g.runs.len()));
        let points = || g.runs.iter().flat_map(|&(l, r, t)| {
            let (left, right, top, foot) = (l * PX, r * PX + wider, t * PX + taller, (t - 1) * PX);
            [(left, foot), (left, top), (right, top), (right, foot)]
        });
        let mut last = 0;
        for (x, _) in points() {
            glyf.u16(x - last);
            last = x;
        }
        last = 0;
        for (_, y) in points() {
            glyf.u16(y - last);
            last = y;
        }
        while glyf.0.len() % 4 != 0 {
            glyf.0.push(0);
        }
    }
    loca.u32(glyf.0.len() as u32);

    // cmap, format 4: a segment per letter, then the closing one.
    let codes: Vec<i32> = letters.keys().map(|c| *c as i32).collect();
    let n = codes.len() as i32 + 1;
    let log = 31 - (n as u32).leading_zeros() as i32;
    let search = 2 << log;
    let mut cmap = Table::all(&[0, 1, 3, 1, 0, 12, 4, 16 + 8 * n, 0, 2 * n, search, log, 2 * n - search]);
    codes.iter().chain([&0xFFFF]).for_each(|c| {
        cmap.u16(*c);
    });
    cmap.u16(0);
    codes.iter().chain([&0xFFFF]).for_each(|c| {
        cmap.u16(*c);
    });
    codes.iter().enumerate().for_each(|(k, c)| {
        cmap.u16(k as i32 + 1 - c);
    });
    cmap.u16(1);
    (0..n).for_each(|_| {
        cmap.u16(0);
    });

    let mut head = Table(Vec::new());
    head.u32(0x0001_0000).u32(0x0001_0000).u32(0).u32(0x5F0F_3CF5).u16(0x000B).u16(EM * PX).u32(0).u32(0).u32(0).u32(0);
    head.u16(bounds.0).u16(bounds.1).u16(bounds.2).u16(bounds.3).u16(0).u16(EM).u16(2).u16(1).u16(0);
    let mut hhea = Table::all(&[1, 0, ascent, descent, 0, widest, 0, 0, bounds.2, 1, 0, 0, 0, 0, 0, 0, 0]);
    hhea.u16(glyphs.len() as i32);
    let maxp = Table::all(&[1, 0, glyphs.len() as i32, 4 * most as i32, most as i32, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
    let mut os2 = Table::all(&[4, EM * PX / 2, 400, 5, 0, 600, 600, 0, 0, 600, 600, 0, 0, PX, 3 * PX, 0]);
    os2.0.extend([0; 10 + 16 + 4]);
    os2.u16(0x40).u16(codes[0]).u16(*codes.last().unwrap()).u16(ascent).u16(descent).u16(0).u16(ascent).u16(-descent);
    os2.u32(1).u32(0).u16(5 * PX).u16(7 * PX).u16(0).u16(32).u16(0);
    let names = [(1, "IE Recomp Game"), (2, "Regular"), (4, "IE Recomp Game"), (6, "IERecompGame")];
    let (mut name, mut text) = (Table::all(&[0, names.len() as i32, 6 + 12 * names.len() as i32]), Table(Vec::new()));
    for (id, s) in names {
        name.u16(3).u16(1).u16(0x409).u16(id).u16(2 * s.len() as i32).u16(text.0.len() as i32);
        s.encode_utf16().for_each(|c| {
            text.u16(c as i32);
        });
    }
    name.0.extend(text.0);
    let mut post = Table(Vec::new());
    post.u32(0x0003_0000).u32(0).u16(-PX).u16(PX).u32(0).u32(0).u32(0).u32(0).u32(0);

    let tables = [
        (b"OS/2", os2), (b"cmap", cmap), (b"glyf", glyf), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx),
        (b"loca", loca), (b"maxp", maxp), (b"name", name), (b"post", post),
    ];
    let mut out = Table(Vec::new());
    out.u32(0x0001_0000).u16(tables.len() as i32).u16(128).u16(3).u16(16 * tables.len() as i32 - 128);
    let mut at = 12 + 16 * tables.len();
    let mut head_at = 0;
    for (tag, t) in &tables {
        if *tag == b"head" {
            head_at = at;
        }
        out.0.extend(*tag);
        out.u32(checksum(&t.0)).u32(at as u32).u32(t.0.len() as u32);
        at += t.0.len().next_multiple_of(4);
    }
    for (_, t) in tables {
        out.0.extend(t.0);
        while out.0.len() % 4 != 0 {
            out.0.push(0);
        }
    }
    let whole = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out.0));
    out.0[head_at + 8..head_at + 12].copy_from_slice(&whole.to_be_bytes());
    out.0
}

/// The font of a DS cartridge of Europe, as a TrueType file: its menus' letters, or the `bold` ones of its titles.
/// `None` when the cartridge has none that can be read.
pub fn from_cartridge<R: Read + Seek>(nds: &mut NdsFile<R>, bold: bool) -> Option<Vec<u8>> {
    let raw = nds.read_file(if bold { "data_iz/font/FONT12T.NFTR" } else { "data_iz/font/FONT12.NFTR" }).ok()??;
    let font = if raw.starts_with(b"RTFN") { raw } else { crate::art::lz10(&raw)? };
    read(&font).map(|letters| truetype(&letters, if bold { (0, 0) } else { HEAVIER }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A font of one 3 × 2 glyph, « A » and « é » both drawn with it.
    fn nftr() -> Vec<u8> {
        let mut d = b"RTFN\xff\xfe\x01\x01\0\0\0\0\x10\0\x03\0FNIF\x1c\0\0\0\0\x02\0\0\0\x03\x04\0".to_vec();
        for at in [0x34u32, 0x44, 0x58] {
            d.extend(at.to_le_bytes());
        }
        d.extend(b"PLGC\x14\0\0\0\x03\x02\x01\0\x02\x03\x01\0"); // 3 x 2, a byte each, baseline 2, 1 bit
        d.extend([0b1011_1100, 0, 0, 0]);
        d.resize(0x44, 0);
        d.extend([0, 0, 0, 0, 0, 0, 0, 0, 1, 3, 4, 0]); // left 1, width 3, advance 4
        d.resize(0x58, 0);
        d.extend([0, 0, 0xFF, 0xFF, 2, 0, 0, 0, 0, 0, 0, 0, 2, 0, b'A', 0, 0, 0, 186, 0, 0, 0]);
        d
    }

    #[test]
    fn letters_of_a_font() {
        let font = read(&nftr()).unwrap();
        assert_eq!(font.keys().collect::<String>(), "Aé");
        let a = &font[&'A'];
        assert_eq!((a.advance, a.runs.as_slice()), (4, &[(1, 2, 2), (3, 4, 2), (1, 4, 1)][..]));
        assert!(read(b"not a font").is_none());
        (0..nftr().len()).for_each(|n| {
            read(&nftr()[..n]); // a cut file never stops the launcher
        });
    }

    #[test]
    fn a_true_type_file() {
        let ttf = truetype(&read(&nftr()).unwrap(), HEAVIER);
        assert_eq!(&ttf[..4], [0, 1, 0, 0]);
        assert_eq!(checksum(&ttf), 0xB1B0_AFBA);
        let tables = u16::from_be_bytes([ttf[4], ttf[5]]) as usize;
        for t in ttf[12..12 + 16 * tables].chunks(16) {
            let at = u32::from_be_bytes(t[8..12].try_into().unwrap()) as usize;
            let len = u32::from_be_bytes(t[12..].try_into().unwrap()) as usize;
            assert!(at % 4 == 0 && at + len <= ttf.len());
        }
    }

    #[test]
    fn every_european_letter_has_its_code() {
        assert_eq!(EUROPE.chars().count(), 95 - 32);
        assert_eq!((letter(186), letter(216), letter(223), letter(176), letter(0x81)), (Some('é'), Some('È'), Some('¡'), None, None));
    }

    /// With a real cartridge: `IE_ROM=<file.nds> IE_FONT=<out.ttf> cargo test game_font -- --ignored`.
    #[test]
    #[ignore]
    fn of_a_real_cartridge() {
        let mut nds = NdsFile::open(std::path::Path::new(&std::env::var("IE_ROM").unwrap())).unwrap();
        for bold in [false, true] {
            let out = format!("{}{}", std::env::var("IE_FONT").unwrap(), if bold { ".bold.ttf" } else { ".ttf" });
            std::fs::write(out, from_cartridge(&mut nds, bold).unwrap()).unwrap();
        }
    }
}
