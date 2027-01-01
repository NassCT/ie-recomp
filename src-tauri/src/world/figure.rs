//! A player in 3D, in any kit, built from the player's own cartridge the way the matches do it
//! (`data_iz/model/char`; the three games keep the same files, IE3 in the 3DS's format):
//! - the body `psb`: the shape of the kit * 10 000 + the skeleton type * 100 + the body variant;
//! - the cloth `ptb`: the family of the kit * 100 + its number (`wearset.dat`: 0x00, 0x09; the shape at 0x08);
//!   a team has up to four lines, counted at 0x0A: at home, its goalkeeper, away, its goalkeeper;
//! - the head `psh` and the face `psf`: the head * 100; the face is held by the node `head` of the body;
//! - the boots `pss`: a line of `shoesinfo.dat` (two bytes: a family * 10 000 + a number), + the skeleton type * 100;
//! - the movements `pcm`: 6 000 000 + the skeleton type (0 normal, 1 large, 2 small). Each has
//!   its own run and stop, including the standing pose; the joints match that skeleton’s proportions.
//!
//! The skin is eight colours of `logic/palskin3d.dat`: the textures hold those of the first line,
//! the game puts the player's own there. Read from the files and seen drawn, not followed in the game's code.

use super::faces::Faces;
use super::nitro::{self, Material, Model, Picture, Textures};
use super::{cgfx, entries, unpacked};
use crate::cartridge_3ds::{B123Index, RomFs3ds};
use crate::nds::NdsFile;
use crate::save_edit::{ie3_tree_order, read_b123_table};
use std::collections::HashMap;
use std::io::{Read, Seek};

const MOVES: u32 = 6_000_000;
/// The last picture of `stpl`: the player stands, turned to the side.
const AT_REST: usize = 38;
const SKIN: usize = 16;
/// Far more than any player's textures: a false file stops there.
const MOST_POINTS: usize = 1 << 20;

/// The file at a place of the cartridge: its whole, or a part (start, size).
pub type File<'a> = dyn FnMut(&str, Option<(usize, usize)>) -> Option<Vec<u8>> + 'a;

struct Mesh {
    picture: Picture,
    paint: Material,
    corners: Vec<super::nitro::Corner>,
}

/// A figure ready to be drawn.
pub struct Figure(Vec<Mesh>);

/// A file of a pack, by its number.
pub(super) fn packed(read: &mut File, pack: &str, number: u32) -> Option<Vec<u8>> {
    let index = entries(&read(&format!("{pack}.pkh"), None)?);
    read(&format!("{pack}.pkb"), Some(*index.get(&number)?)).map(unpacked)
}

/// The colours of a file's skin changed for those of a line of `palskin3d.dat`.
pub(super) fn tanned(mut d: Vec<u8>, skins: &[u8], skin: usize) -> Vec<u8> {
    if let (Some(first), Some(own)) = (skins.get(..SKIN), skins.get(skin * SKIN..(skin + 1) * SKIN)) {
        let mut at = 0;
        while let Some(i) = d.get(at..).and_then(|rest| rest.windows(SKIN).position(|w| w == first)) {
            d[at + i..at + i + SKIN].copy_from_slice(own);
            at += i + SKIN;
        }
    }
    d
}

/// A model with its textures.
type Part = (Model, Box<dyn Fn(&Material) -> Option<Picture>>);

/// The parts of a player, from the files of the DS.
fn ds_parts(files: Files) -> Option<Vec<Part>> {
    let tanned = |d| tanned(d, &files.skins, files.skin);
    let nodes = nitro::pose(&files.moves, AT_REST)?;
    let stand = |i: usize| nodes.get(i).copied().flatten();
    let (cloth, head, face) = (tanned(files.cloth), tanned(files.head), tanned(files.face));
    let body = Model::read(&files.body, stand)?;
    let hold = *body.node("head")?;
    let mut parts = vec![(body, cloth), (Model::read(&head, stand)?, head), (Model::read(&face, |_| None)?.carried(&hold), face)];
    if let Some(boots) = files.boots {
        parts.push((Model::read(&boots, stand)?, boots));
    }
    Some(parts.into_iter().map(|(model, file)| (model, Box::new(move |paint: &Material| Textures::read(&file)?.picture(&paint.texture, &paint.palette)) as _)).collect())
}

/// The parts of a player, from the files of the 3DS.
fn ctr_parts(files: Files) -> Option<Vec<Part>> {
    let colours = |n: usize| files.skins.get(n * SKIN..(n + 1) * SKIN).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
    let skin: Vec<(u16, u16)> = colours(0).zip(colours(files.skin)).collect();
    let stand = cgfx::pose(&files.moves, AT_REST, None)?;
    let body = cgfx::model(&files.body, &stand)?;
    let hold = *body.node("head")?;
    let mut parts = vec![(body, files.cloth), (cgfx::model(&files.head, &stand)?, files.head), (cgfx::model(&files.face, &HashMap::new())?.carried(&hold), files.face)];
    if let Some(boots) = files.boots {
        parts.push((cgfx::model(&boots, &stand)?, boots));
    }
    parts
        .into_iter()
        .map(|(model, file)| {
            let pictures = cgfx::textures(&file, &skin)?;
            Some((model, Box::new(move |paint: &Material| pictures.get(&paint.texture).cloned()) as _))
        })
        .collect()
}

/// The files a player is made of.
pub(super) struct Files {
    /// The skeleton of the actual body, including a possible plain-model fallback.
    pub(super) skeleton: u32,
    pub(super) body: Vec<u8>,
    pub(super) cloth: Vec<u8>,
    pub(super) head: Vec<u8>,
    pub(super) face: Vec<u8>,
    pub(super) boots: Option<Vec<u8>>,
    /// The skeleton's part of the movement.
    pub(super) moves: Vec<u8>,
    pub(super) skins: Vec<u8>,
    pub(super) skin: usize,
}

/// Keep the skeleton of the model actually found, including the plain-body fallback.
/// The unit table's `neck` field is the skeleton group; `build` is the body's subtype.
fn body_with_skeleton<T>(shape: u32, skeleton: u32, variant: u32, mut load: impl FnMut(u32) -> Option<T>) -> Option<(T, u32)> {
    [(shape + skeleton * 100 + variant, skeleton), (shape + skeleton * 100, skeleton), (shape, 0)]
        .into_iter().find_map(|(id, skeleton)| load(id).map(|body| (body, skeleton)))
}

fn team_wear(faces: &Faces, first: u16, other: u16) -> Option<&[u8; 12]> {
    let (home, wear) = (faces.wear(first)?, faces.wear(first.checked_add(other)?)?);
    (wear[10] as u16 == home[10] as u16 + other).then_some(wear) // not the next team's kits
}

/// The same kit/body selection as `Files::read`, without reading its model or textures.
/// Scene casting uses this to ask for the correct skeleton movement before building its actors.
pub(super) fn resolved_skeleton(faces: &Faces, uid: u16, team: u16, other: u16, read: &mut File) -> Option<u32> {
    let (look, team) = (faces.body(uid)?, faces.team(team)?);
    let wear = team_wear(faces, team.kit, other)?;
    let shape = wear[8] as u32 * 10_000;
    let index = entries(&read("model/char/psb.pkh", None)?);
    body_with_skeleton(shape, look.neck, look.build, |id| index.contains_key(&id).then_some(())).map(|(_, skeleton)| skeleton)
}

impl Files {
    pub(super) fn read(faces: &Faces, uid: u16, team: u16, other: u16, read: &mut File) -> Option<Files> {
        let (look, team) = (faces.body(uid)?, faces.team(team)?);
        let wear = team_wear(faces, team.kit, other)?;
        let shape = wear[8] as u32 * 10_000;
        // A few shapes are not made for every body variant: the plain one then.
        let (body, skeleton) = body_with_skeleton(shape, look.neck, look.build, |n| packed(read, "model/char/psb", n))?;
        let line = team.boots[other as usize % 2] as usize * 8;
        let boots = read("logic/shoesinfo.dat", None).and_then(|lines| Some(*lines.get(line)? as u32 * 10_000 + *lines.get(line + 1)? as u32)).filter(|&n| n != 0);
        // The movement's file holds six parts (start, size); the third is the skeleton's.
        // Never apply the normal skeleton's pose to a different body: it changes limb lengths.
        let moves = packed(read, "model/char/pcm", MOVES + skeleton)?;
        let word = |at| super::u32_at(&moves, at).map(|v| v as usize);
        let (from, size) = (word(20)?, word(24)?);
        Some(Files {
            skeleton,
            body,
            cloth: packed(read, "model/char/ptb", wear[0] as u32 * 100 + wear[9] as u32)?,
            head: packed(read, "model/char/psh", look.head * 100)?,
            face: packed(read, "model/char/psf", look.head * 100)?,
            boots: boots.and_then(|n| [n + skeleton * 100, n].into_iter().find_map(|n| packed(read, "model/char/pss", n))),
            moves: moves.get(from..from.checked_add(size)?)?.to_vec(),
            skins: read("logic/palskin3d.dat", None).unwrap_or_default(),
            skin: look.skin,
        })
    }
}

impl Figure {
    fn new(parts: Vec<Part>) -> Option<Figure> {
        let (mut out, mut points) = (vec![], 0);
        for (model, pictures) in parts {
            for (paint, corners) in model.materials.into_iter().zip(model.corners).filter(|(_, c)| !c.is_empty()) {
                // The number of the shirt is a texture of its own: some kits have none.
                let Some(picture) = pictures(&paint) else {
                    continue;
                };
                points += picture.width * picture.height;
                if points > MOST_POINTS {
                    return None;
                }
                out.push(Mesh { picture, paint, corners });
            }
        }
        (!out.is_empty()).then_some(Figure(out))
    }

    /// The figure for the interface (`src/lib/figure.ts`), in little-endian: the number of meshes, then
    /// for each its texture's width and height, how it repeats (bits: across, down, turned over across,
    /// down), the number of corners, the texture's points (4 bytes), then the corners, eight 32-bit
    /// numbers each: the place, the normal, the place on the texture.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = (self.0.len() as u32).to_le_bytes().to_vec();
        for m in &self.0 {
            let ways = m.paint.repeat.into_iter().chain(m.paint.flip).enumerate().fold(0, |all, (i, on)| all | (on as u32) << i);
            for n in [m.picture.width as u32, m.picture.height as u32, ways, m.corners.len() as u32] {
                out.extend(n.to_le_bytes());
            }
            out.extend(&m.picture.rgba);
            for c in &m.corners {
                for v in c.at.into_iter().chain(c.normal).chain(c.uv) {
                    out.extend(v.to_le_bytes());
                }
            }
        }
        out
    }
}

/// The files of an IE1 or IE2 cartridge.
pub(super) fn ds_files<R: Read + Seek>(nds: &mut NdsFile<R>) -> impl FnMut(&str, Option<(usize, usize)>) -> Option<Vec<u8>> + '_ {
    |path, part| {
        let path = format!("data_iz/{path}");
        let Some((start, size)) = part else {
            return nds.read_file(&path).ok()?;
        };
        let (at, whole) = nds.locate(&path)?;
        (start.checked_add(size)? as u64 <= whole).then(|| nds.read_range(at + start as u64, size).ok())?
    }
}

/// From an IE1 or IE2 cartridge: players of a team, each in one of its kits (0 to 3), standing. The kits
/// or players the cartridge does not have are left out.
pub fn ds<R: Read + Seek>(nds: &mut NdsFile<R>, faces: &Faces, team: u16, worn: &[(u16, u16)]) -> Option<Vec<(u16, Figure)>> {
    let mut read = ds_files(nds);
    Some(worn.iter().filter_map(|&(uid, kit)| Some((kit, Figure::new(ds_parts(Files::read(faces, uid, team, kit, &mut read)?)?)?))).collect())
}

/// The same from an IE3 cartridge.
pub fn ie3<R: Read + Seek>(romfs: &mut RomFs3ds<R>, faces: &Faces, team: u16, worn: &[(u16, u16)]) -> Option<Vec<(u16, Figure)>> {
    let archive = B123Index::open(romfs).ok()??;
    let trees = ie3_tree_order(romfs.product_code());
    let mut read = |path: &str, part: Option<(usize, usize)>| {
        let mut names = trees.iter().map(|tree| format!("{tree}/data_iz/{path}"));
        let Some((start, size)) = part else {
            return names.find_map(|name| read_b123_table(&archive, romfs, &name));
        };
        // A part only: the packs hold up to 46 MB.
        let (at, whole) = names.find_map(|name| archive.locate(&name))?;
        (start.checked_add(size)? as u64 <= whole as u64).then(|| romfs.read_range(at + start as u64, size).ok())?
    };
    Some(worn.iter().filter_map(|&(uid, kit)| Some((kit, Figure::new(ctr_parts(Files::read(faces, uid, team, kit, &mut read)?)?)?))).collect())
}

/// What the body of a player is made of.
pub struct Body {
    pub head: u32,
    pub neck: u32,
    pub build: u32,
    pub skin: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn matching_rest_skeleton_follows_the_body_found_not_its_subtype() {
        let find = |skeleton, variant, available| body_with_skeleton(20_000, skeleton, variant, |id| (id == available).then_some(id));
        assert_eq!(find(0, 5, 20_005), Some((20_005, 0)));
        assert_eq!(find(1, 2, 20_102), Some((20_102, 1)));
        assert_eq!(find(2, 0, 20_200), Some((20_200, 2)));
        // A missing subtype still uses the same skeleton, but a plain body uses its own.
        assert_eq!(find(1, 2, 20_100), Some((20_100, 1)));
        assert_eq!(find(2, 4, 20_000), Some((20_000, 0)));
        assert_eq!(find(2, 4, 30_000), None);
        assert_eq!(MOVES + find(1, 2, 20_102).unwrap().1, 6_000_001);
        assert_eq!(MOVES + find(2, 0, 20_200).unwrap().1, 6_000_002);
    }

    /// The player page requests every kit on the selected player, including recruits with no team.
    #[test]
    #[ignore]
    fn real_player_previews() {
        let var = |name: &str| std::env::var(name).ok();
        let mut nds = var("IE_TEST_ROM").and_then(|p| NdsFile::open(Path::new(&p)).ok());
        let mut romfs = var("IE_TEST_3DS").and_then(|p| RomFs3ds::open(Path::new(&p)).ok());
        let (faces, world) = match (&mut nds, &mut romfs) {
            (Some(n), _) => (Faces::ds(n).unwrap(), crate::world::read(n).unwrap()),
            (_, Some(r)) => (Faces::ie3(r).unwrap(), crate::world::ie3::read(r, None).unwrap()),
            _ => panic!("a cartridge path is required"),
        };
        let team = world.teams.iter().find(|t| t.players.iter().any(|p| p.position == "GK") && t.players.iter().any(|p| p.position != "GK" && p.uid != t.captain)).unwrap();
        let keeper = team.players.iter().find(|p| p.position == "GK").unwrap().uid;
        let field = team.players.iter().find(|p| p.position != "GK" && p.uid != team.captain).unwrap().uid;
        let free = world.players.iter().find(|p| !p.position.is_empty() && faces.body(p.uid).is_some() && !world.teams.iter().any(|t| t.players.iter().any(|m| m.uid == p.uid))).unwrap().uid;
        let mut seen = Vec::new();
        for uid in [field, keeper, free] {
            let worn = [(uid, 0), (uid, 1), (uid, 2), (uid, 3)];
            let figures = match (&mut nds, &mut romfs) {
                (Some(n), _) => ds(n, &faces, team.id, &worn),
                (_, Some(r)) => ie3(r, &faces, team.id, &worn),
                _ => None,
            }.unwrap();
            let figure = &figures.first().expect("at least one cartridge kit is readable").1;
            let bytes = figure.bytes();
            assert!(bytes.len() > 1024);
            assert!(!seen.contains(&bytes), "each selected player has their own figure");
            if seen.is_empty() {
                if let Some(out) = var("IE_TEST_OUT") { std::fs::write(out, &bytes).unwrap(); }
            }
            seen.push(bytes);
        }
        println!("field, goalkeeper and free recruit figures read from their cartridge");
    }

    /// With real cartridges: IE_TEST_ROM=….nds (or IE_TEST_3DS=….3ds) cargo test --lib figure -- --ignored --nocapture
    /// Every kit of every team on its captain; writes the first to IE_TEST_OUT.
    #[test]
    #[ignore]
    fn real_figures() {
        let var = |name: &str| std::env::var(name).ok();
        let mut nds = var("IE_TEST_ROM").and_then(|p| NdsFile::open(Path::new(&p)).ok());
        let mut romfs = var("IE_TEST_3DS").and_then(|p| RomFs3ds::open(Path::new(&p)).ok());
        let (faces, world) = match (&mut nds, &mut romfs) {
            (Some(n), _) => (Faces::ds(n).unwrap(), crate::world::read(n).unwrap()),
            (_, Some(r)) => (Faces::ie3(r).unwrap(), crate::world::ie3::read(r, None).unwrap()),
            _ => return,
        };
        let (mut made, mut missing, mut size, start) = (0, vec![], 0, std::time::Instant::now());
        let limit = var("IE_TEST_FIGURE_TEAMS").and_then(|n| n.parse::<usize>().ok()).unwrap_or(usize::MAX);
        for t in world.teams.iter().take(limit) {
            let who = t.players[1].uid;
            for other in 0..4 {
                let worn = [(who, other)];
                let figure = match (&mut nds, &mut romfs) {
                    (Some(n), _) => ds(n, &faces, t.id, &worn),
                    (_, Some(r)) => ie3(r, &faces, t.id, &worn),
                    _ => None,
                };
                let figure = figure.and_then(|mut f| f.pop()).map(|f| f.1);
                let Some(b) = figure.map(|f| f.bytes()) else {
                    missing.push((t.name.clone(), who, t.id, other));
                    continue;
                };
                if let (0, Some(out)) = (made, var("IE_TEST_OUT")) {
                    std::fs::write(out, &b).unwrap();
                }
                (made, size) = (made + 1, size + b.len());
            }
        }
        println!("{made} figures, {} missing, {} bytes each, {:?} each", missing.len(), size / made.max(1), start.elapsed() / (made as u32).max(1));
        println!("{:?}", &missing[..missing.len().min(30)]);
        assert!(made > missing.len());
    }
}
