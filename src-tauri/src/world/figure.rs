//! A player in 3D, in any kit, built from the player's own cartridge the way the matches do it
//! (`data_iz/model/char`; the three games keep the same files, IE3 in the 3DS's format):
//! - the body `psb`: the shape of the kit * 10 000 + the skeleton type * 100 + the body variant;
//! - the cloth `ptb`: the family of the kit * 100 + its number (`wearset.dat`: 0x00, 0x09; the shape at 0x08);
//!   a team has up to four lines, counted at 0x0A: at home, its goalkeeper, away, its goalkeeper;
//! - the head `psh` and the face `psf`: the head * 100; the face is held by the node `head` of the body;
//! - the boots `pss`: a line of `shoesinfo.dat` (two bytes: a family * 10 000 + a number), + the skeleton type * 100;
//! - the movements `pcm`: a number + the skeleton type (0 normal, 1 large, 2 small), whose joints match that
//!   skeleton’s proportions. 99 999 900 waits, 6 000 000 runs, 2 001 000 shoots, 7 100 000 stops the ball.
//!
//! The skin is eight colours of `logic/palskin3d.dat`: the textures hold those of the first line,
//! the game puts the player's own there. Read from the files and seen drawn, not followed in the game's code.

use super::faces::Faces;
use super::nitro::{self, then, Corner, Material, Matrix, Picture, Textures, STILL};
use super::scene::{clips, inside, one, Clip, RATE};
use super::{cgfx, entries, unpacked};
use crate::cartridge_3ds::{B123Index, RomFs3ds};
use crate::nds::NdsFile;
use crate::save_edit::{ie3_tree_order, read_b123_table};
use std::collections::HashMap;
use std::io::{Read, Seek};

/// A movement to look at: its number for the interface, its file, its parts one after the other (those the game has: a
/// catch has another name in IE3, and nobody fidgets in IE1), and whether only a goalkeeper's kit shows it.
const MOVES: [(u32, u32, &[&str], bool); 4] = [
    (0, 99_999_900, &["stamd", "stand2", "stamd", "stand3"], false),
    (1, 6_000_000, &["run"], false),
    (2, 2_001_000, &["sh00"], false),
    (3, 7_100_000, &["c_lf_up", "c_l"], true),
];
/// Far more pictures than any of them has: a false file stops there.
const MOST_FRAMES: usize = 200;
const SKIN: usize = 16;
/// Far more than any player's textures: a false file stops there.
const MOST_POINTS: usize = 1 << 20;

/// The file at a place of the cartridge: its whole, or a part (start, size).
pub type File<'a> = dyn FnMut(&str, Option<(usize, usize)>) -> Option<Vec<u8>> + 'a;

struct Mesh {
    picture: Picture,
    paint: Material,
    corners: Vec<(u16, Corner)>,
}

/// A movement of the whole figure: which it is, its pictures a second, and its joints at each picture.
struct Motion {
    kind: u32,
    rate: f32,
    frames: Vec<Vec<Matrix>>,
}

/// A figure ready to be drawn: its meshes, held by joints that its movements place.
pub struct Figure {
    meshes: Vec<Mesh>,
    joints: usize,
    motions: Vec<Motion>,
}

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

/// The joints of each part of a player together, the face held by the node `head` of the body. `stand`: a part in the
/// pose, or as it was made. Runs and dives are done on the spot: what the waist goes along the ground is taken back.
fn together<R>(rigs: &[(R, bool)], [head, waist]: [usize; 2], stand: impl Fn(&R, bool) -> Option<nitro::Stance>) -> Option<Vec<Matrix>> {
    let (mut out, mut hold, mut far): (Vec<Matrix>, _, _) = (vec![], STILL, [0.; 3]);
    for (i, (rig, held)) in rigs.iter().enumerate() {
        let stance = stand(rig, !held)?;
        if i == 0 {
            hold = *stance.world.get(head)?;
            far = stance.world.get(waist)?[3];
        }
        // What is not drawn in this pose is gathered in one point.
        out.extend(stance.joints.into_iter().map(|j| j.map_or([[0.; 3]; 4], |j| if *held { then(&j, &hold) } else { j })));
    }
    for at in &mut out {
        at[3] = [at[3][0] - far[0], at[3][1], at[3][2] - far[2]];
    }
    Some(out)
}

/// The place of the nodes that hold the face and the whole body.
fn holders(names: &[String]) -> Option<[usize; 2]> {
    let of = |name| names.iter().position(|n| n == name);
    Some([of("head")?, of("waist")?])
}

/// A player, from the files of the DS.
fn ds_figure(files: Files, moves: Vec<Moves>) -> Option<Figure> {
    let tanned = |d| tanned(d, &files.skins, files.skin);
    let (cloth, head, face) = (tanned(files.cloth), tanned(files.head), tanned(files.face));
    let mut parts = vec![(&files.body, &cloth, false), (&head, &head, false), (&face, &face, true)];
    parts.extend(files.boots.as_ref().map(|d| (d, d, false)));
    let rigs: Vec<_> = parts.iter().map(|(d, _, held)| Some((nitro::Rig::read(d)?, *held))).collect::<Option<_>>()?;
    let node = holders(&rigs[0].0.names)?;
    let mut out = Figure { meshes: vec![], joints: 0, motions: vec![] };
    for ((rig, _), (_, cloth, _)) in rigs.iter().zip(&parts) {
        out.dress(&rig.materials, &rig.corners, rig.joints(), |paint| Textures::read(cloth)?.picture(&paint.texture, &paint.palette))?;
    }
    out.moved(moves, |d, frame| {
        let nodes = nitro::pose(d, frame)?;
        together(&rigs, node, |rig, posed| rig.stand(&|i| nodes.get(i).copied().flatten().filter(|_| posed), None))
    })
}

/// A player, from the files of the 3DS.
fn ctr_figure(files: Files, moves: Vec<Moves>) -> Option<Figure> {
    let colours = |n: usize| files.skins.get(n * SKIN..(n + 1) * SKIN).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
    let skin: Vec<(u16, u16)> = colours(0).zip(colours(files.skin)).collect();
    let mut parts = vec![(&files.body, &files.cloth, false), (&files.head, &files.head, false), (&files.face, &files.face, true)];
    parts.extend(files.boots.as_ref().map(|d| (d, d, false)));
    let rigs: Vec<_> = parts.iter().map(|(d, _, held)| Some((cgfx::Rig::read(d)?, *held))).collect::<Option<_>>()?;
    let node = holders(&rigs[0].0.names)?;
    let mut out = Figure { meshes: vec![], joints: 0, motions: vec![] };
    for ((rig, _), (_, cloth, _)) in rigs.iter().zip(&parts) {
        let pictures = cgfx::textures(cloth, &skin)?;
        out.dress(&rig.materials, &rig.corners, rig.joints(), |paint| pictures.get(&paint.texture).cloned())?;
    }
    let made = HashMap::new();
    out.moved(moves, |d, frame| {
        let pose = cgfx::pose(d, frame, Some(&rigs[0].0))?;
        together(&rigs, node, |rig, posed| rig.stand(if posed { &pose } else { &made }, None))
    })
}

/// A movement's file, and the parts of it to play.
struct Moves {
    kind: u32,
    file: Vec<u8>,
    clips: Vec<Clip>,
}

/// The movements of a skeleton. Never those of another: they change the lengths of its limbs.
fn movements(skeleton: u32, keeper: bool, read: &mut File) -> Vec<Moves> {
    MOVES.iter().filter(|m| keeper || !m.3).filter_map(|&(kind, number, names, _)| {
        let pack = packed(read, "model/char/pcm", number + skeleton)?;
        let files = inside(&pack);
        let clips = clips(one(&files, b"CTB\0")?)?;
        let clips: Vec<_> = names.iter().filter_map(|n| clips.get(*n).copied()).collect();
        // The third part is the skeleton's, in the format of each console.
        Some(Moves { kind, file: files.get(2)?.to_vec(), clips })
    }).collect()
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
        Some(Files {
            skeleton,
            body,
            cloth: packed(read, "model/char/ptb", wear[0] as u32 * 100 + wear[9] as u32)?,
            head: packed(read, "model/char/psh", look.head * 100)?,
            face: packed(read, "model/char/psf", look.head * 100)?,
            boots: boots.and_then(|n| [n + skeleton * 100, n].into_iter().find_map(|n| packed(read, "model/char/pss", n))),
            skins: read("logic/palskin3d.dat", None).unwrap_or_default(),
            skin: look.skin,
        })
    }
}

impl Figure {
    /// Adds a part: its meshes, held by joints counted after those already there.
    fn dress(&mut self, paints: &[Material], corners: &[Vec<(u16, Corner)>], joints: usize, picture: impl Fn(&Material) -> Option<Picture>) -> Option<()> {
        let first = self.joints as u16;
        self.joints = first.checked_add(u16::try_from(joints).ok()?)? as usize;
        for (paint, corners) in paints.iter().zip(corners).filter(|(_, c)| !c.is_empty()) {
            // The number of the shirt is a texture of its own: some kits have none.
            let Some(picture) = picture(paint) else {
                continue;
            };
            self.meshes.push(Mesh { picture, paint: paint.clone(), corners: corners.iter().map(|&(j, c)| (first + j, c)).collect() });
            if self.meshes.iter().map(|m| m.picture.width * m.picture.height).sum::<usize>() > MOST_POINTS {
                return None;
            }
        }
        Some(())
    }

    /// Adds its movements; without any it cannot stand.
    fn moved(mut self, moves: Vec<Moves>, stand: impl Fn(&[u8], usize) -> Option<Vec<Matrix>>) -> Option<Figure> {
        self.motions = moves.into_iter().filter_map(|m| {
            // Each part at the pace of the fastest.
            let speed = m.clips.iter().map(|c| c.speed).fold(0.05, f32::max);
            let mut frames = vec![];
            for (i, c) in m.clips.iter().enumerate() {
                let steps = ((c.last - c.first).max(0.) * speed / c.speed.max(0.05)).round() as usize;
                if steps > MOST_FRAMES - frames.len().min(MOST_FRAMES) { return None; }
                // The last picture of a part is the first of the next.
                for k in 0..steps + (i + 1 == m.clips.len()) as usize {
                    let at = c.first + (c.last - c.first) * k as f32 / steps.max(1) as f32;
                    let (mut now, far) = (stand(&m.file, at as usize)?, at.fract());
                    if far > 0.01 {
                        let next = stand(&m.file, at as usize + 1)?;
                        for (a, b) in now.as_flattened_mut().as_flattened_mut().iter_mut().zip(next.as_flattened().as_flattened()) {
                            *a += (b - *a) * far;
                        }
                    }
                    frames.push(now);
                }
            }
            (!frames.is_empty()).then_some(Motion { kind: m.kind, rate: RATE * speed, frames })
        }).collect();
        (!self.meshes.is_empty() && !self.motions.is_empty()).then_some(self)
    }

    /// The figure for the interface (`src/lib/figure.ts`), in little-endian, 32 bits a number: how many meshes, joints
    /// and movements; for each mesh its texture's width and height, how it repeats (bits: across, down, turned over
    /// across, down), the number of corners, the texture's points (4 bytes), then the corners: the joint, the place, the
    /// normal, the place on the texture; for each movement which it is, its pictures a second, how many it has, and for
    /// each the joints (4 lines of 3).
    pub fn bytes(&self) -> Vec<u8> {
        let mut out: Vec<u8> = [self.meshes.len(), self.joints, self.motions.len()].into_iter().flat_map(|n| (n as u32).to_le_bytes()).collect();
        for m in &self.meshes {
            let ways = m.paint.repeat.into_iter().chain(m.paint.flip).enumerate().fold(0, |all, (i, on)| all | (on as u32) << i);
            for n in [m.picture.width as u32, m.picture.height as u32, ways, m.corners.len() as u32] {
                out.extend(n.to_le_bytes());
            }
            out.extend(&m.picture.rgba);
            for (joint, c) in &m.corners {
                out.extend((*joint as u32).to_le_bytes());
                for v in c.at.into_iter().chain(c.normal).chain(c.uv) {
                    out.extend(v.to_le_bytes());
                }
            }
        }
        for m in &self.motions {
            out.extend(m.kind.to_le_bytes());
            out.extend(m.rate.to_le_bytes());
            out.extend((m.frames.len() as u32).to_le_bytes());
            out.extend(m.frames.iter().flatten().flatten().flatten().flat_map(|v| v.to_le_bytes()));
        }
        out
    }
}

/// Players of a team, each in one of its kits (0 to 3); the kits or players the cartridge does not have are left out.
fn worn_by(faces: &Faces, team: u16, worn: &[(u16, u16)], read: &mut File, make: impl Fn(Files, Vec<Moves>) -> Option<Figure>) -> Vec<(u16, Figure)> {
    worn.iter().filter_map(|&(uid, kit)| {
        let files = Files::read(faces, uid, team, kit, read)?;
        let moves = movements(files.skeleton, kit % 2 == 1, read);
        Some((kit, make(files, moves)?))
    }).collect()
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

/// From an IE1 or IE2 cartridge.
pub fn ds<R: Read + Seek>(nds: &mut NdsFile<R>, faces: &Faces, team: u16, worn: &[(u16, u16)]) -> Option<Vec<(u16, Figure)>> {
    Some(worn_by(faces, team, worn, &mut ds_files(nds), ds_figure))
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
    Some(worn_by(faces, team, worn, &mut read, ctr_figure))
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
