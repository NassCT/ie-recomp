//! The 3D files of the Nintendo DS that the three games keep: models (`BMD0`), textures (`BTX0`) and
//! the movements of a skeleton (`BCA0`). Public formats, only the parts the players' models use.
//! Every read is checked: a file that is not what it says gives `None`.

use super::{u16_at, u32_at};

pub type Matrix = [[f32; 3]; 4]; // three axes, then the place: a point is a line, on the left
pub const STILL: Matrix = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0.; 3]];

fn fixed(d: &[u8], at: usize) -> Option<f32> {
    Some(u32_at(d, at)? as i32 as f32 / 4096.)
}
fn half(d: &[u8], at: usize) -> Option<f32> {
    Some(u16_at(d, at)? as i16 as f32 / 4096.)
}
fn byte(d: &[u8], at: usize) -> Option<usize> {
    d.get(at).map(|&b| b as usize)
}

/// `a`, then `b`.
pub fn then(a: &Matrix, b: &Matrix) -> Matrix {
    let mut out = [[0.; 3]; 4];
    for (i, row) in a.iter().enumerate() {
        for (j, o) in out[i].iter_mut().enumerate() {
            *o = row[0] * b[0][j] + row[1] * b[1][j] + row[2] * b[2][j] + if i == 3 { b[3][j] } else { 0. };
        }
    }
    out
}
fn turned(v: [f32; 3], m: &Matrix) -> [f32; 3] {
    std::array::from_fn(|j| v[0] * m[0][j] + v[1] * m[1][j] + v[2] * m[2][j])
}
fn moved(v: [f32; 3], m: &Matrix) -> [f32; 3] {
    let t = turned(v, m);
    std::array::from_fn(|j| t[j] + m[3][j])
}
fn scaled(k: f32) -> Matrix {
    [[k, 0., 0.], [0., k, 0.], [0., 0., k], [0.; 3]]
}

/// The start of a section of a file.
fn section(d: &[u8], name: &[u8; 4]) -> Option<usize> {
    (0..u16_at(d, 14)? as usize).filter_map(|i| u32_at(d, 16 + 4 * i)).map(|at| at as usize).find(|&at| d.get(at..at + 4) == Some(name))
}

/// The records of a list: their names and where their data is.
fn records(d: &[u8], at: usize) -> Option<Vec<(String, usize)>> {
    let rows = at + u16_at(d, at + 6)? as usize;
    let (unit, names) = (u16_at(d, rows)? as usize, rows + u16_at(d, rows + 2)? as usize);
    (0..byte(d, at + 1)?)
        .map(|i| {
            let name = d.get(names + 16 * i..names + 16 * i + 16)?;
            Some((String::from_utf8_lossy(name).trim_end_matches('\0').to_string(), rows + 4 + i * unit))
        })
        .collect()
}

/// A picture, 4 bytes a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub fn colour(c: u16) -> [u8; 3] {
    [0, 5, 10].map(|s| ((c >> s & 31) as u32 * 255 / 31) as u8)
}

/// The textures of a file, of a model or alone.
pub struct Textures<'a> {
    d: &'a [u8],
    at: usize,
    textures: Vec<(String, usize)>,
    palettes: Vec<(String, usize)>,
}

impl<'a> Textures<'a> {
    pub fn read(d: &'a [u8]) -> Option<Textures<'a>> {
        let at = section(d, b"TEX0")?;
        Some(Textures { d, at, textures: records(d, at + u16_at(d, at + 0x0E)? as usize)?, palettes: records(d, at + u32_at(d, at + 0x34)? as usize)? })
    }

    /// A texture in the colours of a palette. Only those made of blocks are not read: these models have none.
    pub fn picture(&self, texture: &str, palette: &str) -> Option<Picture> {
        let of = |list: &[(String, usize)], name: &str| list.iter().find(|(n, _)| n == name).map(|r| r.1);
        let word = u32_at(self.d, of(&self.textures, texture)?)?;
        let (width, height, clear) = (8usize << (word >> 20 & 7), 8usize << (word >> 23 & 7), word >> 29 & 1 == 1);
        let kind = word >> 26 & 7;
        let bits = match kind {
            2 => 2,
            3 => 4,
            1 | 4 | 6 => 8,
            7 => 16,
            _ => return None,
        };
        let from = self.at + u32_at(self.d, self.at + 0x14)? as usize + (word & 0xFFFF) as usize * 8;
        let points = self.d.get(from..from + width * height * bits / 8)?;
        let colours = if kind == 7 { 0 } else { self.at + u32_at(self.d, self.at + 0x38)? as usize + u16_at(self.d, of(&self.palettes, palette)?)? as usize * 8 };
        let mut rgba = Vec::with_capacity(width * height * 4);
        for i in 0..width * height {
            if kind == 7 {
                let c = u16_at(points, 2 * i)?;
                rgba.extend(colour(c));
                rgba.push(if c >> 15 == 1 { 255 } else { 0 });
                continue;
            }
            let v = points[i * bits / 8] as usize >> (i * bits % 8) & ((1 << bits) - 1);
            // Two kinds keep how clear each point is beside its colour.
            let (v, alpha) = match kind {
                1 => (v & 31, (v >> 5) * 255 / 7),
                6 => (v & 7, (v >> 3) * 255 / 31),
                _ => (v, if v == 0 && clear { 0 } else { 255 }),
            };
            rgba.extend(colour(u16_at(self.d, colours + 2 * v).unwrap_or(0)));
            rgba.push(alpha as u8);
        }
        Some(Picture { width, height, rgba })
    }
}

/// How the surface of a model is painted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Material {
    pub texture: String,
    pub palette: String,
    /// The texture is repeated, and each other time turned over, across then down.
    pub repeat: [bool; 2],
    pub flip: [bool; 2],
    pub size: [f32; 2],
    /// Its own colour and how clear it is (0 to 1).
    pub colour: [f32; 4],
    /// Which sides of its triangles are drawn: the front, the back.
    pub sides: [bool; 2],
    /// Its number on the console, where two surfaces of one number seen through are not laid over each other.
    pub number: Option<u8>,
    /// Laid whole over what is behind it, whatever its texture says (a setting of the 3DS).
    pub whole: bool,
    /// Its turn among the surfaces seen through, whichever model they are of (3DS): the lowest goes first.
    pub turn: u8,
    /// Seen through, it still hides what comes after it behind it (3DS).
    pub hides: bool,
    /// A dark line runs around it, as the game draws around the players, the ball and the effects.
    pub lined: bool,
    /// How the texture is placed: its scale, its turn (sine, cosine), its move.
    pub placed: Placed,
}

/// Where a texture is put on a surface: scale, turn (sine, cosine) and move, across then down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub scale: [f32; 2],
    pub turn: [f32; 2],
    pub by: [f32; 2],
}

impl Placed {
    /// As the drawing takes it, from the DS's own numbers: these move and turn a picture from its bottom left corner,
    /// then its scale is laid over the whole; ours are read from the top left one. Set against films of the games.
    pub fn laid(self) -> Placed {
        let ([wide, tall], [sine, cosine], [across, up]) = (self.scale, self.turn, self.by);
        Placed { by: [wide * (across - sine), 1. + tall * (up - cosine)], ..self }
    }
}

impl Default for Placed {
    fn default() -> Placed {
        Placed { scale: [1.; 2], turn: [0., 1.], by: [0.; 2] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    /// The place on the texture, from 0 to 1.
    pub uv: [f32; 2],
    /// Its own colour, when it has one instead of its material's.
    pub colour: Option<[u8; 3]>,
}

impl Corner {
    pub fn carried(self, by: &Matrix) -> Corner {
        Corner { at: moved(self.at, by), normal: turned(self.normal, by), ..self }
    }
}

/// A model before any pose: the corners of each material, each with the joint that carries it.
pub struct Rig<'a> {
    d: &'a [u8],
    pub materials: Vec<Material>,
    pub corners: Vec<Vec<(u16, Corner)>>,
    /// The materials in the order the model draws them, which shows where it is seen through.
    pub order: Vec<usize>,
    pub names: Vec<String>,
    /// The names of the materials.
    pub paints: Vec<String>,
    /// Some of its parts always face the camera.
    pub faces_eye: bool,
    /// A joint: a shape of the drawing script, and the place of the stack it calls back, if it does.
    joints: Vec<(usize, Option<usize>)>,
    nodes: Vec<usize>,
    script: usize,
    envelopes: usize,
    grow: f32,
}

/// Where the parts of a model stand in a pose.
pub struct Stance {
    /// One for each joint; `None` when its shape is not drawn.
    pub joints: Vec<Option<Matrix>>,
    pub world: Vec<Matrix>,
}

/// A model standing in a pose: the corners of its triangles, for each material.
pub struct Model {
    pub materials: Vec<Material>,
    pub corners: Vec<Vec<Corner>>,
    pub nodes: Vec<String>,
    /// Where each node stands.
    pub world: Vec<Matrix>,
}

/// The turn kept as two numbers: one axis stays.
fn pivot(d: &[u8], at: usize, axis: usize, minus: [bool; 3]) -> Option<[[f32; 3]; 3]> {
    let (a, b) = (half(d, at)?, half(d, at + 2)?);
    let sign = |m: bool, v: f32| if m { -v } else { v };
    let (row, col) = (axis / 3, axis % 3);
    if row > 2 {
        return None;
    }
    let (rows, cols) = ([usize::from(row == 0), 2 - usize::from(row == 2)], [usize::from(col == 0), 2 - usize::from(col == 2)]);
    let mut m = [[0.; 3]; 3];
    m[row][col] = sign(minus[0], 1.);
    m[rows[0]][cols[0]] = a;
    m[rows[0]][cols[1]] = b;
    m[rows[1]][cols[0]] = sign(minus[1], b);
    m[rows[1]][cols[1]] = sign(minus[2], a);
    Some(m)
}

fn matrix(scale: [f32; 3], turn: [[f32; 3]; 3], place: [f32; 3]) -> Matrix {
    let row = |i: usize| turn[i].map(|v| v * scale[i]);
    [row(0), row(1), row(2), place]
}

/// Where a node stands from the one above it, as the model was made.
fn rest(d: &[u8], at: usize) -> Option<Matrix> {
    let flags = u16_at(d, at)?;
    let mut p = at + 4;
    let mut three = |has: bool| -> Option<Option<[f32; 3]>> {
        if !has {
            return Some(None);
        }
        let v = [fixed(d, p)?, fixed(d, p + 4)?, fixed(d, p + 8)?];
        p += 12;
        Some(Some(v))
    };
    let place = three(flags & 1 == 0)?.unwrap_or([0.; 3]);
    let mut turn = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    if flags & 2 == 0 {
        if flags & 8 != 0 {
            turn = pivot(d, p, (flags >> 4 & 15) as usize, [flags & 0x100 != 0, flags & 0x200 != 0, flags & 0x400 != 0])?;
            p += 4;
        } else {
            turn[0][0] = half(d, at + 2)?;
            for i in 1..9 {
                turn[i / 3][i % 3] = half(d, p + 2 * (i - 1))?;
            }
            p += 16;
        }
    }
    let scale = if flags & 4 == 0 { [fixed(d, p)?, fixed(d, p + 4)?, fixed(d, p + 8)?] } else { [1.; 3] };
    Some(matrix(scale, turn, place))
}

/// The number of words that follow each command of the console's drawing lists.
fn words(command: u8) -> Option<usize> {
    Some(match command {
        0x00 | 0x11 | 0x15 | 0x41 => 0,
        0x10 | 0x12..=0x14 | 0x20..=0x22 | 0x24..=0x2B | 0x30..=0x33 | 0x40 | 0x50 | 0x60 | 0x72 => 1,
        0x23 | 0x71 => 2,
        0x1B | 0x1C | 0x70 => 3,
        0x1A => 9,
        0x17 | 0x19 => 12,
        0x16 | 0x18 => 16,
        0x34 => 32,
        _ => return None,
    })
}

const STACK: usize = 32;
/// Far more than any player's model has: a false file stops there.
pub const MOST_CORNERS: usize = 100_000;

/// A place of the script: which way it is turned and where it stands, and the scales above it. The games'
/// models keep both apart: a scale stretches what is below it along that one's own axes.
type Held = (Matrix, [f32; 3]);
const HELD: Held = (STILL, [1.; 3]);

fn whole((m, s): &Held) -> Matrix {
    [m[0].map(|v| v * s[0]), m[1].map(|v| v * s[1]), m[2].map(|v| v * s[2]), m[3]]
}

impl<'a> Rig<'a> {
    pub fn read(d: &'a [u8]) -> Option<Rig<'a>> {
        let models = section(d, b"MDL0")?;
        let at = models + u32_at(d, records(d, models + 8)?.first()?.1)? as usize;
        let part = |i: usize| Some(at + u32_at(d, at + i)? as usize);
        let (script, paints, shapes, envelopes) = (part(4)?, part(8)?, part(12)?, part(16)?);
        let nodes: Vec<(String, usize)> = records(d, at + 0x40)?.into_iter().map(|(n, r)| Some((n, at + 0x40 + u32_at(d, r)? as usize))).collect::<Option<_>>()?;

        let (mut materials, mut painted) = (Vec::new(), Vec::new());
        for (name, r) in records(d, paints + 4)? {
            let m = paints + u32_at(d, r)? as usize;
            painted.push(name);
            let (word, look, flags) = (u32_at(d, m + 20)?, u32_at(d, m + 12)?, u16_at(d, m + 30)?);
            let on = |bit: u32| word >> bit & 1 == 1;
            let [r, g, b] = colour(u16_at(d, m + 4)?).map(|c| c as f32 / 255.);
            let mut placed = Placed::default();
            let mut p = m + 44;
            for (bit, two) in [(2, &mut placed.scale), (4, &mut placed.turn), (8, &mut placed.by)] {
                if flags & bit == 0 {
                    let wide = if bit == 4 { 2 } else { 4 };
                    for (i, v) in two.iter_mut().enumerate() {
                        *v = if bit == 4 { half(d, p + wide * i)? } else { fixed(d, p + wide * i)? };
                    }
                    p += 2 * wide;
                }
            }
            // The DS has no picture under eight points: one of four was made larger, its corners still count in points.
            materials.push(Material { repeat: [on(16), on(17)], flip: [on(18), on(19)], size: [u16_at(d, m + 32)?, u16_at(d, m + 34)?].map(|v| v.max(8) as f32), colour: [r, g, b, (look >> 16 & 31) as f32 / 31.], sides: [look >> 7 & 1 == 1, look >> 6 & 1 == 1], number: Some((look >> 24 & 63) as u8), placed, ..Default::default() });
        }
        for palette in [false, true] {
            for (name, r) in records(d, paints + u16_at(d, paints + if palette { 2 } else { 0 })? as usize)? {
                let list = paints + u16_at(d, r)? as usize;
                for i in 0..byte(d, r + 2)? {
                    let m = materials.get_mut(byte(d, list + i)?)?;
                    *if palette { &mut m.palette } else { &mut m.texture } = name.clone();
                }
            }
        }
        let shapes: Vec<&[u8]> = records(d, shapes)?
            .into_iter()
            .map(|(_, r)| {
                let s = shapes + u32_at(d, r)? as usize;
                let from = s + u32_at(d, s + 8)? as usize;
                d.get(from..from.checked_add(u32_at(d, s + 12)? as usize)?)
            })
            .collect::<Option<_>>()?;

        let mut out = Rig { d, order: vec![], corners: vec![vec![]; materials.len()], materials, names: nodes.iter().map(|n| n.0.clone()).collect(), paints: painted, faces_eye: false, joints: vec![], nodes: nodes.into_iter().map(|n| n.1).collect(), script, envelopes, grow: fixed(d, at + 0x1C)? };
        let (mut drawn, mut joints, mut corners) = (vec![], vec![], std::mem::take(&mut out.corners));
        out.follow(&|_| None, None, |shape, paint, _, _, _| {
            drawn.push((shape, paint));
            Some(())
        })?;
        for (n, (shape, paint)) in drawn.into_iter().enumerate() {
            if !out.order.contains(&paint) {
                out.order.push(paint);
            }
            let size = out.materials.get(paint)?.size;
            draw(shapes.get(shape)?, size, &mut corners[paint], |slot| {
                let at = joints.iter().position(|j| *j == (n, slot)).unwrap_or_else(|| {
                    joints.push((n, slot));
                    joints.len() - 1
                });
                at as u16
            })?;
            if corners.iter().map(Vec::len).sum::<usize>() > MOST_CORNERS || joints.len() > u16::MAX as usize {
                return None;
            }
        }
        (out.corners, out.joints) = (corners, joints);
        // Two cameras that look another way: is anything turned?
        let toward = |eye: [[f32; 3]; 3]| Some(out.stand(&|_| None, Some(&eye))?.joints);
        out.faces_eye = toward([[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]])? != toward([[0., 0., 1.], [0., 1., 0.], [-1., 0., 0.]])?;
        Some(out)
    }

    pub fn joints(&self) -> usize {
        self.joints.len()
    }

    /// `pose`: where a node stands from the one above it, instead of the model's own. `eye`: the axes of
    /// the camera, for the parts that always face it.
    pub fn stand(&self, pose: &dyn Fn(usize) -> Option<Matrix>, eye: Option<&[[f32; 3]; 3]>) -> Option<Stance> {
        let mut out = Stance { joints: vec![None; self.joints.len()], world: vec![] };
        let (mut n, mut next) = (0, 0);
        out.world = self.follow(pose, eye, |_, _, now, stack, seen| {
            while let Some((_, slot)) = self.joints.get(next).filter(|j| j.0 == n) {
                if seen {
                    out.joints[next] = Some(match slot {
                        None => whole(now),
                        Some(i) => then(&scaled(self.grow), &whole(&stack[*i])),
                    });
                }
                next += 1;
            }
            n += 1;
            Some(())
        })?;
        Some(out)
    }

    /// The script that draws the model: which node, which material, which shape. Each shape goes to `shape`:
    /// its number, its material, where it stands, the stack, whether it is seen.
    fn follow(&self, pose: &dyn Fn(usize) -> Option<Matrix>, eye: Option<&[[f32; 3]; 3]>, mut shape: impl FnMut(usize, usize, &Held, &[Held; STACK], bool) -> Option<()>) -> Option<Vec<Matrix>> {
        let d = self.d;
        let mut world = vec![STILL; self.nodes.len()];
        let (mut stack, mut now, mut paint, mut seen) = ([HELD; STACK], HELD, 0, true);
        let slot = |i: usize| (i < STACK).then_some(i);
        let mut p = self.script;
        loop {
            let op = byte(d, p)?;
            let a = |i: usize| byte(d, p + 1 + i);
            let option = op >> 5;
            p += match op & 31 {
                0 => 1,
                1 => break,
                2 => {
                    seen = a(1)? != 0;
                    3
                }
                3 => {
                    now = stack[slot(a(0)?)?];
                    2
                }
                4 => {
                    paint = a(0)?;
                    2
                }
                5 => {
                    shape(a(0)?, paint, &now, &stack, seen)?;
                    2
                }
                6 => {
                    let node = a(0)?;
                    match option {
                        2 => now = stack[slot(a(3)?)?],
                        3 => now = stack[slot(a(4)?)?],
                        _ => {}
                    }
                    let (own, scale) = split(&pose(node).or_else(|| rest(d, *self.nodes.get(node)?))?);
                    let (above, above_scale) = now;
                    let place = std::array::from_fn(|i| own[3][i] * above_scale[i]);
                    now = (then(&[own[0], own[1], own[2], place], &above), std::array::from_fn(|i| scale[i] * above_scale[i]));
                    *world.get_mut(node)? = whole(&now);
                    if option & 1 == 1 {
                        stack[slot(a(3)?)?] = now;
                    }
                    [4, 5, 5, 6][option & 3]
                }
                turn @ (7 | 8) => {
                    // A part that faces the camera, or only turns toward it, upright.
                    if option & 2 != 0 {
                        now = stack[slot(a([1, 1, 1, 2][option & 3])?)?];
                    }
                    if let Some(eye) = eye {
                        if turn == 7 {
                            now.0[..3].copy_from_slice(eye);
                        } else {
                            let up = now.0[1];
                            let across = unit(cross(up, eye[2]));
                            now.0[..3].copy_from_slice(&[across, up, cross(across, up)]);
                        }
                    }
                    if option & 1 == 1 {
                        stack[slot(a(1)?)?] = now;
                    }
                    [2, 3, 3, 4][option & 3]
                }
                9 => {
                    // A joint: several nodes, each with its share.
                    let count = a(1)?;
                    let mut mixed = [[0.; 3]; 4];
                    for i in 0..count {
                        let (from, node, share) = (slot(a(2 + 3 * i)?)?, a(3 + 3 * i)?, a(4 + 3 * i)? as f32 / 256.);
                        let mut back = STILL;
                        for (k, v) in back.as_flattened_mut().iter_mut().enumerate() {
                            *v = fixed(d, self.envelopes + node * 84 + 4 * k)?;
                        }
                        for (m, v) in mixed.as_flattened_mut().iter_mut().zip(then(&back, &whole(&stack[from])).as_flattened()) {
                            *m += v * share;
                        }
                    }
                    now = (mixed, [1.; 3]);
                    stack[slot(a(0)?)?] = now;
                    3 + 3 * count
                }
                10 => 9,
                11 => {
                    let k = if option == 0 { self.grow } else { 1. / self.grow };
                    now.1 = now.1.map(|v| v * k);
                    1
                }
                12 | 13 => 3,
                _ => return None,
            };
        }
        Some(world)
    }
}

pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn unit(v: [f32; 3]) -> [f32; 3] {
    let long = v.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    v.map(|v| v / long)
}
/// The turn and the scale of a place, apart.
fn split(m: &Matrix) -> Held {
    let long = |i: usize| m[i].iter().map(|v| v * v).sum::<f32>().sqrt();
    let scale = [long(0), long(1), long(2)];
    let row = |i: usize| m[i].map(|v| if scale[i] > 1e-6 { v / scale[i] } else { 0. });
    ([row(0), row(1), row(2), m[3]], scale)
}

impl Model {
    /// `pose`: where a node stands from the one above it, instead of the model's own.
    pub fn read(d: &[u8], pose: impl Fn(usize) -> Option<Matrix>) -> Option<Model> {
        let rig = Rig::read(d)?;
        let stance = rig.stand(&pose, None)?;
        let corners = rig.corners.iter().map(|all| all.iter().filter_map(|(joint, c)| Some(c.carried(stance.joints[*joint as usize].as_ref()?))).collect()).collect();
        Some(Model { corners, materials: rig.materials, nodes: rig.names, world: stance.world })
    }

    pub fn node(&self, name: &str) -> Option<&Matrix> {
        self.nodes.iter().position(|n| n == name).map(|i| &self.world[i])
    }

    /// The whole model carried by a node of another one.
    pub fn carried(mut self, by: &Matrix) -> Model {
        for c in self.corners.iter_mut().flatten() {
            *c = c.carried(by);
        }
        self
    }
}

/// Follows a drawing list of the console: the triangles it makes are added to `out`.
fn draw(list: &[u8], size: [f32; 2], out: &mut Vec<(u16, Corner)>, mut joint: impl FnMut(Option<usize>) -> u16) -> Option<()> {
    let (mut m, mut p) = (None, 0);
    let (mut at, mut uv, mut normal, mut tint) = ([0f32; 3], [0f32; 2], [0f32, 0., 1.], None);
    let (mut kind, mut run): (u32, Vec<(u16, Corner)>) = (0, vec![]);
    let ten = |w: u32, i: u32| ((w >> (10 * i) & 1023) as i32 ^ 512) - 512;
    let low = |w: u32| w as u16 as i16 as f32;
    let high = |w: u32| (w >> 16) as u16 as i16 as f32;
    while p + 4 <= list.len() {
        let commands = &list[p..p + 4];
        p += 4;
        for &c in commands {
            let count = words(c)?;
            let w = |i: usize| u32_at(list, p + 4 * i);
            let mut corner = true;
            match c {
                0x23 => at = [low(w(0)?) / 4096., high(w(0)?) / 4096., low(w(1)?) / 4096.],
                0x24 => at = [0, 1, 2].map(|i| ten(w(0).unwrap_or(0), i) as f32 / 64.),
                0x25 => (at[0], at[1]) = (low(w(0)?) / 4096., high(w(0)?) / 4096.),
                0x26 => (at[0], at[2]) = (low(w(0)?) / 4096., high(w(0)?) / 4096.),
                0x27 => (at[1], at[2]) = (low(w(0)?) / 4096., high(w(0)?) / 4096.),
                0x28 => {
                    for (i, v) in at.iter_mut().enumerate() {
                        *v += ten(w(0)?, i as u32) as f32 / 4096.;
                    }
                }
                _ => corner = false,
            }
            match c {
                0x14 => m = Some(w(0)? as usize & 31),
                0x20 => tint = Some(colour(w(0)? as u16)),
                0x21 => normal = [0, 1, 2].map(|i| ten(w(0).unwrap_or(0), i) as f32 / 512.),
                0x22 => uv = [low(w(0)?) / 16. / size[0], high(w(0)?) / 16. / size[1]],
                0x40 => (kind, run) = (w(0)? & 3, vec![]),
                0x41 => {
                    let n = run.len();
                    let triangles: Vec<[usize; 3]> = match kind {
                        0 => (0..n / 3).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect(),
                        1 => (0..n / 4).flat_map(|i| [[4 * i, 4 * i + 1, 4 * i + 2], [4 * i, 4 * i + 2, 4 * i + 3]]).collect(),
                        2 => (0..n.saturating_sub(2)).map(|i| if i % 2 == 0 { [i, i + 1, i + 2] } else { [i + 1, i, i + 2] }).collect(),
                        _ => (0..(n / 2).saturating_sub(1)).flat_map(|i| [[2 * i, 2 * i + 1, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 2]]).collect(),
                    };
                    out.extend(triangles.as_flattened().iter().map(|&i| run[i]));
                    run.clear();
                }
                _ => {}
            }
            if corner {
                run.push((joint(m), Corner { at, normal, uv, colour: tint }));
            }
            p += 4 * count;
        }
    }
    Some(())
}

/// Which two of the values kept a frame is between, and how far from the first. `info`: how the values of
/// a movement are kept (one in 1, 2 or 4, then each of the last).
fn between(info: u32, frame: usize) -> (usize, usize, f32) {
    let (step, last) = (info >> 30, (info >> 16 & 0x1FFF) as usize);
    match step {
        0 => (frame, frame, 0.),
        _ if frame >= last => ((last >> step) + frame - last, (last >> step) + frame - last, 0.),
        _ => (frame >> step, (frame >> step) + 1, (frame & ((1 << step) - 1)) as f32 / (1 << step) as f32),
    }
}

/// How the materials of a model change at a frame of their movements.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// Red, green, blue and how clear, from 0 to 1.
    pub colour: Option<[f32; 4]>,
    pub placed: Option<Placed>,
    /// The texture and the palette shown.
    pub picture: Option<(String, String)>,
}

/// The records of a movement of materials (`section`, whose list starts `skip` bytes in): each material's
/// name and where its values are, from `at`, the start of the movement.
fn changes(d: &[u8], name: &[u8; 4], skip: usize) -> Option<(usize, Vec<(String, usize)>)> {
    let part = section(d, name)?;
    let at = part + u32_at(d, records(d, part + 8)?.first()?.1)? as usize;
    Some((at, records(d, at + skip)?))
}

/// The colours of the materials (`BMA0`) at a frame, by their names.
pub fn colours(d: &[u8], frame: usize) -> Option<Vec<(String, Change)>> {
    let (at, list) = changes(d, b"MAT0", 8)?;
    list.into_iter()
        .map(|(name, p)| {
            let value = |i: usize, wide: usize| -> Option<Vec<u16>> {
                let info = u32_at(d, p + 4 * i)?;
                let from = at + (info & 0xFFFF) as usize;
                let one = |k: usize| {
                    if wide == 2 {
                        u16_at(d, from + 2 * k)
                    } else {
                        byte(d, from + k).map(|v| v as u16)
                    }
                };
                if info & 0x2000_0000 != 0 {
                    return Some(vec![info as u16]);
                }
                let (a, b, far) = between(info, frame);
                Some(if far == 0. { vec![one(a)?] } else { vec![one(a)?, one(b)?, (far * 256.) as u16] })
            };
            let mix = |v: &[u16], of: &dyn Fn(u16) -> f32| match *v {
                [a, b, far] => of(a) + (of(b) - of(a)) * far as f32 / 256.,
                _ => of(v[0]),
            };
            let (tint, clear) = (value(0, 2)?, value(4, 1)?);
            let [r, g, b] = [0, 5, 10].map(|s| mix(&tint, &|c| (c >> s & 31) as f32 / 31.));
            Some((name, Change { colour: Some([r, g, b, mix(&clear, &|a| (a & 31) as f32 / 31.)]), ..Default::default() }))
        })
        .collect()
}

/// The places of the textures (`BTA0`) at a frame.
pub fn places(d: &[u8], frame: usize) -> Option<Vec<(String, Change)>> {
    let (at, list) = changes(d, b"SRT0", 8)?;
    list.into_iter()
        .map(|(name, p)| {
            let value = |i: usize, two: bool| -> Option<[f32; 2]> {
                let (info, v) = (u32_at(d, p + 8 * i)?, u32_at(d, p + 8 * i + 4)?);
                let pair = |w: u32| [w as u16 as i16 as f32 / 4096., (w >> 16) as u16 as i16 as f32 / 4096.];
                if info & 0x2000_0000 != 0 {
                    return Some(if two { pair(v) } else { [v as i32 as f32 / 4096., 0.] });
                }
                let from = at + v as usize;
                let one = |k: usize| -> Option<[f32; 2]> {
                    Some(match (two, info & 0x1000_0000 != 0) {
                        (true, _) => pair(u32_at(d, from + 4 * k)?),
                        (_, true) => [half(d, from + 2 * k)?, 0.],
                        _ => [fixed(d, from + 4 * k)?, 0.],
                    })
                };
                let (a, b, far) = between(info, frame);
                let (a, b) = (one(a)?, if far == 0. { [0.; 2] } else { one(b)? });
                Some(if far == 0. { a } else { [a[0] + (b[0] - a[0]) * far, a[1] + (b[1] - a[1]) * far] })
            };
            let one = |i| Some(value(i, false)?[0]);
            Some((name, Change { placed: Some(Placed { scale: [one(0)?, one(1)?], turn: value(2, true)?, by: [one(3)?, one(4)?] }), ..Default::default() }))
        })
        .collect()
}

/// The pictures shown on the materials (`BTP0`) at a frame.
pub fn pictures(d: &[u8], frame: usize) -> Option<Vec<(String, Change)>> {
    let (at, list) = changes(d, b"PAT0", 12)?;
    let (textures, palettes) = (at + u16_at(d, at + 8)? as usize, at + u16_at(d, at + 10)? as usize);
    let word = |from: usize, i: usize| Some(String::from_utf8_lossy(d.get(from + 16 * i..from + 16 * i + 16)?).trim_end_matches('\0').to_string());
    list.into_iter()
        .map(|(name, p)| {
            let (count, from) = (u16_at(d, p)? as usize, at + u16_at(d, p + 6)? as usize);
            // The last picture given at this frame or before it.
            let key = (0..count).take_while(|&i| u16_at(d, from + 4 * i).is_some_and(|f| f as usize <= frame)).last().unwrap_or(0);
            let picture = (word(textures, byte(d, from + 4 * key + 2)?)?, word(palettes, byte(d, from + 4 * key + 3)?)?);
            Some((name, Change { picture: Some(picture), ..Default::default() }))
        })
        .collect()
}

/// Where each node of a skeleton stands from the one above it, at a frame of a movement (`BCA0`).
/// `None` for a node: as the model was made.
pub fn pose(d: &[u8], frame: usize) -> Option<Vec<Option<Matrix>>> {
    pose_joint(d, joint_animation(d)?, frame)
}

fn joint_animation(d: &[u8]) -> Option<usize> {
    let joints = section(d, b"JNT0")?;
    Some(joints + u32_at(d, records(d, joints + 8)?.first()?.1)? as usize)
}

/// DS camera CTB clips can end exactly at the BCA frame count. Keep the final
/// stored pose for that endpoint only, without shortening the script's timing or
/// changing the indexing of other movement tracks. A later frame is invalid.
pub fn camera_pose(d: &[u8], frame: usize) -> Option<Vec<Option<Matrix>>> {
    let at = joint_animation(d)?;
    let count = u16_at(d, at + 4)? as usize;
    if frame > count { return None; }
    pose_joint(d, at, frame.min(count.checked_sub(1)?))
}

fn pose_joint(d: &[u8], at: usize, frame: usize) -> Option<Vec<Option<Matrix>>> {
    let (three, five) = (at + u32_at(d, at + 12)? as usize, at + u32_at(d, at + 16)? as usize);
    let number = |p: usize, wide: usize| -> Option<f32> {
        let (info, from) = (u32_at(d, p)?, at + u32_at(d, p + 4)? as usize);
        let one = |i: usize| {
            if info & 0x2000_0000 != 0 {
                half(d, from + 2 * wide * i)
            } else {
                fixed(d, from + 4 * wide * i)
            }
        };
        let (a, b, far) = between(info, frame);
        Some(if far == 0. { one(a)? } else { one(a)? * (1. - far) + one(b)? * far })
    };
    let turn = |index: u16| -> Option<[[f32; 3]; 3]> {
        let i = (index & 0x7FFF) as usize;
        if index & 0x8000 != 0 {
            let w = u16_at(d, three + 6 * i)?;
            return pivot(d, three + 6 * i + 2, (w & 15) as usize, [w & 0x10 != 0, w & 0x20 != 0, w & 0x40 != 0]);
        }
        let v: [u16; 5] = [0, 1, 2, 3, 4].map(|k| u16_at(d, five + 10 * i + 2 * k).unwrap_or(0));
        let rest = [v[4], v[0], v[1], v[2], v[3]].iter().fold(0u16, |all, w| all << 3 | w & 7);
        let long = |w: u16| (w as i16 >> 3) as f32 / 4096.;
        let (a, b) = ([long(v[0]), long(v[1]), long(v[2])], [long(v[3]), long(v[4]), long(rest << 3)]);
        Some([a, b, [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]])
    };
    let mut out = vec![None; u16_at(d, at + 6)? as usize];
    for i in 0..out.len() {
        let mut p = at + u16_at(d, at + 20 + 2 * i)? as usize;
        let tag = u32_at(d, p)?;
        p += 4;
        let node = out.get_mut((tag >> 24) as usize)?;
        // A node partly moved, the rest as the model was made: no movement read here has one.
        if tag & (4 | 0x80 | 0x400) != 0 {
            return None;
        }
        if tag & 1 != 0 {
            *node = Some(STILL);
            continue;
        }
        let (mut place, mut turned, mut scale) = ([0.; 3], [STILL[0], STILL[1], STILL[2]], [1.; 3]);
        if tag & 2 == 0 {
            for (k, v) in place.iter_mut().enumerate() {
                let still = tag & (8 << k) != 0;
                *v = if still { fixed(d, p)? } else { number(p, 1)? };
                p += if still { 4 } else { 8 };
            }
        }
        if tag & 0x40 == 0 {
            if tag & 0x100 != 0 {
                turned = turn(u16_at(d, p)?)?;
                p += 4;
            } else {
                let from = at + u32_at(d, p + 4)? as usize;
                let (a, b, far) = between(u32_at(d, p)?, frame);
                turned = turn(u16_at(d, from + 2 * a)?)?;
                if far != 0. {
                    let to = turn(u16_at(d, from + 2 * b)?)?;
                    for (x, y) in turned.iter_mut().zip(to) {
                        *x = std::array::from_fn(|k| x[k] * (1. - far) + y[k] * far);
                        let long = x.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
                        *x = x.map(|v| v / long);
                    }
                }
                p += 8;
            }
        }
        if tag & 0x200 == 0 {
            for (k, v) in scale.iter_mut().enumerate() {
                *v = if tag & (0x800 << k) != 0 { fixed(d, p)? } else { number(p, 2)? };
                p += 8;
            }
        }
        *node = Some(matrix(scale, turned, place));
    }
    Some(out)
}

#[cfg(test)]
mod camera_pose_tests {
    use super::*;

    /// A synthetic joint animation with three distinct, uncompressed x samples.
    fn animation() -> Vec<u8> {
        let mut d = vec![0u8; 120];
        let put16 = |d: &mut [u8], at: usize, v: u16| d[at..at + 2].copy_from_slice(&v.to_le_bytes());
        let put32 = |d: &mut [u8], at: usize, v: u32| d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put16(&mut d, 14, 1); // one section
        put32(&mut d, 16, 20);
        d[20..24].copy_from_slice(b"JNT0");
        d[29] = 1; // one animation record
        put16(&mut d, 34, 8);
        put16(&mut d, 36, 4);
        put16(&mut d, 38, 8);
        put32(&mut d, 40, 44); // section-relative animation offset
        put16(&mut d, 68, 3); // frame count
        put16(&mut d, 70, 1); // one node
        put16(&mut d, 84, 24);
        put32(&mut d, 88, 0x270); // no rotation/scale, constant y and z
        put32(&mut d, 96, 44); // animation-relative sample offset
        for i in 0..3 { put32(&mut d, 108 + i * 4, (i as u32 + 1) * 4096); }
        d
    }

    #[test]
    fn camera_ctb_inclusive_endpoint_holds_only_the_last_stored_frame() {
        let d = animation();
        for frame in 0..3 {
            let original = pose(&d, frame).unwrap();
            assert_eq!(original[0].unwrap()[3][0], (frame + 1) as f32);
            assert_eq!(camera_pose(&d, frame), Some(original));
        }
        assert_eq!(camera_pose(&d, 3), camera_pose(&d, 2));
        assert!(camera_pose(&d, 4).is_none());
        assert!(pose(&d, 3).is_none()); // ordinary animation sampling is unchanged
    }

    #[test]
    fn camera_endpoint_does_not_hide_truncation_or_an_empty_animation() {
        let mut d = animation();
        d.pop(); // last genuine sample is incomplete
        assert!(camera_pose(&d, 1).is_some());
        assert!(camera_pose(&d, 2).is_none());
        assert!(camera_pose(&d, 3).is_none());
        assert!(camera_pose(&d[..69], 0).is_none());
        let mut d = animation();
        d[68] = 0;
        assert!(camera_pose(&d, 0).is_none());
    }

    #[test]
    fn a_picture_is_made_bigger_and_turned_from_its_bottom_left_corner() {
        let where_is = |p: Placed, [u, v]: [f32; 2]| {
            let (p, [x, y]) = (p.laid(), [u * p.scale[0], v * p.scale[1]]);
            [x * p.turn[1] - y * p.turn[0] - p.by[0], x * p.turn[0] + y * p.turn[1] + p.by[1]]
        };
        let near = |a: [f32; 2], b: [f32; 2]| assert!((a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5, "{a:?} {b:?}");
        near(where_is(Placed { by: [0.25, 0.5], ..Default::default() }, [0., 0.]), [-0.25, 0.5]);
        near(where_is(Placed { scale: [2., 3.], ..Default::default() }, [0., 1.]), [0., 1.]);
        near(where_is(Placed { scale: [2., 3.], by: [0.5, -1.], ..Default::default() }, [0., 1.]), [-1., -2.]);
        near(where_is(Placed { scale: [2., 2.], turn: [0.6, 0.8], ..Default::default() }, [0., 1.]), [0., 1.]);
    }
}
