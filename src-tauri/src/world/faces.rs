//! The players' portraits, drawn from the player's own cartridge the way its menus draw them: the
//! shirt of their team (`data_iz/face2d/fab`, coloured by a palette of `ppu`), then the head (`fac`).
//! The three games keep the same files:
//! - the head: `head * 100` in `fac`, a 64 × 64 picture of 16 colours with its own palette;
//! - the shirt: a line of `wearset.dat` (12 bytes: two numbers of the picture, then the palette;
//!   0x0A: the goalkeeper has the next line), with the neck and the build of the player;
//! - the numbers of a player are in `unitbase.dat`: 0x44, 0x46, 0x54 in IE1 and IE2, 0x50, 0x52, 0x5C in IE3.
//!
//! The pictures are kept in memory as the cartridge has them (a few megabytes) and drawn when asked.

use super::figure::Body;
use super::{entries, u16_at, u32_at, unpacked, Entries};
use crate::art;
use crate::cartridge_3ds::{B123Index, RomFs3ds};
use crate::editor::{self, Tables};
use crate::editor_3ds;
use crate::nds::NdsFile;
use crate::save_edit::{ie3_lang_order, ie3_tree_order, read_b123_table, IE3_ITEM_RECORD};
use std::collections::HashMap;
use std::io::{Read, Seek};

const SIDE: usize = 64;
const COLOURS: usize = 32; // a palette: 16 colours of 2 bytes
const WEAR: usize = 12;
/// The kit of those who are in no team: the player's own team.
const OWN_KIT: u16 = 1;

/// What a portrait is made of.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Look {
    head: u32,
    neck: u32,
    build: u32,
    skin: usize,
    keeper: bool,
    kit: u16,
}

/// The numbered files of a pack, kept whole.
#[derive(Default)]
struct Files {
    index: Entries,
    body: Vec<u8>,
}

impl Files {
    fn get(&self, number: u32) -> Option<Vec<u8>> {
        let &(start, size) = self.index.get(&number)?;
        self.body.get(start..start.checked_add(size)?).map(|d| unpacked(d.to_vec()))
    }
}

/// The portraits of a cartridge.
pub struct Faces {
    looks: HashMap<u16, Look>,
    heads: Files,
    shirts: Files,
    /// The palettes of the shirts, by number.
    colours: HashMap<u32, usize>,
    palettes: Vec<u8>,
    wear: Vec<u8>,
    teams: HashMap<u16, Dress>,
}

/// What a team wears, for figure.rs: the first of its kits in `wearset.dat`, and the boots of its field
/// players and of its goalkeeper (lines of `shoesinfo.dat`).
#[derive(Clone, Copy)]
pub struct Dress {
    pub kit: u16,
    pub boots: [u8; 2],
}

/// Lays a picture over another one; its first colour is clear. False: it is not one.
fn lay(out: &mut [[u8; 4]], d: &[u8], palette: Option<&[u8]>) -> bool {
    let word = |at| u32_at(d, at).unwrap_or(0) as usize;
    let (own, tiles, size) = (word(4), word(0x14), word(0x18));
    if size != SIDE * SIDE / 2 {
        return false;
    }
    let slice = |at: usize, size: usize| d.get(at..at.checked_add(size)?);
    let (Some(palette), Some(tiles)) = (palette.or_else(|| slice(own, COLOURS)), slice(tiles, size)) else { return false };
    let light = |c: u16, shift: u16| ((c >> shift & 31) as u32 * 255 / 31) as u8;
    for i in 0..SIDE * SIDE {
        let v = tiles[i / 2] >> (4 * (i % 2)) & 15;
        let (x, y) = (i / 64 % 8 * 8 + i % 8, i / 512 * 8 + i / 8 % 8);
        if let Some(c) = u16_at(palette, v as usize * 2).filter(|_| v != 0) {
            out[y * SIDE + x] = [light(c, 0), light(c, 5), light(c, 10), 255];
        }
    }
    true
}

/// Twice the size, the steps of the slanted lines filled (EPX): the colours stay the drawing's own.
fn doubled(px: &[[u8; 4]], side: usize) -> Vec<[u8; 4]> {
    let mut out = vec![[0; 4]; px.len() * 4];
    for y in 0..side {
        for x in 0..side {
            let p = px[y * side + x];
            let at = |dx: isize, dy: isize| x.checked_add_signed(dx).zip(y.checked_add_signed(dy)).filter(|&(x, y)| x < side && y < side).map_or(p, |(x, y)| px[y * side + x]);
            let (up, right, left, down) = (at(0, -1), at(1, 0), at(-1, 0), at(0, 1));
            let pick = |a, b, c, d| if a == b && a != c && b != d { a } else { p };
            let to = 2 * y * 2 * side + 2 * x;
            out[to] = pick(left, up, down, right);
            out[to + 1] = pick(up, right, left, down);
            out[to + 2 * side] = pick(down, left, right, up);
            out[to + 2 * side + 1] = pick(right, down, up, left);
        }
    }
    out
}

/// The palettes of `ppu`, one after the other, by number.
fn colours_of(pkh: &[u8]) -> HashMap<u32, usize> {
    let numbers = pkh.get(0x30..).unwrap_or_default();
    numbers.chunks_exact(4).enumerate().take(u16_at(pkh, 0x16).unwrap_or(0) as usize).map(|(i, n)| (u32::from_le_bytes([n[0], n[1], n[2], n[3]]), i * COLOURS)).collect()
}

/// The kit of the first team each player is in.
fn kits<'a>(teams: impl Iterator<Item = (u16, &'a [[u16; 2]])>) -> HashMap<u16, u16> {
    let mut out = HashMap::new();
    for (kit, places) in teams {
        for &[uid, _] in places.iter().filter(|p| p[0] != 0) {
            out.entry(uid).or_insert(kit);
        }
    }
    out
}

impl Faces {
    fn new(looks: HashMap<u16, Look>, teams: HashMap<u16, Dress>, mut file: impl FnMut(&str) -> Option<Vec<u8>>) -> Option<Faces> {
        let mut pack = |name: &str| Some(Files { index: entries(&file(&format!("face2d/{name}.pkh"))?), body: file(&format!("face2d/{name}.pkb"))? });
        let (heads, shirts) = (pack("fac")?, pack("fab").unwrap_or_default());
        Some(Faces { looks, teams, heads, shirts, colours: colours_of(&file("face2d/ppu.pkh").unwrap_or_default()), palettes: file("face2d/ppu.pkb").unwrap_or_default(), wear: file("logic/wearset.dat").unwrap_or_default() })
    }

    /// The portraits of an IE1 or IE2 cartridge.
    pub fn ds<R: Read + Seek>(nds: &mut NdsFile<R>) -> Option<Faces> {
        let t = Tables::from_nds(nds)?;
        let teams = t.teams();
        let kits = kits(teams.iter().map(|t| (t.kit.unwrap_or(OWN_KIT), t.places.as_slice())));
        let looks = t.players().into_iter().rev().filter_map(|p| {
            let r = t.unit.get(p.id as usize * editor::UNIT..)?;
            Some((p.uid, Look { head: u16_at(r, 0x44)? as u32, build: *r.get(0x46)? as u32, skin: *r.get(0x47)? as usize, neck: *r.get(0x54)? as u32, keeper: p.position == "GK", kit: *kits.get(&p.uid).unwrap_or(&OWN_KIT) }))
        });
        // The boots an item is, in `item.dat` (0x2A).
        let boots = |item: u16| t.item.get(item as usize * editor::ITEM + 0x2A).copied().unwrap_or(0);
        let dress = teams.iter().map(|t| (t.id, Dress { kit: t.kit.unwrap_or(0), boots: t.equipment.map_or([0; 2], |e| [boots(e[0]), boots(e[1])]) })).collect();
        Faces::new(looks.collect(), dress, |path| nds.read_file(&format!("data_iz/{path}")).ok().flatten())
    }

    /// The portraits of an IE3 cartridge.
    pub fn ie3<R: Read + Seek>(romfs: &mut RomFs3ds<R>) -> Option<Faces> {
        let archive = B123Index::open(romfs).ok()??;
        let trees = ie3_tree_order(romfs.product_code());
        let mut table = |name: &str| trees.iter().flat_map(|tree| ie3_lang_order(None).into_iter().map(move |lang| editor_3ds::table_path(lang, tree, name))).find_map(|path| read_b123_table(&archive, romfs, &path));
        let (units, uids, teams) = (table("unitbase.dat")?, table("unitno.dat")?, table("team.pkb").unwrap_or_default());
        let items = table("item.dat").unwrap_or_default();
        // The boots an item is: the whole of IE3's `item.dat` is hidden the way the names are.
        let boots = |r: &[u8], at: usize| u16_at(r, at).and_then(|item| items.get(item as usize * IE3_ITEM_RECORD + 33)).map_or(0, |b| (b ^ 0xAD).rotate_left(6));
        let dress = teams.chunks_exact(editor_3ds::TEAM_RECORD).enumerate().map(|(i, r)| (i as u16, Dress { kit: editor_3ds::team_of(r, i as u16).kit, boots: [boots(r, 0x30), boots(r, 0x32)] })).collect();
        let teams: Vec<editor_3ds::Team> = teams.chunks_exact(editor_3ds::TEAM_RECORD).enumerate().map(|(i, r)| editor_3ds::team_of(r, i as u16)).collect();
        let kits = kits(teams.iter().map(|t| (t.kit, t.places.as_slice())));
        let looks: HashMap<u16, Look> = units
            .chunks_exact(crate::save_edit::IE3_UNIT_RECORD)
            .zip(uids.chunks_exact(2))
            .map(|(r, uid)| (r, u16::from_le_bytes([uid[0], uid[1]])))
            .filter(|&(_, uid)| uid != 0)
            .map(|(r, uid)| (uid, Look { head: u16_at(r, 0x50).unwrap_or(0) as u32, build: r[0x52] as u32, skin: r[0x53] as usize, neck: r[0x5C] as u32, keeper: r[0x5D] >> 5 == 1, kit: *kits.get(&uid).unwrap_or(&OWN_KIT) }))
            .collect();
        Faces::new(looks, dress, |path| trees.iter().find_map(|tree| read_b123_table(&archive, romfs, &format!("{tree}/data_iz/{path}"))))
    }

    /// The shirt's palette and its picture's number.
    fn shirt(&self, look: &Look) -> Option<(u32, u32)> {
        let line = |n: usize| self.wear.get(n * WEAR..(n + 1) * WEAR);
        let mut r = line(look.kit as usize)?;
        if r[10] != 0 && look.keeper {
            r = line(look.kit as usize + 1)?;
        }
        Some((r[0] as u32 * 1_000_000 + r[1] as u32 * 10_000 + look.neck * 100 + look.build, u16_at(r, 2)? as u32))
    }

    /// What the body of a player is made of, for figure.rs.
    pub fn body(&self, uid: u16) -> Option<Body> {
        self.looks.get(&uid).map(|l| Body { head: l.head, neck: l.neck, build: l.build, skin: l.skin })
    }

    pub fn team(&self, id: u16) -> Option<Dress> {
        self.teams.get(&id).copied()
    }

    /// The line of a kit in `wearset.dat`.
    pub fn wear(&self, kit: u16) -> Option<&[u8; WEAR]> {
        self.wear.get(kit as usize * WEAR..)?.first_chunk()
    }

    /// The portrait of a player, 256 × 256, as a PNG.
    pub fn picture(&self, uid: u16) -> Option<Vec<u8>> {
        let look = self.looks.get(&uid)?;
        let mut px = vec![[0; 4]; SIDE * SIDE];
        // A few shirts have no picture for the build of who wears them: the player's own team's then.
        let worn = [look.kit, OWN_KIT].into_iter().filter_map(|kit| self.shirt(&Look { kit, ..*look })).find_map(|(shirt, palette)| Some((self.shirts.get(shirt)?, palette)));
        if let Some((shirt, palette)) = worn {
            lay(&mut px, &shirt, self.colours.get(&palette).and_then(|&at| self.palettes.get(at..at + COLOURS)));
        }
        if !lay(&mut px, &self.heads.get(look.head * 100)?, None) {
            return None;
        }
        let large = doubled(&doubled(&px, SIDE), 2 * SIDE);
        art::png(4 * SIDE, 4 * SIDE, large.as_flattened(), 4, 1).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn colour(n: u8) -> [u8; 4] {
        [n, n, n, 255]
    }

    /// A picture whose every point is the colour `v`, but the first tile, clear.
    fn picture(v: u8, shade: u16) -> Vec<u8> {
        let mut d = vec![0u8; 0x24];
        for (at, n) in [(4, 0x24u32), (0x14, 0x44), (0x18, 2048)] {
            d[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        d.extend((0..16u16).flat_map(|i| if i == v as u16 { shade } else { 0 }.to_le_bytes()));
        d.extend([vec![0; 32], vec![v << 4 | v; 2016]].concat());
        d
    }

    #[test]
    fn a_head_over_a_shirt() {
        let mut px = vec![[0; 4]; SIDE * SIDE];
        let white = (0..16u16).flat_map(|_| 0x7FFFu16.to_le_bytes()).collect::<Vec<u8>>();
        assert!(lay(&mut px, &picture(3, 31), Some(&white)));
        assert_eq!((px[0], px[9]), ([0; 4], [255; 4]), "the shirt's colours are the team's");
        assert!(lay(&mut px, &picture(2, 31), None));
        assert_eq!(px[9], [255, 0, 0, 255]);
        assert!(!lay(&mut px, &picture(2, 31)[..900], None) && !lay(&mut px, &[], None));
    }

    #[test]
    fn a_step_is_filled() {
        let (a, b) = (colour(1), colour(2));
        // A corner of `b` in `a`: only the point of the corner that touches it on two sides changes.
        let out = doubled(&[a, b, b, b], 2);
        assert_eq!(out.len(), 16);
        assert_eq!([out[0], out[1], out[4], out[5]], [a, a, a, b]);
        assert_eq!([out[2], out[15]], [b, b]);
    }

    #[test]
    fn the_goalkeeper_has_the_next_shirt() {
        let mut wear = vec![0u8; 3 * WEAR];
        wear[WEAR..WEAR + 4].copy_from_slice(&[1, 2, 7, 0]);
        wear[WEAR + 10] = 1;
        wear[2 * WEAR..2 * WEAR + 4].copy_from_slice(&[1, 3, 8, 0]);
        let faces = Faces { looks: HashMap::new(), teams: HashMap::new(), heads: Files::default(), shirts: Files::default(), colours: HashMap::new(), palettes: vec![], wear };
        let look = Look { head: 1, neck: 4, build: 5, skin: 0, keeper: false, kit: 1 };
        assert_eq!(faces.shirt(&look), Some((1_020_405, 7)));
        assert_eq!(faces.shirt(&Look { keeper: true, ..look }), Some((1_030_405, 8)));
        assert_eq!(faces.shirt(&Look { kit: 9, ..look }), None);
        assert_eq!(faces.picture(1), None);
        assert_eq!(kits([(4, &[[7, 1], [0, 0]][..]), (5, &[[7, 9], [8, 2]][..])].into_iter()), HashMap::from([(7, 4), (8, 5)]));
    }

    /// With real cartridges: IE_TEST_ROM=….nds (or IE_TEST_3DS=….3ds) cargo test --lib faces -- --ignored
    /// --nocapture (IE_TEST_OUT=<folder> keeps the pictures, out of the repository).
    #[test]
    #[ignore]
    fn real_faces() {
        let var = |n: &str| std::env::var(n).ok();
        let ds = var("IE_TEST_ROM").and_then(|p| Faces::ds(&mut NdsFile::open(Path::new(&p)).ok()?));
        let Some(faces) = ds.or_else(|| Faces::ie3(&mut RomFs3ds::open(Path::new(&var("IE_TEST_3DS")?)).ok()?)) else {
            eprintln!("no cartridge given: skipped");
            return;
        };
        let start = std::time::Instant::now();
        let mut uids: Vec<u16> = faces.looks.keys().copied().collect();
        uids.sort_unstable();
        let shirts = uids.iter().filter(|u| faces.shirt(&faces.looks[u]).is_some_and(|(s, c)| faces.shirts.index.contains_key(&s) && faces.colours.contains_key(&c))).count();
        let some: Vec<u16> = uids.iter().copied().step_by(var("IE_TEST_STEP").and_then(|s| s.parse().ok()).unwrap_or(10)).collect();
        let mut drawn = 0;
        for uid in &some {
            let Some(png) = faces.picture(*uid) else { continue };
            drawn += 1;
            if let Some(out) = var("IE_TEST_OUT") {
                std::fs::write(format!("{out}/{uid}.png"), png).unwrap();
            }
        }
        println!("{} players, {shirts} with a shirt; {drawn} of {} drawn in {:?}", uids.len(), some.len(), start.elapsed());
        assert!(drawn * 10 > some.len() * 9);
    }
}
