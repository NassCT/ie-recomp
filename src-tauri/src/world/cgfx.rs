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
const RGB5A1: u32 = 2;
const RGBA4: u32 = 4;
const CAMERA_MOVES: usize = 12;
/// The fields of a corner.
const PLACE: u32 = 0;
const NORMAL: u32 = 1;
const ON_TEXTURE: u32 = 4;
const BONES: u32 = 7;
const SHARES: u32 = 8;
/// More than any player's file has.
const MOST: usize = 4096;
const MOST_TEXTURES: usize = 32;
const LONGEST_NAME: usize = 64;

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

/// The textures of a file, `skin`: colours to change (from, to).
pub fn textures(d: &[u8], skin: &[(u16, u16)]) -> Option<HashMap<String, Picture>> {
    content(d, TEXTURES)?
        .into_iter()
        .take(MOST_TEXTURES)
        .map(|(name, o)| {
            let (height, width) = (number(d, o + 0x18)?, number(d, o + 0x1C)?);
            let format = u32_at(d, o + 0x34)?;
            if !matches!(format, RGB5A1 | RGBA4) || width == 0 || height == 0 || width % 8 != 0 || height % 8 != 0 || width.max(height) > 1024 {
                return None;
            }
            let from = to(d, to(d, o + 0x38)? + 12)?;
            let points = d.get(from..from + width * height * 2)?;
            let mut rgba = vec![0; width * height * 4];
            for (i, p) in points.chunks_exact(2).enumerate() {
                // Squares of 8 points, and in them the bits of across and down in turn.
                let part = |s: usize| (i >> s & 1) | (i >> (s + 2) & 1) << 1 | (i >> (s + 4) & 1) << 2;
                let (x, y) = (i / 64 % (width / 8) * 8 + part(0), i / 64 / (width / 8) * 8 + part(1));
                let v = u16::from_le_bytes([p[0], p[1]]);
                let pixel = if format == RGBA4 {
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

/// A model standing in a pose: where the nodes stand from the one above them, by name.
pub fn model(d: &[u8], pose: &HashMap<String, Matrix>) -> Option<Model> {
    let o = content(d, MODELS)?.first()?.1;
    // A material refers to its texture by name. Player materials also encode the name in
    // their own label, but effects do not (and the texture names may contain underscores).
    let materials: Vec<Material> = records(d, to(d, o + 0xC0)?)?.into_iter().map(|(name, mat)| Material {
        texture: to(d, mat + 0x3A0).and_then(|at| text(d, at)).filter(|n| !n.is_empty())
            .unwrap_or_else(|| name.split('_').next().unwrap_or_default().to_string()),
        ..Default::default()
    }).collect();
    let mut out = Model { corners: vec![vec![]; materials.len()], materials, nodes: vec![], world: vec![] };
    // How far each node moved from where the model was made.
    let mut moved_by = vec![];
    for (name, bone) in records(d, to(d, to(d, o + 0xE0)? + 0x1C)?)? {
        let own = pose.get(&name).copied().map_or_else(|| matrix(d, bone + 0x44), Some)?;
        let above = u32_at(d, bone + 12)? as i32;
        let world = if above < 0 { own } else { then(&own, out.world.get(above as usize)?) };
        moved_by.push(then(&matrix(d, bone + 0xA4)?, &world));
        out.nodes.push(name);
        out.world.push(world);
    }
    let (shapes, mut corners) = (list(d, o + 0xC4)?, 0);
    for mesh in list(d, o + 0xB4)? {
        let (shape, paint) = (*shapes.get(number(d, mesh + 0x18)?)?, number(d, mesh + 0x1C)?);
        let into = out.corners.get_mut(paint)?;
        let buffer = *list(d, shape + 0x38)?.first()?;
        let (bytes, from, step) = (u32_at(d, buffer + 0x14)? as usize, to(d, buffer + 0x18)?, number(d, buffer + 0x24)?);
        let mut fields = HashMap::new();
        for f in list(d, buffer + 0x28)? {
            fields.insert(u32_at(d, f + 4)?, Field { kind: u32_at(d, f + 0x24)?, count: number(d, f + 0x28)?, scale: float(d, f + 0x2C)?, at: number(d, f + 0x30)? });
        }
        for part in list(d, shape + 0x2C)? {
            let held = number(d, part)?;
            let held: Vec<usize> = if held == 0 { vec![0] } else { let at = to(d, part + 4)?; (0..held).map(|i| number(d, at + 4 * i)).collect::<Option<_>>()? };
            let soft = u32_at(d, part + 8)? == 2;
            let corner = |i: usize| -> Option<Corner> {
                let c = from + i * step;
                if (i + 1) * step > bytes {
                    return None;
                }
                // Made where the model was, and carried by several nodes; or made where its only node is.
                let by = if soft {
                    let (bones, shares) = (fields.get(&BONES)?, fields.get(&SHARES)?);
                    let mut mixed = [[0.; 3]; 4];
                    for (&bone, share) in bones.read::<4>(d, c)?.iter().zip(shares.read::<4>(d, c)?).filter(|(_, s)| *s != 0.) {
                        for (m, v) in mixed.as_flattened_mut().iter_mut().zip(moved_by.get(*held.get(bone as usize)?)?.as_flattened()) {
                            *m += v * share;
                        }
                    }
                    mixed
                } else {
                    *out.world.get(held[0])?
                };
                let [u, v] = fields.get(&ON_TEXTURE)?.read(d, c)?;
                Some(Corner { at: fields.get(&PLACE)?.read(d, c)?, normal: fields.get(&NORMAL)?.read(d, c)?, uv: [u, 1. - v], colour: None }.carried(&by))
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

/// Where each node of a skeleton stands from the one above it, at a frame of a movement.
pub fn pose(d: &[u8], frame: usize) -> Option<HashMap<String, Matrix>> {
    let moves = content(d, MOVES)?.first()?.1;
    let kept = |node: usize, which: usize, wide: usize| -> Option<Vec<f32>> {
        let c = to(d, node + 12 + 4 * which)?;
        // One for the whole movement, or one a frame, each with a word after it.
        let (still, last) = (u32_at(d, c + 12)? != 0, float(d, c + 4)? as usize);
        let i = if still { 0 } else { frame.min(last) };
        (0..wide).map(|k| float(d, c + 16 + 4 * ((wide + 1) * i + k))).collect()
    };
    records(d, to(d, moves + 0x1C)?)?
        .into_iter()
        .map(|(name, node)| {
            let (turn, place, scale) = (kept(node, 0, 4)?, kept(node, 1, 3)?, kept(node, 2, 3)?);
            let [x, y, z, w] = [turn[0], turn[1], turn[2], turn[3]];
            let axes = [
                [1. - 2. * (y * y + z * z), 2. * (x * y + z * w), 2. * (x * z - y * w)],
                [2. * (x * y - z * w), 1. - 2. * (x * x + z * z), 2. * (y * z + x * w)],
                [2. * (x * z + y * w), 2. * (y * z - x * w), 1. - 2. * (x * x + y * y)],
            ];
            let row = |i: usize| axes[i].map(|v| v * scale[i]);
            Some((name, [row(0), row(1), row(2), [place[0], place[1], place[2]]]))
        })
        .collect()
}

/// A camera channel is either constant, or sampled float keys in the only scalar curve format
/// used by the IE3 camera files (linear interpolation, one segment). Unsupported or malformed
/// formats return None rather than fabricating a movement.
#[derive(Clone, Debug)]
pub(super) enum CameraChannel {
    Constant(f32),
    Keys(Vec<(f32, f32)>),
}

impl CameraChannel {
    fn read(d: &[u8], at: usize, constant: bool) -> Option<Self> {
        if constant { return Some(Self::Constant(float(d, at)?)); }
        let group = to(d, at)?;
        if u32_at(d, group + 0x0C)? != 4 || u32_at(d, group + 0x10)? != 1 { return None; }
        let segment = to(d, group + 0x14)?;
        if u32_at(d, segment + 8)? != 0xC4 { return None; }
        let count = number(d, segment + 12)?;
        if count == 0 { return None; }
        let keys: Vec<(f32, f32)> = (0..count).map(|i| {
            let at = segment + 0x14 + 8 * i;
            Some((float(d, at)?, float(d, at + 4)?))
        }).collect::<Option<_>>()?;
        if keys.windows(2).any(|p| p[0].0 >= p[1].0) { return None; }
        Some(Self::Keys(keys))
    }

    fn at(&self, frame: f32) -> f32 {
        match self {
            Self::Constant(v) => *v,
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

/// The camera animation stores its eye's translation, target, and upward vector separately:
/// unlike a player animation (list 9), it lives in the camera-animation list (12).
/// Keep this independent of scene rendering until animated effect materials are also supported.
#[allow(dead_code)]
pub(super) struct CameraTrack {
    pub frames: usize,
    eye: [CameraChannel; 3],
    target: [CameraChannel; 3],
    up: [CameraChannel; 3],
}

#[allow(dead_code)]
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
        Some(Self { frames, eye: channels(eye, 0x28, 12)?, target: channels(target, 12, 0)?, up: channels(up, 12, 0)? })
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
    fn a_file_cut_or_false_gives_nothing() {
        let whole = file();
        for end in 0..whole.len() {
            assert!(textures(&whole[..end], &[]).is_none(), "{end}");
        }
        for at in 0x80..0x240 {
            let mut d = whole.clone();
            d[at] ^= 0xFF;
            let _ = (textures(&d, &[]), model(&d, &HashMap::new()), pose(&d, 0));
        }
    }
}
