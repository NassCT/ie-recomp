//! The 3D files of the Nintendo 3DS that Inazuma Eleven 3 keeps under the names of the DS's: models
//! (`CMDL`), textures (`TXOB`) and the movements of a skeleton (`CANM`), in a `CGFX`. A public format, only
//! the parts the players' models use. Every read is checked: a file that is not what it says gives `None`.

use super::nitro::{then, Corner, Material, Matrix, Model, Picture, MOST_CORNERS, STILL};
use super::{u16_at, u32_at};
use std::collections::HashMap;

/// The lists of a `CGFX`.
const MODELS: usize = 0;
const TEXTURES: usize = 1;
const MOVES: usize = 9;
/// The 3DS uses RGB5A1 on the players, and RGBA4 on many techniques' effects.
const RGBA8: u32 = 0;
const RGB5A1: u32 = 2;
const RGBA4: u32 = 4;
const ETC1: u32 = 12;
const ETC1A4: u32 = 13;
const CAMERA_MOVES: usize = 12;
/// The fields of a corner.
const PLACE: u32 = 0;
const NORMAL: u32 = 1;
const COLOUR: u32 = 3;
const ON_TEXTURE: u32 = 4;
const BONES: u32 = 7;
const SHARES: u32 = 8;
/// More than any player's file has.
const MOST: usize = 4096;
const MOST_TEXTURES: usize = 32;
/// How long a jump takes, in frames.
const JUMP: f32 = 0.01;
const LONGEST_NAME: usize = 128;

fn float(d: &[u8], at: usize) -> Option<f32> {
    Some(f32::from_bits(u32_at(d, at)?)).filter(|v| v.is_finite())
}

/// Where a pointer leads: they count from where they are.
fn to(d: &[u8], at: usize) -> Option<usize> {
    let far = u32_at(d, at)? as i32;
    (far != 0).then(|| at.checked_add_signed(far as isize))?.filter(|&p| p < d.len())
}

fn number(d: &[u8], at: usize) -> Option<usize> {
    Some(u32_at(d, at)? as usize).filter(|&n| n <= MOST)
}

/// A list: how many, then where the pointers to them are.
fn list(d: &[u8], at: usize) -> Option<Vec<usize>> {
    let count = number(d, at)?;
    if count == 0 {
        return Some(vec![]);
    }
    let from = to(d, at + 4)?;
    (0..count).map(|i| to(d, from + 4 * i)).collect()
}

fn text(d: &[u8], at: usize) -> Option<String> {
    Some(String::from_utf8_lossy(&d.get(at..)?.iter().take(LONGEST_NAME).copied().take_while(|&b| b != 0).collect::<Vec<_>>()).into_owned())
}

/// The records of a dictionary: their names and where they are.
fn records(d: &[u8], at: usize) -> Option<Vec<(String, usize)>> {
    if d.get(at..at + 4)? != b"DICT" {
        return None;
    }
    (1..=number(d, at + 8)?).map(|i| at + 12 + 16 * i).map(|e| Some((text(d, to(d, e + 8)?)?, to(d, e + 12)?))).collect()
}

/// One of the lists of a file.
fn content(d: &[u8], which: usize) -> Option<Vec<(String, usize)>> {
    // The file starts with what is left of a DS one.
    let at = d.windows(4).take(0x400).position(|w| w == b"CGFX")?;
    records(d, to(d, at + 28 + 8 * which + 4)?)
}

/// 3 lines of 4: a point is a column there, a line here.
fn matrix(d: &[u8], at: usize) -> Option<Matrix> {
    let mut out = STILL;
    for (j, column) in out.iter_mut().enumerate() {
        for (i, v) in column.iter_mut().enumerate() {
            *v = float(d, at + 4 * (4 * i + j))?;
        }
    }
    Some(out)
}

/// ETC1 blocks in the PICA layout: four 4x4 blocks in each 8x8 tile, the colour word
/// little-endian, and (ETC1A4) the sixteen alpha nibbles before it.
fn etc_texture(points: &[u8], width: usize, height: usize, alpha: bool) -> Option<Vec<u8>> {
    let mut rgba = vec![0; width * height * 4];
    let step = if alpha { 16 } else { 8 };
    if points.len() != width.checked_mul(height)?.checked_mul(step)? / 16 { return None; }
    for (i, block) in points.chunks_exact(step).enumerate() {
        let c = u64::from_le_bytes(block[step - 8..].try_into().ok()?);
        let a = if alpha { u64::from_le_bytes(block[..8].try_into().ok()?) } else { u64::MAX };
        let (left, top) = (i / 4 % (width / 8) * 8 + (i % 2) * 4,
            i / 4 / (width / 8) * 8 + (i / 2 % 2) * 4);
        for x in 0..4 {
            for y in 0..4 {
                let p = x * 4 + y;
                let into = (top + y) * width + left + x;
                let rgb = crate::art::decode_etc1_texel(c, x, y);
                rgba[4 * into..4 * into + 3].copy_from_slice(&rgb);
                rgba[4 * into + 3] = ((a >> (p * 4)) & 15) as u8 * 17;
            }
        }
    }
    Some(rgba)
}

/// The textures of a file, `skin`: colours to change (from, to).
pub fn textures(d: &[u8], skin: &[(u16, u16)]) -> Option<HashMap<String, Picture>> {
    content(d, TEXTURES)?
        .into_iter()
        .take(MOST_TEXTURES)
        .map(|(name, o)| {
            let (height, width) = (number(d, o + 0x18)?, number(d, o + 0x1C)?);
            let format = u32_at(d, o + 0x34)?;
            if !matches!(format, RGBA8 | RGB5A1 | RGBA4 | ETC1 | ETC1A4) || width == 0 || height == 0 || width % 8 != 0 || height % 8 != 0 || width.max(height) > 1024 {
                return None;
            }
            let from = to(d, to(d, o + 0x38)? + 12)?;
            let pixels = width * height;
            if matches!(format, ETC1 | ETC1A4) {
                let size = if format == ETC1 { pixels / 2 } else { pixels };
                let rgba = etc_texture(d.get(from..from.checked_add(size)?)?, width, height, format == ETC1A4)?;
                return Some((name, Picture { width, height, rgba }));
            }
            let wide = if format == RGBA8 { 4 } else { 2 };
            let points = d.get(from..from + pixels * wide)?;
            let mut rgba = vec![0; width * height * 4];
            for (i, p) in points.chunks_exact(wide).enumerate() {
                // Squares of 8 points, and in them the bits of across and down in turn.
                let part = |s: usize| (i >> s & 1) | (i >> (s + 2) & 1) << 1 | (i >> (s + 4) & 1) << 2;
                let (x, y) = (i / 64 % (width / 8) * 8 + part(0), i / 64 / (width / 8) * 8 + part(1));
                let v = u16::from_le_bytes([p[0], p[1]]);
                let pixel = if format == RGBA8 {
                    [p[3], p[2], p[1], p[0]]
                } else if format == RGBA4 {
                    [12, 8, 4, 0].map(|shift| ((v >> shift & 15) as u8) * 17)
                } else {
                    let colour = v >> 11 | (v >> 6 & 31) << 5 | (v >> 1 & 31) << 10; // as the DS has them
                    let colour = skin.iter().find(|s| s.0 == colour).map_or(colour, |s| s.1);
                    let [r, g, b] = super::nitro::colour(colour);
                    [r, g, b, 255 * (v & 1) as u8]
                };
                rgba[(y * width + x) * 4..][..4].copy_from_slice(&pixel);
            }
            Some((name, Picture { width, height, rgba }))
        })
        .collect()
}

/// Numbers of a corner: their kind, how many, their scale and where they are in it.
struct Field {
    kind: u32,
    count: usize,
    scale: f32,
    at: usize,
}

impl Field {
    fn read<const N: usize>(&self, d: &[u8], corner: usize) -> Option<[f32; N]> {
        let mut out = [0.; N];
        for (i, v) in out.iter_mut().enumerate().take(self.count) {
            let at = corner + self.at;
            *v = self.scale
                * match self.kind {
                    0x1406 => float(d, at + 4 * i)?,
                    0x1402 => u16_at(d, at + 2 * i)? as i16 as f32,
                    0x1401 => *d.get(at + i)? as f32,
                    0x1400 => *d.get(at + i)? as i8 as f32,
                    _ => return None,
                };
        }
        Some(out)
    }
}

/// A joint either carries a rigid vertex in bone-local coordinates or blends inverse-bind
/// transforms for a vertex in model coordinates. Identical sets share the same scene joint.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Joint {
    Rigid(usize),
    Blended(Vec<(usize, u32)>),
}

/// A soft-skinned shape can omit per-vertex indices when its weights refer to the
/// palette in order, or omit both weights and indices when the palette holds one bone.
fn blended_joint(held: &[usize], indices: Option<[f32; 4]>, shares: Option<[f32; 4]>, bone_count: usize) -> Option<Joint> {
    if indices.is_none() && held.len() > 4 { return None; }
    let indices = indices.unwrap_or([0., 1., 2., 3.]);
    let shares = match shares {
        Some(shares) => shares,
        None if held.len() == 1 => [1., 0., 0., 0.],
        None => return None,
    };
    let mut weighted = Vec::new();
    for (index, share) in indices.into_iter().zip(shares).filter(|(_, s)| *s != 0.) {
        if !index.is_finite() || index < 0. || index.fract() != 0. || !share.is_finite() { return None; }
        let bone = *held.get(index as usize)?;
        if bone >= bone_count { return None; }
        weighted.push((bone, share.to_bits()));
    }
    (!weighted.is_empty()).then_some(Joint::Blended(weighted))
}

struct Bone {
    parent: Option<usize>,
    /// How it turns to the camera (0: it does not).
    faces: u32,
    local: Matrix,
    inverse: Matrix,
}

/// The camera: its axes (across, up, toward the eye), and where it is.
pub struct Eye {
    pub axes: [[f32; 3]; 3],
    pub at: [f32; 3],
}

impl Eye {
    /// A node turned to the camera, its size and its place kept. Ways 2, 4 and 6 look at the eye itself, 1, 3 and 5 only the
    /// way the camera looks; with 1 and 2 the node's own top stays up, with 3 and 4 the picture's, with 5 and 6 it turns
    /// around its own height only.
    fn faced(&self, way: u32, m: &Matrix) -> Matrix {
        use super::nitro::{cross, unit};
        let size = [0, 1, 2].map(|i| m[i].iter().map(|v| v * v).sum::<f32>().sqrt());
        let toward = if way % 2 == 0 { unit(std::array::from_fn(|i| self.at[i] - m[3][i])) } else { self.axes[2] };
        let top = if matches!(way, 3 | 4) { self.axes[1] } else { unit(m[1]) };
        let mut across = cross(top, toward);
        if across.iter().map(|v| v * v).sum::<f32>() < 1e-6 { across = self.axes[0]; }
        let across = unit(across);
        let turned = if way > 4 { [across, top, cross(across, top)] } else { [across, cross(toward, across), toward] };
        let row = |i: usize| turned[i].map(|v| v * size[i]);
        [row(0), row(1), row(2), m[3]]
    }
}

/// Where a texture is put, from the 3DS's own numbers: it is moved, then made bigger, from its bottom; ours are
/// read from the top.
fn laid(scale: [f32; 2], angle: f32, by: [f32; 2]) -> super::nitro::Placed {
    super::nitro::Placed { scale, turn: [angle.sin(), angle.cos()], by: [scale[0] * by[0], 1. - scale[1] + scale[1] * by[1]] }
}

/// Geometry and binding, parsed only once for a whole movement.
pub(super) struct Rig {
    pub materials: Vec<Material>,
    /// The materials in the order the model draws them, which shows where it is seen through.
    pub order: Vec<usize>,
    pub paints: Vec<String>,
    pub corners: Vec<Vec<(u16, Corner)>>,
    pub names: Vec<String>,
    bones: Vec<Bone>,
    joints: Vec<Joint>,
}

impl Rig {
    pub fn read(d: &[u8]) -> Option<Self> {
        let o = content(d, MODELS)?.first()?.1;
        // A material refers to its texture by name. Player materials also encode the name in
        // their own label, but effects do not (and the texture names may contain underscores).
        let paint = records(d, to(d, o + 0xC0)?)?;
        let materials: Vec<Material> = paint.iter().map(|(name, mat)| {
            // Words sent to the console's chip: the sides left out, how the colours mix, how the texture repeats.
            let word = |at: usize| u32_at(d, mat + at).unwrap_or(0);
            // Notes of any length may come before what tells about the texture: it is followed, not guessed.
            let mapper = to(d, mat + 0x274);
            let told = |at: usize| mapper.and_then(|m| u32_at(d, m + at)).unwrap_or(0);
            let repeat = if told(0x1C) & 0xFFFF == 0x81 { told(0x24) } else { 0 };
            let (across, down) = (repeat >> 12 & 7, repeat >> 8 & 7);
            let value = |i: usize| float(d, mat + 0x17C + 4 * i);
            let placed = (|| Some(laid([value(0)?, value(1)?], value(2)?, [value(3)?, value(4)?])))().unwrap_or_default();
            Material {
                texture: mapper.and_then(|m| to(d, m + 0x64)).and_then(|at| text(d, at)).filter(|n| !n.is_empty())
                    .unwrap_or_else(|| name.split('_').next().unwrap_or_default().to_string()),
                colour: std::array::from_fn(|i| float(d, mat + 0x40 + 4 * i).unwrap_or(1.).clamp(0., 1.)),
                repeat: [across > 1, down > 1],
                flip: [across == 3, down == 3],
                sides: [word(0x110) != 1, word(0x110) != 2],
                hides: word(0x118) & 2 != 0,
                whole: word(0x144) & 0xFFFF == 0x100 && word(0x148) >> 16 & 0xFF == 1,
                placed,
                ..Default::default()
            }
        }).collect();
        let mut out = Rig { order: vec![], corners: vec![vec![]; materials.len()], materials,
            paints: paint.into_iter().map(|(name, _)| name).collect(),
            names: vec![], bones: vec![], joints: vec![] };
        for (name, bone) in records(d, to(d, to(d, o + 0xE0)? + 0x1C)?)? {
            let above = u32_at(d, bone + 12)? as i32;
            let parent = (above >= 0).then_some(above as usize);
            if parent.is_some_and(|p| p >= out.bones.len()) { return None; }
            out.bones.push(Bone { parent, faces: u32_at(d, bone + 0xD4).filter(|f| *f <= 6).unwrap_or(0), local: matrix(d, bone + 0x44)?, inverse: matrix(d, bone + 0xA4)? });
            out.names.push(name);
        }
        let mut known = HashMap::<Joint, u16>::new();
        let (shapes, mut corners) = (list(d, o + 0xC4)?, 0);
        for mesh in list(d, o + 0xB4)? {
            let (shape, paint) = (*shapes.get(number(d, mesh + 0x18)?)?, number(d, mesh + 0x1C)?);
            let into = out.corners.get_mut(paint)?;
            if !out.order.contains(&paint) { out.order.push(paint); }
            out.materials[paint].turn = *d.get(mesh + 0x25)?;
            let buffer = *list(d, shape + 0x38)?.first()?;
            let (bytes, from, step) = (u32_at(d, buffer + 0x14)? as usize, to(d, buffer + 0x18)?, number(d, buffer + 0x24)?);
            let mut fields = HashMap::new();
            for f in list(d, buffer + 0x28)? {
                fields.insert(u32_at(d, f + 4)?, Field { kind: u32_at(d, f + 0x24)?, count: number(d, f + 0x28)?, scale: float(d, f + 0x2C)?, at: number(d, f + 0x30)? });
            }
            // The game draws its dark line only around what has normals: a wall of fire has none.
            out.materials[paint].lined |= fields.contains_key(&NORMAL);
            for part in list(d, shape + 0x2C)? {
                let held = number(d, part)?;
                let held: Vec<usize> = if held == 0 { vec![0] } else { let at = to(d, part + 4)?; (0..held).map(|i| number(d, at + 4 * i)).collect::<Option<_>>()? };
                let soft = u32_at(d, part + 8)? == 2;
                let mut corner = |i: usize| -> Option<(u16, Corner)> {
                    if step == 0 || (i + 1).checked_mul(step)? > bytes { return None; }
                    let c = from.checked_add(i.checked_mul(step)?)?;
                    let joint = if soft {
                        let indices = match fields.get(&BONES) { Some(f) => Some(f.read::<4>(d, c)?), None => None };
                        let shares = match fields.get(&SHARES) { Some(f) => Some(f.read::<4>(d, c)?), None => None };
                        blended_joint(&held, indices, shares, out.bones.len())?
                    } else {
                        if held[0] >= out.bones.len() { return None; }
                        Joint::Rigid(held[0])
                    };
                    let n = if let Some(&j) = known.get(&joint) { j } else {
                        let n = u16::try_from(out.joints.len()).ok()?;
                        known.insert(joint.clone(), n);
                        out.joints.push(joint);
                        n
                    };
                    let [u, v] = fields.get(&ON_TEXTURE)?.read(d, c)?;
                    Some((n, Corner { at: fields.get(&PLACE)?.read(d, c)?,
                        normal: fields.get(&NORMAL).map_or(Some([0., 1., 0.]), |f| f.read(d, c))?,
                        uv: [u, 1. - v], colour: fields.get(&COLOUR).and_then(|f| f.read::<3>(d, c)).map(|rgb| rgb.map(|v| (v.clamp(0., 1.) * 255.).round() as u8)) }))
                };
                for face in list(d, part + 12)? {
                    for run in list(d, face)? {
                        let (wide, size, at) = (u32_at(d, run)? == 0x1403, u32_at(d, run + 8)? as usize, to(d, run + 12)?);
                        let names: Vec<usize> = d.get(at..at.checked_add(size)?)?.chunks_exact(if wide { 2 } else { 1 }).map(|c| c.iter().rev().fold(0, |n, &b| n << 8 | b as usize)).collect();
                        let triangles: Vec<[usize; 3]> = match d.get(run + 4)? {
                            0 => names.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(),
                            1 => names.windows(3).enumerate().map(|(i, t)| if i % 2 == 0 { [t[0], t[1], t[2]] } else { [t[1], t[0], t[2]] }).collect(),
                            _ => return None,
                        };
                        corners += 3 * triangles.len();
                        if corners > MOST_CORNERS {
                            return None;
                        }
                        for &i in triangles.as_flattened() {
                            into.push(corner(i)?);
                        }
                    }
                }
            }
        }
        Some(out)
    }
    pub fn joints(&self) -> usize { self.joints.len() }

    /// Some of its parts always face the camera.
    pub fn faces_eye(&self) -> bool { self.bones.iter().any(|b| b.faces != 0) }

    pub fn stand(&self, pose: &HashMap<String, Matrix>, eye: Option<&Eye>) -> Option<super::nitro::Stance> {
        let mut world = Vec::with_capacity(self.bones.len());
        let mut seen = Vec::with_capacity(self.bones.len());
        let mut moved_by = Vec::with_capacity(self.bones.len());
        for (bone, name) in self.bones.iter().zip(&self.names) {
            let own = pose.get(name).unwrap_or(&bone.local);
            let at = if let Some(parent) = bone.parent { then(own, world.get(parent)?) } else { *own };
            world.push(at);
            // Only what the node itself holds is turned: the nodes under it stand as if it were not (the lightning of
            // "Blizzard éternel", measured on films of the game).
            let at = match eye { Some(eye) if bone.faces != 0 => eye.faced(bone.faces, &at), _ => at };
            seen.push(at);
            moved_by.push(then(&bone.inverse, &at));
        }
        let joints = self.joints.iter().map(|joint| match joint {
            Joint::Rigid(n) => seen.get(*n).copied(),
            Joint::Blended(bones) => {
                let mut mixed = [[0.; 3]; 4];
                for &(bone, share) in bones {
                    for (m, v) in mixed.as_flattened_mut().iter_mut().zip(moved_by.get(bone)?.as_flattened()) {
                        *m += v * f32::from_bits(share);
                    }
                }
                Some(mixed)
            }
        }).collect();
        Some(super::nitro::Stance { joints, world })
    }
}

/// A model standing in one pose. Figures and animated scenes use identical bindings.
pub fn model(d: &[u8], pose: &HashMap<String, Matrix>) -> Option<Model> {
    let rig = Rig::read(d)?;
    let stance = rig.stand(pose, None)?;
    let corners = rig.corners.iter().map(|mesh| mesh.iter().map(|(j, c)| {
        Some(c.carried(stance.joints.get(*j as usize)?.as_ref()?))
    }).collect::<Option<Vec<_>>>()).collect::<Option<Vec<_>>>()?;
    Some(Model { materials: rig.materials, corners, nodes: rig.names, world: stance.world })
}

/// Where each node of a skeleton stands from the one above it, at a frame of a movement. A movement may say only
/// how a node turns, where it is or how big: `rest`, its model, says the others.
pub(super) fn pose(d: &[u8], frame: usize, rest: Option<&Rig>) -> Option<HashMap<String, Matrix>> {
    let moves = content(d, MOVES)?.first()?.1;
    let kept = |node: usize, which: usize, wide: usize| -> Option<Option<Vec<f32>>> {
        if u32_at(d, node + 12 + 4 * which)? == 0 { return Some(None); }
        let c = to(d, node + 12 + 4 * which)?;
        // One for the whole movement, or one a frame, each with a word after it.
        let (still, last) = (u32_at(d, c + 12)? != 0, float(d, c + 4)? as usize);
        let i = if still { 0 } else { frame.min(last) };
        (0..wide).map(|k| float(d, c + 16 + 4 * ((wide + 1) * i + k))).collect::<Option<_>>().map(Some)
    };
    records(d, to(d, moves + 0x1C)?)?
        .into_iter()
        .map(|(name, node)| {
            let own = rest.and_then(|r| r.names.iter().position(|n| *n == name).map(|i| r.bones[i].local)).unwrap_or(STILL);
            if u32_at(d, node + 8)? == SEPARATE { return Some((name, separate(d, node, frame as f32, &own)?)); }
            let (turn, place, scale) = (kept(node, 0, 4)?, kept(node, 1, 3)?, kept(node, 2, 3)?);
            let size: [f32; 3] = std::array::from_fn(|i| own[i].iter().map(|v| v * v).sum::<f32>().sqrt());
            let axes = match turn.as_deref() {
                Some(&[x, y, z, w]) => [
                    [1. - 2. * (y * y + z * z), 2. * (x * y + z * w), 2. * (x * z - y * w)],
                    [2. * (x * y - z * w), 1. - 2. * (x * x + z * z), 2. * (y * z + x * w)],
                    [2. * (x * z + y * w), 2. * (y * z - x * w), 1. - 2. * (x * x + y * y)],
                ],
                _ => std::array::from_fn(|i| own[i].map(|v| if size[i] > 0. { v / size[i] } else { 0. })),
            };
            let row = |i: usize| axes[i].map(|v| v * scale.as_ref().map_or(size[i], |s| s[i]));
            Some((name, [row(0), row(1), row(2), place.map_or(own[3], |p| [p[0], p[1], p[2]])]))
        })
        .collect()
}

/// The kind of a node's movement whose nine numbers each have a channel of their own (the breath of "Protecto-bulle").
const SEPARATE: u32 = 5;

/// Where such a node stands: its size, its turns around its three axes, its place. Each may be one number, a channel,
/// or left to the model.
fn separate(d: &[u8], node: usize, frame: f32, own: &Matrix) -> Option<Matrix> {
    let flags = u32_at(d, node)?;
    // The seventh of the ten is not used.
    let of = |i: usize, rest: f32| -> Option<f32> {
        if flags >> (16 + i) & 1 == 1 { return Some(rest); }
        Some(CameraChannel::read(d, node + 12 + 4 * i, flags >> (6 + i) & 1 == 1)?.at(frame))
    };
    let size: [f32; 3] = std::array::from_fn(|i| own[i].iter().map(|v| v * v).sum::<f32>().sqrt());
    let axis = |i: usize| own[i].map(|v| if size[i] > 0. { v / size[i] } else { 0. });
    let (x, y, z) = (axis(0), axis(1), axis(2));
    let (a, b, c) = (of(3, y[2].atan2(z[2]))?, of(4, (-x[2]).clamp(-1., 1.).asin())?, of(5, x[1].atan2(x[0]))?);
    let ((sa, ca), (sb, cb), (sc, cc)) = (a.sin_cos(), b.sin_cos(), c.sin_cos());
    let turned = [[cb * cc, cb * sc, -sb], [sa * sb * cc - ca * sc, sa * sb * sc + ca * cc, sa * cb], [ca * sb * cc + sa * sc, ca * sb * sc - sa * cc, ca * cb]];
    // Left alone, the model's own turn stays exactly as it is.
    let turned = if flags >> 19 & 7 == 7 { [x, y, z] } else { turned };
    let mut out = [[0.; 3]; 4];
    for i in 0..3 {
        let grown = of(i, size[i])?;
        out[i] = turned[i].map(|v| v * grown);
        out[3][i] = of(7 + i, own[3][i])?;
    }
    Some(out)
}

/// A scalar animation channel is constant or uses sampled float keys (linear or step).
/// Unsupported or malformed
/// formats return None rather than fabricating a movement.
#[derive(Clone, Debug)]
pub(super) enum CameraChannel {
    Constant(f32),
    Keys(Vec<(f32, f32)>),
    Steps(Vec<(f32, f32)>),
}

/// The keys of a part written another way, if it is one: 0xE4, lines between keys of 32 bits; 0xA8, 0x88 and 0x68, curves
/// between keys of 32, 48 and 96 bits, given here at each frame.
fn other_keys(d: &[u8], part: usize) -> Option<Option<Vec<(f32, f32)>>> {
    let (kind, count) = (u32_at(d, part + 8)?, number(d, part + 12)?);
    if !matches!(kind, 0x68 | 0x88 | 0xA8 | 0xE4) { return Some(None); }
    if count == 0 || count > MOST { return None; }
    let begins = float(d, part)?;
    // Keys of 96 bits are as they are; the others have a scale.
    let [scale, least, pace] = if kind == 0x68 { [1., 0., 1.] } else { [float(d, part + 0x14)?, float(d, part + 0x18)?, float(d, part + 0x1C)?] };
    if ![begins, scale, least, pace].iter().all(|v| v.is_finite()) { return None; }
    if kind == 0xE4 {
        let keys: Vec<_> = (0..count).map(|i| u32_at(d, part + 0x20 + 4 * i).map(|w| (begins + (w & 0xFFF) as f32 * pace, (w >> 12) as f32 * scale + least))).collect::<Option<_>>()?;
        return (keys.windows(2).all(|k| k[0].0 < k[1].0) && keys.iter().all(|k| k.1.is_finite())).then_some(Some(keys));
    }
    // The frame, the value, how much it changes in a frame: on 48 bits, in 32nds and in 256ths; on 32, whole and in 32nds.
    let keys: Vec<[f32; 3]> = (0..count).map(|i| {
        if kind == 0x68 {
            let of = |k: usize| float(d, part + 0x14 + 12 * i + 4 * k);
            return Some([begins + of(0)?, of(1)?, of(2)?]);
        }
        if kind == 0xA8 {
            let w = u32_at(d, part + 0x20 + 4 * i)?;
            return Some([begins + (w & 0xFF) as f32 * pace, (w >> 8 & 0xFFF) as f32 * scale + least, (w as i32 >> 20) as f32 / 32.]);
        }
        let half = |k: usize| super::u16_at(d, part + 0x20 + 6 * i + 2 * k);
        Some([begins + half(0)? as f32 / 32. * pace, half(1)? as f32 * scale + least, half(2)? as i16 as f32 / 256.])
    }).collect::<Option<_>>()?;
    let (first, last) = (keys[0], keys[count - 1]);
    if !keys.as_flattened().iter().all(|v| v.is_finite()) || last[0] - first[0] > MOST as f32 || keys.windows(2).any(|k| k[0][0] >= k[1][0]) { return None; }
    let mut out = vec![];
    for k in keys.windows(2) {
        let ([a, v, rise], [b, w, fall]) = (k[0], k[1]);
        let long = b - a;
        for n in 0..long.ceil() as usize {
            let t = n as f32 / long;
            let curve = (1. + 2. * t) * (1. - t) * (1. - t) * v + t * (1. - t) * (1. - t) * long * rise + t * t * (3. - 2. * t) * w + t * t * (t - 1.) * long * fall;
            out.push((a + n as f32, curve));
        }
    }
    out.push((last[0], last[1]));
    out.iter().all(|k| k.1.is_finite()).then_some(Some(out))
}

impl CameraChannel {
    fn read(d: &[u8], at: usize, constant: bool) -> Option<Self> {
        if constant { return Some(Self::Constant(float(d, at)?)); }
        let group = to(d, at)?;
        if number(d, group + 0x10)? == 1 {
            if let Some(keys) = other_keys(d, to(d, group + 0x14)?)? { return Some(Self::Keys(keys)); }
        }
        let parts = (0..number(d, group + 0x10)?).map(|i| {
            let part = to(d, group + 0x14 + 4 * i)?;
            Some((part, float(d, part)?, u32_at(d, part + 8).filter(|kind| matches!(kind, 0xC0 | 0xC4))? == 0xC0))
        }).collect::<Option<Vec<_>>>()?;
        let (mut keys, steps) = (Vec::<(f32, f32)>::new(), parts.iter().all(|p| p.2));
        // Each part counts from its own beginning.
        for (part, begins, jumps) in parts {
            for i in 0..number(d, part + 12)? {
                let at = part + 0x14 + 8 * i;
                let (frame, value) = (begins + float(d, at)?, float(d, at + 4)?);
                if let Some(&(before, held)) = keys.last() {
                    if before > frame { return None; }
                    if before == frame {
                        keys.pop();
                    } else if jumps && !steps && before < frame - JUMP {
                        // Among parts that glide, what jumps holds its value until just before.
                        keys.push((frame - JUMP, held));
                    }
                }
                keys.push((frame, value));
                if keys.len() > 2 * MOST { return None; }
            }
        }
        if keys.is_empty() { return None; }
        Some(if steps { Self::Steps(keys) } else { Self::Keys(keys) })
    }

    fn at(&self, frame: f32) -> f32 {
        match self {
            Self::Constant(v) => *v,
            Self::Steps(keys) => keys[keys.partition_point(|&(f, _)| f <= frame).saturating_sub(1)].1,
            Self::Keys(keys) => {
                let i = keys.partition_point(|&(f, _)| f < frame);
                if i == 0 { return keys[0].1; }
                if i == keys.len() { return keys[i - 1].1; }
                let ((a, v), (b, w)) = (keys[i - 1], keys[i]);
                v + (w - v) * (frame - a) / (b - a)
            }
        }
    }
}

/// Animated material channels target a named material. The absent flags are independent
/// of the constant flags; an absent component must preserve the material's original value.
#[derive(Default)]
pub(super) struct MaterialTrack {
    diffuse: [Option<CameraChannel>; 4],
    constant: [Option<CameraChannel>; 4],
    scale: [Option<CameraChannel>; 2],
    rotate: [Option<CameraChannel>; 2],
    translate: [Option<CameraChannel>; 2],
    pattern: Vec<(f32, String)>,
}

fn channels<const N: usize>(d: &[u8], at: usize) -> Option<[Option<CameraChannel>; N]> {
    let flags = u32_at(d, at)?;
    (0..N).map(|i| {
        if flags & (1 << (i + N)) != 0 { Some(None) }
        else { Some(Some(CameraChannel::read(d, at + 12 + i * 4, flags & (1 << i) != 0)?)) }
    }).collect::<Option<Vec<_>>>()?.try_into().ok()
}

/// Texture pattern curves hold indices into a local list of texture references; the
/// keys are step changes, not interpolated colours.
fn texture_pattern(d: &[u8], e: usize) -> Option<Vec<(f32, String)>> {
    let count = number(d, e + 16)?;
    if count == 0 { return Some(vec![]); }
    let table = to(d, e + 20)?;
    let names = (0..count).map(|i| text(d, to(d, to(d, table + 4 * i)? + 0x18)?))
        .collect::<Option<Vec<_>>>()?;
    let group = to(d, e + 12)?;
    if u32_at(d, group + 0x0C)? != 4 || u32_at(d, group + 0x10)? != 1 { return None; }
    let segment = to(d, group + 0x14)?;
    if u32_at(d, segment + 8)? != 0xC0 { return None; }
    let keys = (0..number(d, segment + 12)?).map(|i| {
        let at = segment + 0x14 + 8 * i;
        let index = float(d, at + 4)?;
        if index < 0. || index.fract() != 0. { return None; }
        Some((float(d, at)?, names.get(index as usize)?.clone()))
    }).collect::<Option<Vec<_>>>()?;
    if keys.windows(2).any(|p| p[0].0 >= p[1].0) { return None; }
    Some(keys)
}

impl MaterialTrack {
    pub fn read(files: &[&[u8]]) -> Option<HashMap<String, Self>> {
        let mut out = HashMap::<String, Self>::new();
        for d in files.iter().filter(|d| d.starts_with(b"BMA0") || d.starts_with(b"BTA0") || d.starts_with(b"BTP0")) {
            for (_, anim) in content(d, 10)? {
                // A movement may move nothing: the effect is then as its model says.
                if u32_at(d, anim + 0x18)? == 0 { continue; }
                for (target, e) in records(d, to(d, anim + 0x1C)?)? {
                    let Some((name, field)) = target.strip_prefix("Materials[\"").and_then(|n| n.split_once("\"].")) else { continue; };
                    let track = out.entry(name.into()).or_default();
                    match (field, u32_at(d, e + 8)?) {
                        ("MaterialColor.Diffuse", 6) => track.diffuse = channels(d, e)?,
                        ("MaterialColor.Constant0", 6) => track.constant = channels(d, e)?,
                        ("TextureCoordinators[0].Scale", 3) => track.scale = channels(d, e)?,
                        ("TextureCoordinators[0].Rotate", 3) => track.rotate = channels(d, e)?,
                        ("TextureCoordinators[0].Translate", 3) => track.translate = channels(d, e)?,
                        ("TextureMappers[0].Texture", 7) => track.pattern = texture_pattern(d, e)?,
                        _ => {}
                    }
                }
            }
        }
        Some(out)
    }

    pub fn picture(&self, frame: f32) -> Option<&str> {
        let i = self.pattern.partition_point(|(at, _)| *at <= frame);
        self.pattern.get(i.saturating_sub(1)).map(|(_, n)| n.as_str())
    }

    pub fn pictures(&self) -> impl Iterator<Item = &str> {
        self.pattern.iter().map(|(_, n)| n.as_str())
    }

    pub fn at(&self, frame: f32, material: &Material) -> ([f32; 4], super::nitro::Placed) {
        let mut colour = material.colour;
        for (i, c) in colour.iter_mut().enumerate() {
            if let Some(v) = &self.diffuse[i] { *c = v.at(frame).clamp(0., 1.); }
            if let Some(v) = &self.constant[i] { *c *= v.at(frame).clamp(0., 1.); }
        }
        let mut placed = material.placed;
        if [&self.scale[0], &self.scale[1], &self.translate[0], &self.translate[1], &self.rotate[0]].iter().any(|c| c.is_some()) {
            // What the movement leaves out keeps the material's own number.
            let own = [placed.by[0] / placed.scale[0], (placed.by[1] - 1.) / placed.scale[1] + 1.].map(|v| if v.is_finite() { v } else { 0. });
            let now = |c: &[Option<CameraChannel>; 2], own: [f32; 2]| std::array::from_fn(|i| c[i].as_ref().map_or(own[i], |v| v.at(frame)));
            let angle = self.rotate[0].as_ref().map_or(placed.turn[0].atan2(placed.turn[1]), |v| v.at(frame));
            placed = laid(now(&self.scale, placed.scale), angle, now(&self.translate, own));
        }
        (colour, placed)
    }
}

/// The camera animation stores its eye's translation, target, and upward vector separately:
/// unlike a player animation (list 9), it lives in the camera-animation list (12).
pub(super) struct CameraTrack {
    pub frames: usize,
    eye: [CameraChannel; 3],
    target: [CameraChannel; 3],
    up: [CameraChannel; 3],
}

impl CameraTrack {
    pub fn read(d: &[u8]) -> Option<Self> {
        let anim = content(d, CAMERA_MOVES)?.first()?.1;
        let frames = float(d, anim + 0x14)? as usize;
        if frames == 0 || frames > MOST { return None; }
        let elements = records(d, to(d, anim + 0x1C)?)?;
        let get = |name| elements.iter().find(|(n, _)| n == name).map(|&(_, o)| o);
        let channels = |o: usize, first: usize, bit: usize| {
            let flags = u32_at(d, o)?;
            (0..3).map(|i| CameraChannel::read(d, o + first + i * 4, flags & (1 << (bit + i)) != 0))
                .collect::<Option<Vec<_>>>()?.try_into().ok()
        };
        let (eye, target, up) = (get("Transform")?, get("ViewUpdater.TargetPosition")?, get("ViewUpdater.UpwardVector")?);
        if u32_at(d, eye + 8)? != 5 || u32_at(d, target + 8)? != 4 || u32_at(d, up + 8)? != 4 { return None; }
        Some(Self { frames, eye: channels(eye, 0x28, 13)?, target: channels(target, 12, 0)?, up: channels(up, 12, 0)? })
    }

    pub fn at(&self, frame: f32) -> [[f32; 3]; 3] {
        let f = frame.clamp(0., self.frames.saturating_sub(1) as f32);
        [&self.eye, &self.target, &self.up].map(|axis| std::array::from_fn(|i| axis[i].at(f)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(d: &mut [u8], at: usize, v: u32) {
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// A file with one texture of 8 × 8, all of the same colour but its second point.
    fn file() -> Vec<u8> {
        let mut d = vec![0; 0x300];
        d[0x80..0x84].copy_from_slice(b"CGFX");
        let entry = 0x80 + 28 + 8 * TEXTURES;
        put(&mut d, entry, 1);
        put(&mut d, entry + 4, (0x100 - entry - 4) as u32);
        d[0x100..0x104].copy_from_slice(b"DICT");
        put(&mut d, 0x108, 1);
        put(&mut d, 0x100 + 12 + 16 + 8, (0x200 - 0x124) as u32);
        put(&mut d, 0x100 + 12 + 16 + 12, (0x140 - 0x128) as u32);
        d[0x200..0x205].copy_from_slice(b"uni00");
        for (at, v) in [(0x18, 8), (0x1C, 8), (0x34, RGB5A1), (0x38, 0x48)] {
            put(&mut d, 0x140 + at, v);
        }
        put(&mut d, 0x140 + 0x38 + 0x48 + 12, 0x280 - (0x140 + 0x38 + 0x48 + 12));
        for i in 0..64 {
            d[0x280 + 2 * i..0x282 + 2 * i].copy_from_slice(&(if i == 1 { 0u16 } else { 31 << 11 | 1 }).to_le_bytes());
        }
        d
    }

    #[test]
    fn reads_a_texture_and_changes_its_colours() {
        let t = textures(&file(), &[]).unwrap();
        let p = &t["uni00"];
        assert_eq!((p.width, p.height), (8, 8));
        assert_eq!((&p.rgba[..4], &p.rgba[4..8]), (&[255, 0, 0, 255][..], &[0, 0, 0, 0][..]));
        assert_eq!(textures(&file(), &[(31, 31 << 10)]).unwrap()["uni00"].rgba[..4], [0, 0, 255, 255]);
    }

    #[test]
    fn reads_translucent_effect_texture_and_camera_channel() {
        let mut d = file();
        put(&mut d, 0x140 + 0x34, RGBA4);
        d[0x280..0x282].copy_from_slice(&0xF84Au16.to_le_bytes());
        assert_eq!(&textures(&d, &[]).unwrap()["uni00"].rgba[..4], &[255, 136, 68, 170]);
        let curve = CameraChannel::Keys(vec![(0., 2.), (2., 6.)]);
        assert_eq!(curve.at(1.), 4.);
        assert_eq!(curve.at(-1.), 2.);
        assert_eq!(curve.at(3.), 6.);
    }

    #[test]
    fn soft_skin_can_use_implicit_palette_indices_and_single_bone_weights() {
        assert_eq!(blended_joint(&[13, 10], None, Some([0.5, 0.5, 0., 0.]), 20),
            Some(Joint::Blended(vec![(13, 0.5f32.to_bits()), (10, 0.5f32.to_bits())])));
        assert_eq!(blended_joint(&[10], None, None, 20), Some(Joint::Blended(vec![(10, 1f32.to_bits())])));
        assert!(blended_joint(&[13, 10], None, None, 20).is_none());
        assert!(blended_joint(&[10], None, Some([0., 1., 0., 0.]), 20).is_none());
        assert!(blended_joint(&[10], Some([0.5, 0., 0., 0.]), Some([1., 0., 0., 0.]), 20).is_none());
    }

    #[test]
    fn rig_blends_bones_and_keeps_rigid_vertices() {
        let translated = |x: f32| { let mut m = STILL; m[3][0] = x; m };
        let rig = Rig { materials: vec![], order: vec![], paints: vec![], corners: vec![],
            names: vec!["root".into(), "child".into()],
            bones: vec![Bone { parent: None, faces: 0, local: STILL, inverse: STILL },
                Bone { parent: Some(0), faces: 0, local: translated(2.), inverse: translated(-2.) }],
            joints: vec![Joint::Rigid(1), Joint::Blended(vec![(0, 0.25f32.to_bits()), (1, 0.75f32.to_bits())])] };
        let rest = rig.stand(&HashMap::new(), None).unwrap();
        assert_eq!(rest.joints, vec![Some(translated(2.)), Some(STILL)]);
        let pose = HashMap::from([("root".into(), translated(4.)), ("child".into(), translated(6.))]);
        let moved = rig.stand(&pose, None).unwrap();
        assert_eq!(moved.joints, vec![Some(translated(10.)), Some(translated(7.))]);
    }

    #[test]
    fn a_node_turns_to_the_eye_without_those_under_it() {
        let bone = |parent, faces, x: f32| { let mut local = STILL; local[3][0] = x; Bone { parent, faces, local, inverse: STILL } };
        let rig = Rig { materials: vec![], order: vec![], paints: vec![], corners: vec![], names: vec!["light".into(), "spark".into()],
            bones: vec![bone(None, 2, 0.), bone(Some(0), 0, 3.)], joints: vec![Joint::Rigid(0), Joint::Rigid(1)] };
        assert!(rig.faces_eye());
        // The eye is on the right: what looked toward +z looks toward +x, its top still up.
        let eye = Eye { axes: [[0., 0., -1.], [0., 1., 0.], [1., 0., 0.]], at: [10., 0., 0.] };
        let seen = rig.stand(&HashMap::new(), Some(&eye)).unwrap().joints;
        assert_eq!(seen[0], Some([[0., 0., -1.], [0., 1., 0.], [1., 0., 0.], [0., 0., 0.]]));
        let mut spark = STILL;
        spark[3][0] = 3.;
        assert_eq!(seen[1], Some(spark));
    }

    #[test]
    fn a_node_moved_number_by_number_keeps_what_the_movement_leaves_out() {
        let mut d = vec![0; 0x40];
        // Its height is twice, it is a quarter turned around z, it goes to 7 in x: the rest is the model's.
        put(&mut d, 0, (0x3FF & !(1 << 1 | 1 << 5 | 1 << 7)) << 16 | 0x3FF << 6);
        put(&mut d, 12 + 4, 2f32.to_bits());
        put(&mut d, 12 + 20, std::f32::consts::FRAC_PI_2.to_bits());
        put(&mut d, 12 + 28, 7f32.to_bits());
        let own = [[3., 0., 0.], [0., 1., 0.], [0., 0., 1.], [1., 2., 4.]];
        let near = |a: Matrix, b: Matrix| a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-5);
        assert!(near(separate(&d, 0, 0., &own).unwrap(), [[0., 3., 0.], [-2., 0., 0.], [0., 0., 1.], [7., 2., 4.]]));
        // Nothing said: as the model, turned any way.
        put(&mut d, 0, 0x3FF << 16);
        let (s, c) = 0.5f32.sin_cos();
        let own = [[c, 0., -s], [0., 2., 0.], [s, 0., c], [1., 2., 4.]];
        assert!(near(separate(&d, 0, 0., &own).unwrap(), own));
    }

    #[test]
    fn keys_on_fewer_bits_are_read() {
        let part = |kind: u32, count: u32, scale: f32, least: f32, words: &[u32]| {
            let mut d = vec![0; 0x80];
            put(&mut d, 0, 4);
            put(&mut d, 4 + 0x10, 1);
            put(&mut d, 4 + 0x14, 0x40 - (4 + 0x14));
            for (i, w) in [0, 0, kind, count, 0, scale.to_bits(), least.to_bits(), 1f32.to_bits()].iter().chain(words).enumerate() { put(&mut d, 0x40 + 4 * i, *w); }
            CameraChannel::read(&d, 0, false)
        };
        // Lines: 1 at frame 0, 5 at frame 2.
        let lines = part(0xE4, 2, 2., 1., &[0, 2 << 12 | 2]).unwrap();
        assert_eq!([0., 1., 2., 9.].map(|f| lines.at(f)), [1., 3., 5., 5.]);
        // A curve from 0 to 4 in 4 frames, flat at both ends: half-way at the middle, and slow at first.
        let curve = part(0x88, 2, 1., 0., &[0, 128 << 16, 4]).unwrap();
        assert_eq!([0., 1., 2., 4.].map(|f| curve.at(f)), [0., 0.625, 2., 4.]);
        let short = part(0xA8, 2, 1., 0., &[0, 4 << 8 | 4]).unwrap();
        assert_eq!([0., 1., 2., 4.].map(|f| short.at(f)), [0., 0.625, 2., 4.]);
        // On 96 bits, the keys begin where the others have their scale: here 3 at frame 0, then 1 at frame 1.
        let wide = part(0x68, 2, 0., 3., &[1f32.to_bits(), 1f32.to_bits(), 0]).unwrap();
        assert_eq!([0., 1.].map(|f| wide.at(f)), [3., 1.]);
        assert!(part(0x80, 1, 1., 0., &[0]).is_none());
        assert!(part(0xE4, 2, 1., 0., &[1, 1]).is_none());
    }

    #[test]
    fn material_tracks_preserve_missing_channels() {
        let mut d = vec![0; 28];
        put(&mut d, 0, 0x78); // RGB absent; alpha constant
        put(&mut d, 24, 0.5f32.to_bits());
        let track = MaterialTrack { constant: channels(&d, 0).unwrap(), ..Default::default() };
        let material = Material { colour: [0.2, 0.4, 0.6, 1.], ..Default::default() };
        assert_eq!(track.at(5., &material).0, [0.2, 0.4, 0.6, 0.5]);
    }

    #[test]
    fn the_parts_of_a_channel_count_from_their_own_beginning() {
        // It glides from 0 to 0 over frames 0 to 2, jumps to 1 at frame 3, then glides down from frame 4.
        let parts: [(f32, u32, &[(f32, f32)]); 3] = [(0., 0xC4, &[(0., 0.), (2., 0.)]), (2., 0xC0, &[(0., 0.), (1., 1.)]), (4., 0xC4, &[(0., 1.), (2., 0.)])];
        let mut d = vec![0; 0x200];
        put(&mut d, 0, 4);
        put(&mut d, 4 + 0x10, 3);
        for (n, (begins, kind, keys)) in parts.into_iter().enumerate() {
            let at = 0x40 + 0x40 * n;
            put(&mut d, 4 + 0x14 + 4 * n, (at - (4 + 0x14 + 4 * n)) as u32);
            put(&mut d, at, begins.to_bits());
            put(&mut d, at + 8, kind);
            put(&mut d, at + 12, keys.len() as u32);
            for (i, &(frame, value)) in keys.iter().enumerate() {
                put(&mut d, at + 0x14 + 8 * i, frame.to_bits());
                put(&mut d, at + 0x18 + 8 * i, value.to_bits());
            }
        }
        let channel = CameraChannel::read(&d, 0, false).unwrap();
        assert_eq!([0., 2., 2.9, 3., 4., 5., 9.].map(|f| channel.at(f)), [0., 0., 0., 1., 1., 0.5, 0.]);
    }

    #[test]
    fn a_texture_is_laid_from_the_bottom() {
        let still = laid([1., 1.], 0., [0., 0.]);
        assert_eq!((still.scale, still.turn, still.by), ([1., 1.], [0., 1.], [0., 0.]));
        // Twice as big: its bottom stays at the bottom.
        assert_eq!(laid([2., 2.], 0., [0.25, 0.]).by, [0.5, -1.]);
    }

    #[test]
    fn etc_blocks_keep_the_alpha_channel() {
        let colour = 0xF000000000000000u64;
        let mut encoded = vec![];
        for _ in 0..4 {
            encoded.extend_from_slice(&0xFu64.to_le_bytes());
            encoded.extend_from_slice(&colour.to_le_bytes());
        }
        let rgba = etc_texture(&encoded, 8, 8, true).unwrap();
        assert_eq!(rgba.len(), 8 * 8 * 4);
        assert_eq!(&rgba[..4], &[255, 2, 2, 255]);
        assert_eq!(rgba[7], 0);
        assert_eq!(rgba[4 * 4 + 3], 255);
        assert!(etc_texture(&encoded[..63], 8, 8, true).is_none());
    }

    #[test]
    fn a_file_cut_or_false_gives_nothing() {
        let whole = file();
        for end in 0..whole.len() {
            assert!(textures(&whole[..end], &[]).is_none(), "{end}");
        }
        for at in 0x80..0x240 {
            let mut d = whole.clone();
            d[at] ^= 0xFF;
            let _ = (textures(&d, &[]), model(&d, &HashMap::new()), pose(&d, 0, None));
        }
    }
}
