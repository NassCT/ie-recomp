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

    /// A texture in the colours of a palette. Only those of 4, 16 and 256 colours: the players have no other.
    pub fn picture(&self, texture: &str, palette: &str) -> Option<Picture> {
        let of = |list: &[(String, usize)], name: &str| list.iter().find(|(n, _)| n == name).map(|r| r.1);
        let word = u32_at(self.d, of(&self.textures, texture)?)?;
        let (width, height, clear) = (8usize << (word >> 20 & 7), 8usize << (word >> 23 & 7), word >> 29 & 1 == 1);
        let bits = match word >> 26 & 7 {
            2 => 2,
            3 => 4,
            4 => 8,
            _ => return None,
        };
        let from = self.at + u32_at(self.d, self.at + 0x14)? as usize + (word & 0xFFFF) as usize * 8;
        let points = self.d.get(from..from + width * height * bits / 8)?;
        let colours = self.at + u32_at(self.d, self.at + 0x38)? as usize + u16_at(self.d, of(&self.palettes, palette)?)? as usize * 8;
        let mut rgba = Vec::with_capacity(width * height * 4);
        for i in 0..width * height {
            let v = points[i * bits / 8] as usize >> (i * bits % 8) & ((1 << bits) - 1);
            let [r, g, b] = colour(u16_at(self.d, colours + 2 * v).unwrap_or(0));
            rgba.extend([r, g, b, if v == 0 && clear { 0 } else { 255 }]);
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    /// The place on the texture, from 0 to 1.
    pub uv: [f32; 2],
}

impl Corner {
    pub fn carried(self, by: &Matrix) -> Corner {
        Corner { at: moved(self.at, by), normal: turned(self.normal, by), ..self }
    }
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

impl Model {
    /// `pose`: where a node stands from the one above it, instead of the model's own.
    pub fn read(d: &[u8], pose: impl Fn(usize) -> Option<Matrix>) -> Option<Model> {
        let models = section(d, b"MDL0")?;
        let at = models + u32_at(d, records(d, models + 8)?.first()?.1)? as usize;
        let part = |i: usize| Some(at + u32_at(d, at + i)? as usize);
        let (script, paints, shapes, envelopes) = (part(4)?, part(8)?, part(12)?, part(16)?);
        let nodes: Vec<(String, usize)> = records(d, at + 0x40)?.into_iter().map(|(n, r)| Some((n, at + 0x40 + u32_at(d, r)? as usize))).collect::<Option<_>>()?;

        let mut materials = Vec::new();
        for (_, r) in records(d, paints + 4)? {
            let m = paints + u32_at(d, r)? as usize;
            let word = u32_at(d, m + 20)?;
            let on = |bit: u32| word >> bit & 1 == 1;
            materials.push(Material { repeat: [on(16), on(17)], flip: [on(18), on(19)], size: [u16_at(d, m + 32)?.max(1) as f32, u16_at(d, m + 34)?.max(1) as f32], ..Default::default() });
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

        let grow = fixed(d, at + 0x1C)?;
        let mut out = Model { corners: vec![vec![]; materials.len()], materials, world: vec![STILL; nodes.len()], nodes: nodes.iter().map(|n| n.0.clone()).collect() };
        let (mut stack, mut now, mut paint) = ([STILL; STACK], STILL, 0);
        let slot = |i: usize| (i < STACK).then_some(i);
        let mut p = script;
        // The script that draws the model: which node, which material, which shape.
        loop {
            let op = byte(d, p)?;
            let a = |i: usize| byte(d, p + 1 + i);
            let option = op >> 5;
            p += match op & 31 {
                0 => 1,
                1 => break,
                2 => 3,
                3 => {
                    now = stack[slot(a(0)?)?];
                    2
                }
                4 => {
                    paint = a(0)?;
                    2
                }
                5 => {
                    let m = out.materials.get(paint)?;
                    draw(shapes.get(a(0)?)?, m.size, grow, now, &stack, &mut out.corners[paint])?;
                    if out.corners.iter().map(Vec::len).sum::<usize>() > MOST_CORNERS {
                        return None;
                    }
                    2
                }
                6 => {
                    let node = a(0)?;
                    match option {
                        2 => now = stack[slot(a(3)?)?],
                        3 => now = stack[slot(a(4)?)?],
                        _ => {}
                    }
                    now = then(&pose(node).or_else(|| rest(d, nodes.get(node)?.1))?, &now);
                    *out.world.get_mut(node)? = now;
                    if option & 1 == 1 {
                        stack[slot(a(3)?)?] = now;
                    }
                    [4, 5, 5, 6][option & 3]
                }
                7 | 8 => [2, 3, 3, 4][option & 3],
                9 => {
                    // A joint: several nodes, each with its share.
                    let count = a(1)?;
                    let mut mixed = [[0.; 3]; 4];
                    for i in 0..count {
                        let (from, node, share) = (slot(a(2 + 3 * i)?)?, a(3 + 3 * i)?, a(4 + 3 * i)? as f32 / 256.);
                        let mut back = STILL;
                        for (k, v) in back.as_flattened_mut().iter_mut().enumerate() {
                            *v = fixed(d, envelopes + node * 84 + 4 * k)?;
                        }
                        for (m, v) in mixed.as_flattened_mut().iter_mut().zip(then(&back, &stack[from]).as_flattened()) {
                            *m += v * share;
                        }
                    }
                    stack[slot(a(0)?)?] = mixed;
                    now = mixed;
                    3 + 3 * count
                }
                10 => 9,
                11 => {
                    now = then(&scaled(if option == 0 { grow } else { 1. / grow }), &now);
                    1
                }
                12 | 13 => 3,
                _ => return None,
            };
        }
        Some(out)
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
fn draw(list: &[u8], size: [f32; 2], grow: f32, now: Matrix, stack: &[Matrix; STACK], out: &mut Vec<Corner>) -> Option<()> {
    let (mut m, mut p) = (now, 0);
    let (mut at, mut uv, mut normal) = ([0f32; 3], [0f32; 2], [0f32, 0., 1.]);
    let (mut kind, mut run): (u32, Vec<Corner>) = (0, vec![]);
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
                0x14 => m = then(&scaled(grow), stack.get(w(0)? as usize & 31)?),
                0x21 => normal = turned([0, 1, 2].map(|i| ten(w(0).unwrap_or(0), i) as f32 / 512.), &m),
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
                run.push(Corner { at: moved(at, &m), normal, uv });
            }
            p += 4 * count;
        }
    }
    Some(())
}

/// Where each node of a skeleton stands from the one above it, at a frame of a movement (`BCA0`).
/// `None` for a node: as the model was made.
pub fn pose(d: &[u8], frame: usize) -> Option<Vec<Option<Matrix>>> {
    let joints = section(d, b"JNT0")?;
    let at = joints + u32_at(d, records(d, joints + 8)?.first()?.1)? as usize;
    let (three, five) = (at + u32_at(d, at + 12)? as usize, at + u32_at(d, at + 16)? as usize);
    // Which two of the values kept a frame is between, and how far from the first.
    let between = |info: u32| {
        let (step, last) = (info >> 30, (info >> 16 & 0x1FFF) as usize);
        match step {
            0 => (frame, frame, 0.),
            _ if frame >= last => ((last >> step) + frame - last, (last >> step) + frame - last, 0.),
            _ => (frame >> step, (frame >> step) + 1, (frame & ((1 << step) - 1)) as f32 / (1 << step) as f32),
        }
    };
    let number = |p: usize, wide: usize| -> Option<f32> {
        let (info, from) = (u32_at(d, p)?, at + u32_at(d, p + 4)? as usize);
        let one = |i: usize| if info & 0x2000_0000 != 0 { half(d, from + 2 * wide * i) } else { fixed(d, from + 4 * wide * i) };
        let (a, b, far) = between(info);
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
                let (a, b, far) = between(u32_at(d, p)?);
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
