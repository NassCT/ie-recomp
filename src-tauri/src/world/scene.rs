//! The scene of a special technique, played from the player's own cartridge the way the matches of IE1
//! and IE2 do it. Everything is data of the game:
//! - `command.dat`: the number of the scene script (0x18 on DS, 0x1C on 3DS);
//!   its 0x304A record chooses the actual resource set, which may be shared by different scenes;
//! - `script/act`: its script, a list of parts. Each starts together the movements of the players
//!   (`3026`), of the ball (`302e`), of the effects (`3038`) and of the camera (`3048`), by the names of
//!   their parts (`CTB`: first and last frame, speed); the next one waits for the camera's end (`6013`);
//! - `model/char/pcm`, the players' movements, one for each build, `model/pac/cmr`, `model/pac/bal_pac`
//!   and `effect3d/eff`, those of the camera, of the ball and of the effects, with the effects' models.
//!
//! Read from the files, and compared with pictures of the game, not followed in its code.

use super::faces::Faces;
use super::{cgfx, dse};
use crate::cartridge_3ds::{B123Index, RomFs3ds};
use crate::save_edit::{ie3_lang_order, ie3_tree_order, read_b123_table, IE3_COMMAND_RECORD};
use super::figure::{self, packed, tanned, File};
use super::nitro::{self, then, Change, Corner, Material, Matrix, Picture, Placed, Rig, Textures, STILL};
use super::{records, strings, u32_at, Header};
use crate::nds::NdsFile;
use std::collections::HashMap;
use std::io::{Read, Seek};

const ROW: usize = 28;
/// The field of the scenes, in IE1 then IE2 (`mv02g01`: 1 600 + 3 600 * 2 + 1, and `mv20g01`): the player's own school, as
/// in the first matches, then dark stands and a dull sky over a green pitch.
const STADIUM: [u32; 2] = [8_801, 73_601];
/// The fields are made five times smaller than the players of the scenes: the goal is then where the game shows it.
const AROUND: f32 = 5.;
/// From here on a field put elsewhere is no longer seen: the scripts move it by 100 at most, or by 500 and more.
const AWAY: f32 = 500.;
/// The number of the shadows, which are not laid over each other: those of the cartridges stop at 63.
const SHADOWS: u8 = 100;
/// The frames of a movement in a second, at the speed 1; the scripts count in 60ths.
pub(super) const RATE: f32 = 15.;
const TICKS: f32 = 60.;
/// Far more than any scene's: a false file stops there.
const MOST_FRAMES: usize = 2_000;
const MOST_PLAYERS: usize = 12;
const MOST_BALLS: usize = 8;
const MOST_EFFECTS: usize = 32;
const MOST_CLIPS: usize = 256;
const MOST_JOINTS: usize = 1 << 20; // over the states of an object
const LAST_SCENE: u32 = 1_000_000;
const MOST_POINTS: usize = 1 << 21;

/// Who plays a scene: a player, the team whose kit they wear, and which of its kits.
pub type Role = (u16, u16, u16);

/// A part of a movement: its name, its first and last frames, its speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Clip {
    pub(super) first: f32,
    pub(super) last: f32,
    pub(super) speed: f32,
}

pub(super) fn clips(d: &[u8]) -> Option<HashMap<String, Clip>> {
    if d.get(..4)? != b"CTB\0" {
        return None;
    }
    let (texts, end) = (0x20 + u32_at(d, 0x10)? as usize, u32_at(d, 8)? as usize);
    let (mut at, mut out) = (0x20, HashMap::new());
    while at + 8 <= texts.min(end) && out.len() < MOST_CLIPS {
        let head = u32_at(d, at)?;
        if u32_at(d, at + 4)? & 0xFFFF == 0x3E9 {
            let number = |i: usize| Some(u32_at(d, at + i)? as i32 as f32);
            let from = u32_at(d, at + 8)? as usize;
            let name = d.get(from..from.checked_add(32)?.min(d.len()))?;
            let name = String::from_utf8_lossy(&name[..name.iter().position(|&c| c == 0)?]).to_string();
            out.insert(name, Clip { first: number(12)? / 4096., last: number(16)? / 4096., speed: number(20)? / 1024. });
        }
        at += ((head >> 16) as usize).max(8);
    }
    Some(out)
}

/// The files kept in one (`PAC`: how many, then where each starts and its size).
pub(super) fn inside(d: &[u8]) -> Vec<&[u8]> {
    let count = u32_at(d, 0).unwrap_or(0).min(32) as usize;
    (0..count).filter_map(|i| d.get(u32_at(d, 4 + 8 * i)? as usize..)?.get(..u32_at(d, 8 + 8 * i)? as usize)).collect()
}
pub(super) fn one<'a>(files: &[&'a [u8]], name: &[u8; 4]) -> Option<&'a [u8]> {
    files.iter().find(|f| f.starts_with(name)).copied()
}

/// What a script moves: a player (who, and which of their doubles), a ball (the first, or one more of it), an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Thing {
    Player(i32, i32),
    Ball(i32),
    Effect(i32),
    /// The field and its stands.
    Around,
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Move(Thing, String, bool),
    /// An effect or a player's double put away.
    Gone(Thing),
    /// The field put elsewhere, for the scenes with a background of their own.
    Away([f32; 3]),
}

/// A part of a scene: the camera's movement, and what happens at which 60th of a second.
#[derive(Clone, Debug, Default, PartialEq)]
struct Part {
    camera: String,
    /// Resource set selected by the script for this part.
    asset_scene: u32,
    acts: Vec<(f32, Act)>,
}

/// What a script says, for the outcome it gives first.
#[derive(Clone, Debug, Default, PartialEq)]
struct Script {
    parts: Vec<Part>,
    /// The shared camera, player and ball animations selected by 0x304A.
    asset_scene: u32,
    /// The effects: which of the scene's files each is (or one of all scenes), its place and size on the screen.
    effects: Vec<(i32, u32)>,
    /// The model of each ball.
    balls: HashMap<i32, i32>,
    /// Who the technique is shown for.
    user: i32,
    /// Its sound: the bank it loads for itself, and the effect of it that starts with the scene and lasts as long.
    sound: Option<(String, usize)>,
}

/// Where a scene puts its own sounds: those of the other places are of the match around it (whistles, crowd).
const OWN_SOUNDS: i32 = 2;

fn script(d: &[u8], scene: u32, header: Header) -> Option<Script> {
    let (lines, end) = records(d);
    let words: HashMap<(u16, u16), &[u8]> = strings(d.get(end..)?, header).into_iter().map(|(r, a, t)| ((r, a), t)).collect();
    let mut out = Script { user: 1, asset_scene: scene, ..Default::default() };
    let mut asset_scene = scene;
    let mut bank = String::new();
    let (mut at, mut choice): (f32, Option<bool>) = (0., None); // `choice`: inside one, whether its first case was read
    let mut skip = false;
    for r in &lines {
        let n = |i: usize| r.int(i).unwrap_or(0);
        let word = |i: u16| words.get(&(r.index, i)).map(|t| String::from_utf8_lossy(t).to_string());
        // Its effects loaded again: another version of the scene follows, the one a match shows ("Main céleste" of IE2, first
        // with a second hand, blue, over its own).
        if r.op == 0x3031 && !skip && out.parts.iter().any(|p| !p.camera.is_empty()) && out.effects.iter().any(|e| e.0 == n(0)) {
            (out.parts, out.effects, out.sound, at) = (vec![], vec![], None, 0.);
        }
        match r.op {
            // What follows depends on how the action ends: the first outcome with a movement is played.
            0x600B => choice = Some(false),
            0x600D => skip = choice == Some(true),
            0x600E => (skip, choice) = (false, Some(true)),
            _ if skip => {}
            0x6013 => {
                out.parts.push(Part::default());
                at = 0.;
            }
            // A value of the scene (its length, for the fade at its end) is no time of a movement.
            0x6014 => at = if r.args.first().is_some_and(|a| a.0 == 1) { n(0) as f32 } else { f32::MAX },
            0x3029 => drop(out.balls.insert(n(0), n(1))),
            0x3078 => out.user = n(0),
            0x3014 if n(0) == OWN_SOUNDS => bank = word(2).unwrap_or_default(),
            0x3015 if n(0) == OWN_SOUNDS => {
                if at == 0. && !bank.is_empty() && out.sound.is_none() && out.parts.iter().rev().skip(1).all(|p| p.camera.is_empty()) {
                    out.sound = usize::try_from(n(1)).ok().map(|entry| (bank.clone(), entry));
                }
            }
            // The script chooses the resource set. A distinct command scene can reuse actual
            // camera, player, ball and effect files from another scene. This is not a fallback
            // based on technique names: 0x304A names exactly which set the game loads.
            0x304A => {
                let &(kind, number) = r.args.first()?;
                if kind != 1 { return None; }
                asset_scene = u32::try_from(number).ok().filter(|n| (1..=LAST_SCENE).contains(n))?;
            }
            0x3031 if out.effects.len() < MOST_EFFECTS => out.effects.push((n(0), (if n(2) != 0 { n(2) as u32 } else { asset_scene }).checked_mul(100)?.checked_add(n(1) as u32)?)),
            0x3048 => {
                let p = out.parts.last_mut()?;
                p.camera = word(1)?;
                p.asset_scene = asset_scene;
            }
            _ => {
                let act = match r.op {
                    0x3026 => word(3).map(|w| Act::Move(Thing::Player(n(0), n(1)), w, false)),
                    0x302E => word(2).map(|w| Act::Move(Thing::Ball(n(0)), w, false)),
                    0x3038 => word(2).map(|w| Act::Move(Thing::Effect(n(0)), w, n(2) == 1)),
                    0x3020 => Some(Act::Gone(Thing::Player(n(0), n(1)))),
                    0x3032 => Some(Act::Gone(Thing::Effect(n(0)))),
                    0x3071 => Some(Act::Away([r.number(0)?, r.number(1)?, r.number(2)?])),
                    _ => None,
                };
                let Some(act) = act else { continue };
                // "Cible mouvante" moves the field one way for a team and the other way for the other, right after: on the
                // films of the DS it stays near its place.
                if let (Act::Away(to), Some((_, Act::Away(last)))) = (&act, out.parts.last().and_then(|p| p.acts.last())) {
                    if *to != [0.; 3] && *to == last.map(|v| -v) {
                        out.parts.last_mut()?.acts.pop();
                        continue;
                    }
                }
                if out.parts.is_empty() {
                    out.parts.push(Part::default()); // what is set before the first part
                }
                out.parts.last_mut()?.acts.push((at, act));
            }
        }
    }
    // What was set before the first movement of the camera goes with it.
    if out.parts.len() > 1 && out.parts[0].camera.is_empty() {
        let mut first = out.parts.remove(0);
        first.acts.iter_mut().for_each(|a| a.0 = 0.);
        first.acts.append(&mut out.parts[0].acts);
        out.parts[0].acts = first.acts;
    }
    out.parts.retain(|p| !p.camera.is_empty());
    out.asset_scene = out.parts.first()?.asset_scene;
    // The chosen outcome has one resource set in the cartridges checked. If a
    // different script switches sets during that outcome, do not mix the files.
    out.parts.iter().all(|p| p.asset_scene == out.asset_scene).then_some(out)
}

impl Script {
    /// The balls that move, and the model of each: some techniques show two more of them ("Ballon illusoire").
    fn balls(&self) -> Vec<(Thing, u32)> {
        let mut out: Vec<(Thing, u32)> = vec![];
        for (_, act) in self.parts.iter().flat_map(|p| &p.acts) {
            if let Act::Move(t @ Thing::Ball(n), ..) = act {
                if out.len() < MOST_BALLS && out.iter().all(|b| b.0 != *t) {
                    out.push((*t, self.balls.get(n).or_else(|| self.balls.get(&0)).copied().unwrap_or(0).max(0) as u32));
                }
            }
        }
        out
    }
}

/// A frame shown: the camera, then the state of each object (none: not shown).
struct Frame {
    eye: [f32; 3],
    look: [f32; 3],
    up: [f32; 3],
}

/// How a mesh looks in a state.
#[derive(Clone, PartialEq)]
struct Look {
    colour: [f32; 4],
    placed: Placed,
    picture: u32,
}

struct Mesh {
    paint: Material,
    corners: Vec<(u16, Corner)>,
}

/// Something of the scene: its meshes, and its states (where each joint stands, how each mesh looks).
struct Object {
    /// Drawn flat over the picture, in the points of the console's screen.
    flat: bool,
    meshes: Vec<Mesh>,
    joints: usize,
    states: Vec<(Vec<Matrix>, Vec<Look>)>,
    /// The state shown at each frame.
    shown: Vec<u32>,
}
const NONE: u32 = u32::MAX;

/// A model of an object, with its movement.
struct Piece {
    model: Vec<u8>,
    /// Where its pictures are, when they are not in the model.
    cloth: Option<Vec<u8>>,
    /// The face, held by a part of the first model.
    held: bool,
}

/// An object to be: its models, its movements, their parts.
struct Actor {
    thing: Thing,
    pieces: Vec<Piece>,
    pack: Vec<u8>,
    clips: HashMap<String, Clip>,
}

#[derive(Default)]
struct Pictures {
    all: Vec<Picture>,
    known: HashMap<(usize, usize, String, String), Option<u32>>,
    points: usize,
}

impl Pictures {
    fn get(&mut self, actor: usize, piece: usize, d: &[u8], texture: &str, palette: &str) -> Option<u32> {
        let key = (actor, piece, texture.to_string(), palette.to_string());
        if let Some(n) = self.known.get(&key) {
            return *n;
        }
        let picture = Textures::read(d).and_then(|t| t.picture(texture, palette)).filter(|p| self.points + p.width * p.height <= MOST_POINTS);
        let n = picture.map(|p| {
            self.points += p.width * p.height;
            self.all.push(p);
            self.all.len() as u32 - 1
        });
        self.known.insert(key, n);
        n
    }
}

/// A scene ready to be played.
pub struct Scene {
    /// Its parts: how many frames each has, and how long one lasts, in seconds.
    parts: Vec<(u32, f32)>,
    frames: Vec<Frame>,
    objects: Vec<Object>,
    pictures: Vec<Picture>,
}

/// What an object does over the scene: for each frame, the one of its movement, and where it is moved.
type Track = Vec<Option<(usize, [f32; 3])>>;

fn track(parts: &[(&Part, usize, f32)], thing: Thing, clips: &HashMap<String, Clip>) -> Track {
    let mut out = vec![];
    let (mut clip, mut since, mut again, mut by): (Option<Clip>, f32, bool, [f32; 3]) = (None, 0., false, [0.; 3]);
    for (part, frames, lasts) in parts {
        let mut acts = part.acts.iter().peekable();
        for k in 0..*frames {
            while let Some((_, act)) = acts.next_if(|(at, _)| *at <= k as f32 * lasts * TICKS + 0.5) {
                match act {
                    Act::Move(t, name, looped) if *t == thing => (clip, since, again) = (clips.get(name).copied().or(clip), 0., *looped),
                    Act::Gone(t) if *t == thing => clip = None,
                    Act::Away(to) if thing == Thing::Around => by = *to,
                    _ => {}
                }
            }
            let frame = match clip {
                _ if thing == Thing::Around => Some(0),
                Some(c) => {
                    let long = (c.last - c.first).max(0.);
                    let far = since * RATE * c.speed;
                    Some((c.first + if again && long > 0. { far % long } else { far.min(long) }).round() as usize)
                }
                None => None,
            };
            // A field put far away is out of sight, its sky with it.
            // Moved a little, it goes by its own size, and it is set the other way round: "Tir d'attrape" puts the goal
            // farther behind the keeper (measured on films of IE1 and IE3).
            out.push(frame.filter(|_| by.iter().all(|v| v.abs() < AWAY)).map(|f| (f, [-by[0] * AROUND, by[1] * AROUND, -by[2] * AROUND])));
            if k + 1 < *frames {
                since += lasts;
            }
        }
    }
    out
}

/// The shadows: this far from the middle for a player and for a ball, and a third darker than the grass. Measured on
/// films of IE2 on the console; those of IE3 are the same.
const WIDE: [f32; 2] = [7.3, 3.7];
const DARK: f32 = 0.32;
/// A little above the grass.
const GROUND: f32 = 0.1;

/// The round shadow the consoles lay on the grass under a player or a ball. `waist`: where its middle is at a frame of its
/// movement; `around`: when the field is there; `sides`: a shadow has eight on the DS, and looks round on the 3DS.
fn shadow(thing: Thing, sides: usize, track: &Track, around: &Track, pictures: &mut Pictures, waist: impl Fn(usize) -> Option<[f32; 3]>) -> Option<Object> {
    pictures.all.push(Picture { width: 1, height: 1, rgba: vec![255; 4] });
    let picture = pictures.all.len() as u32 - 1;
    let wide = WIDE[usize::from(matches!(thing, Thing::Ball(_)))];
    let rim = |i: usize| { let (x, z) = ((i as f32 + 0.5) * std::f32::consts::TAU / sides as f32).sin_cos(); [x * wide, 0., z * wide] };
    let corners = (0..sides).flat_map(|i| [[0.; 3], rim(i), rim(i + 1)]).map(|at| (0, Corner { at, normal: [0., 1., 0.], uv: [0.; 2], colour: None })).collect();
    let paint = Material { number: Some(SHADOWS), sides: [true; 2], colour: [0., 0., 0., DARK], ..Default::default() };
    let mut out = Object { flat: false, meshes: vec![Mesh { paint, corners }], joints: 1, states: vec![], shown: vec![] };
    for (now, field) in track.iter().zip(around) {
        let (Some((frame, by)), Some((_, field))) = (now, field) else {
            out.shown.push(NONE);
            continue;
        };
        let at = waist(*frame)?;
        // The ball waits under the ground until it is needed.
        if at.iter().any(|v| !v.is_finite()) || at[1] + by[1] < field[1] - 1. {
            out.shown.push(NONE);
            continue;
        }
        let mut joint = STILL;
        joint[3] = [at[0] + by[0], field[1] + GROUND, at[2] + by[2]];
        out.states.push((vec![joint], vec![Look { colour: [0., 0., 0., DARK], placed: Placed::default(), picture }]));
        out.shown.push(out.states.len() as u32 - 1);
    }
    (!out.states.is_empty()).then_some(out)
}

impl Actor {
    fn shadow(&self, track: &Track, around: &Track, pictures: &mut Pictures) -> Option<Object> {
        let files = inside(&self.pack);
        let (moves, rig) = (one(&files, b"BCA0")?, Rig::read(&self.pieces.first()?.model)?);
        let waist = rig.names.iter().position(|n| n == "waist")?;
        shadow(self.thing, 8, track, around, pictures, |frame| {
            let pose = nitro::pose(moves, frame)?;
            Some(rig.stand(&|i| pose.get(i).copied().flatten(), None)?.world[waist][3])
        })
    }

    fn object(&self, number: usize, flat: bool, track: &Track, frames: &[Frame], pictures: &mut Pictures) -> Option<Object> {
        let files = inside(&self.pack);
        let moves = one(&files, b"BCA0");
        let rigs: Vec<Rig> = self.pieces.iter().map(|p| Rig::read(&p.model)).collect::<Option<_>>()?;
        let turned = !flat && rigs.iter().any(|r| r.faces_eye);
        let mut out = Object { flat, meshes: vec![], joints: 0, states: vec![], shown: vec![] };
        // (the piece, its material) of each mesh; those without a picture are not drawn.
        let (mut paints, mut first) = (vec![], 0u16);
        for (i, rig) in rigs.iter().enumerate() {
            let next = first.checked_add(rig.joints() as u16)?;
            for (m, paint) in rig.order.iter().map(|&m| (m, &rig.materials[m])).filter(|&(m, _)| !rig.corners[m].is_empty()) {
                let cloth = self.pieces[i].cloth.as_ref().unwrap_or(&self.pieces[i].model);
                if pictures.get(number, i, cloth, &paint.texture, &paint.palette).is_some() {
                    out.meshes.push(Mesh { paint: paint.clone(), corners: rig.corners[m].iter().map(|&(j, c)| (first + j, c)).collect() });
                    paints.push((i, m));
                }
            }
            first = next;
        }
        out.joints = first as usize;
        let mut known: HashMap<(usize, [u32; 3], usize), u32> = HashMap::new();
        for (k, now) in track.iter().enumerate() {
            let Some((frame, by)) = *now else {
                out.shown.push(NONE);
                continue;
            };
            let key = (frame, by.map(f32::to_bits), if turned { k } else { 0 });
            if let Some(&n) = known.get(&key) {
                out.shown.push(n);
                continue;
            }
            if (out.states.len() + 1) * out.joints > MOST_JOINTS {
                return None;
            }
            let pose = moves.and_then(|d| nitro::pose(d, frame)).unwrap_or_default();
            let stand = |i: usize| pose.get(i).copied().flatten();
            // What is flat over the picture has the screen before it, not the camera of the scene.
            let eye = if flat { [STILL[0], STILL[1], STILL[2]] } else { frames[k].axes() };
            let (mut joints, mut hold) = (Vec::with_capacity(out.joints), STILL);
            for (i, rig) in rigs.iter().enumerate() {
                let held = self.pieces[i].held;
                let stance = if held { rig.stand(&|_| None, Some(&eye))? } else { rig.stand(&stand, Some(&eye))? };
                if i == 0 {
                    hold = rig.names.iter().position(|n| n == "head").map_or(STILL, |n| stance.world[n]);
                }
                let gone = [[0.; 3]; 4];
                joints.extend(stance.joints.into_iter().map(|m| {
                    let mut m = m.map_or(gone, |m| if held { then(&m, &hold) } else { m });
                    if self.thing == Thing::Around {
                        m = m.map(|r| r.map(|v| v * AROUND));
                    }
                    m[3] = std::array::from_fn(|i| m[3][i] + by[i]);
                    m
                }));
            }
            let mut changes: Vec<Vec<(String, Change)>> = vec![];
            for (name, read) in [(b"BMA0", nitro::colours as fn(&[u8], usize) -> _), (b"BTA0", nitro::places), (b"BTP0", nitro::pictures)] {
                changes.extend(one(&files, name).and_then(|d| read(d, frame)));
            }
            let looks = out.meshes.iter().zip(&paints).map(|(mesh, &(i, m))| {
                let (name, cloth) = (&rigs[i].paints[m], self.pieces[i].cloth.as_ref().unwrap_or(&self.pieces[i].model));
                let mut look = Look { colour: mesh.paint.colour, placed: mesh.paint.placed, picture: 0 };
                // The game shows an effect whole until its movement of colours clears it: the moving background of
                // "Passe en duo" has no such movement, and its material says "clear".
                if matches!(self.thing, Thing::Effect(_)) && look.colour[3] == 0. {
                    look.colour[3] = 1.;
                }
                let mut shown = (&mesh.paint.texture, &mesh.paint.palette);
                for (_, c) in changes.iter().flatten().filter(|(n, _)| n == name) {
                    look.colour = c.colour.unwrap_or(look.colour);
                    look.placed = c.placed.unwrap_or(look.placed);
                    shown = c.picture.as_ref().map_or(shown, |(t, p)| (t, p));
                }
                look.placed = look.placed.laid();
                look.picture = pictures.get(number, i, cloth, shown.0, shown.1).or_else(|| pictures.get(number, i, cloth, &mesh.paint.texture, &mesh.paint.palette)).unwrap_or(0);
                look
            });
            out.states.push((joints, looks.collect()));
            known.insert(key, out.states.len() as u32 - 1);
            out.shown.push(out.states.len() as u32 - 1);
        }
        out.merge();
        (!out.meshes.is_empty() && !out.states.is_empty()).then_some(out)
    }
}

/// A 3DS piece and its already decoded textures. Keep the rig as unposed geometry so that
/// a whole scene needs only one copy of its triangles.
struct CtrPiece {
    rig: cgfx::Rig,
    pictures: HashMap<String, Picture>,
    held: bool,
}

impl CtrPiece {
    fn read(model: &[u8], cloth: &[u8], skin: &[(u16, u16)], held: bool) -> Option<Self> {
        Some(Self { rig: cgfx::Rig::read(model)?, pictures: cgfx::textures(cloth, skin)?, held })
    }
}

struct CtrActor {
    thing: Thing,
    pieces: Vec<CtrPiece>,
    pack: Vec<u8>,
    clips: HashMap<String, Clip>,
}

impl CtrActor {
    fn shadow(&self, track: &Track, around: &Track, pictures: &mut Pictures) -> Option<Object> {
        let files = inside(&self.pack);
        let (moves, rig) = (one(&files, b"BCA0")?, &self.pieces.first()?.rig);
        let waist = rig.names.iter().position(|n| n == "waist")?;
        shadow(self.thing, 24, track, around, pictures, |frame| Some(rig.stand(&cgfx::pose(moves, frame, Some(rig))?, None)?.world[waist][3]))
    }

    fn object(&self, track: &Track, frames: &[Frame], pictures: &mut Pictures, flat: bool) -> Option<Object> {
        let files = inside(&self.pack);
        let moves = one(&files, b"BCA0");
        let animations = cgfx::MaterialTrack::read(&files)?;
        let mut out = Object { flat, meshes: vec![], joints: 0, states: vec![], shown: vec![] };
        let mut paints = vec![];
        let mut first = 0u16;
        for (i, p) in self.pieces.iter().enumerate() {
            let rig = &p.rig;
            let next = first.checked_add(u16::try_from(rig.joints()).ok()?)?;
            let mut ids = HashMap::<String, u32>::new();
            for (m, paint) in rig.order.iter().map(|&m| (m, &rig.materials[m])).filter(|&(m, _)| !rig.corners[m].is_empty()) {
                let mut register = |name: &str| {
                    if let Some(&id) = ids.get(name) { return Some(id); }
                    let picture = p.pictures.get(name)?;
                    if pictures.points + picture.width * picture.height > MOST_POINTS { return None; }
                    pictures.points += picture.width * picture.height;
                    let id = pictures.all.len() as u32;
                    pictures.all.push(picture.clone());
                    ids.insert(name.to_string(), id);
                    Some(id)
                };
                let Some(id) = register(&paint.texture) else { continue; };
                let mut patterns = HashMap::new();
                if let Some(track) = animations.get(&rig.paints[m]) {
                    for name in track.pictures() {
                        if let Some(id) = register(name) { patterns.insert(name.to_string(), id); }
                    }
                }
                let paint = Material { lined: paint.lined && self.thing != Thing::Around && !flat, ..paint.clone() };
                out.meshes.push(Mesh { paint, corners: rig.corners[m].iter().map(|&(j, c)| (first + j, c)).collect() });
                paints.push((i, m, id, patterns));
            }
            first = next;
        }
        out.joints = first as usize;
        let mut known = HashMap::new();
        let empty = HashMap::new();
        let turned = !flat && self.pieces.iter().any(|p| p.rig.faces_eye());
        for (k, now) in track.iter().enumerate() {
            let Some((frame, by)) = *now else { out.shown.push(NONE); continue; };
            // What is flat over the picture has the screen before it, not the camera of the scene. The field is made bigger after.
            let grown = if self.thing == Thing::Around { AROUND } else { 1. };
            let eye = turned.then(|| cgfx::Eye { axes: frames[k].axes(), at: std::array::from_fn(|i| (frames[k].eye[i] - by[i]) / grown) });
            let seen = eye.as_ref().map(|e| [e.axes[0], e.axes[1], e.axes[2], e.at].map(|r| r.map(f32::to_bits)));
            let key = (frame, by.map(f32::to_bits), seen);
            if let Some(&n) = known.get(&key) { out.shown.push(n); continue; }
            if (out.states.len() + 1) * out.joints > MOST_JOINTS { return None; }
            let pose = match moves { Some(d) => cgfx::pose(d, frame, self.pieces.first().map(|p| &p.rig))?, None => empty.clone() };
            let mut joints = Vec::with_capacity(out.joints);
            let mut hold = STILL;
            for (i, p) in self.pieces.iter().enumerate() {
                let stance = p.rig.stand(if p.held { &empty } else { &pose }, eye.as_ref())?;
                if i == 0 {
                    hold = p.rig.names.iter().position(|n| n == "head").map_or(STILL, |n| stance.world[n]);
                }
                for m in stance.joints {
                    let mut m = m?;
                    if p.held { m = then(&m, &hold); }
                    if self.thing == Thing::Around { m = m.map(|r| r.map(|v| v * AROUND)); }
                    m[3] = std::array::from_fn(|i| m[3][i] + by[i]);
                    if m.iter().flatten().any(|v| !v.is_finite()) { return None; }
                    joints.push(m);
                }
            }
            let looks = out.meshes.iter().zip(&paints).map(|(mesh, (i, m, picture, patterns))| {
                let track = animations.get(&self.pieces[*i].rig.paints[*m]);
                let (colour, placed) = track.map_or((mesh.paint.colour, mesh.paint.placed), |a| a.at(frame as f32, &mesh.paint));
                let picture = track.and_then(|a| a.picture(frame as f32)).and_then(|n| patterns.get(n)).copied().unwrap_or(*picture);
                Look { colour, placed, picture }
            }).collect();
            let id = out.states.len() as u32;
            out.states.push((joints, looks));
            out.shown.push(id);
            known.insert(key, id);
        }
        if out.meshes.is_empty() || out.states.is_empty() { return None; }
        out.merge();
        Some(out)
    }
}

fn ctr_player(faces: &Faces, (uid, team, kit): Role, read: &mut File) -> Option<(Vec<CtrPiece>, u32)> {
    let f = figure::Files::read(faces, uid, team, kit, read).or_else(|| figure::Files::read(faces, uid, team, 0, read))?;
    let colours = |n: usize| f.skins.get(n * 16..(n + 1) * 16).unwrap_or_default().chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]));
    let skin: Vec<_> = colours(0).zip(colours(f.skin)).collect();
    let mut pieces = vec![CtrPiece::read(&f.body, &f.cloth, &skin, false)?,
        CtrPiece::read(&f.head, &f.head, &skin, false)?, CtrPiece::read(&f.face, &f.face, &skin, true)?];
    if let Some(boots) = f.boots { pieces.push(CtrPiece::read(&boots, &boots, &skin, false)?); }
    Some((pieces, f.skeleton))
}

impl Object {
    /// Joints that always stand together become one.
    fn merge(&mut self) {
        let mut known: HashMap<Vec<u32>, u16> = HashMap::new();
        let (mut kept, mut to) = (vec![], vec![]);
        for j in 0..self.joints {
            let way: Vec<u32> = self.states.iter().flat_map(|(joints, _)| joints[j].into_iter().flatten().map(f32::to_bits)).collect();
            let next = known.len() as u16;
            to.push(*known.entry(way).or_insert_with(|| {
                kept.push(j);
                next
            }));
        }
        for (joints, _) in &mut self.states {
            *joints = kept.iter().map(|&j| joints[j]).collect();
        }
        for c in self.meshes.iter_mut().flat_map(|m| &mut m.corners) {
            c.0 = to[c.0 as usize];
        }
        self.joints = kept.len();
    }
}

impl Frame {
    /// The axes of the camera: across, up, and toward the eye.
    fn axes(&self) -> [[f32; 3]; 3] {
        let back = nitro::unit(std::array::from_fn(|i| self.eye[i] - self.look[i]));
        let across = nitro::unit(nitro::cross(self.up, back));
        [across, nitro::cross(back, across), back]
    }
}

/// The camera of a scene: its movement, and the name of its parts.
struct Camera {
    model: Vec<u8>,
    moves: Vec<u8>,
    clips: HashMap<String, Clip>,
}

impl Camera {
    fn at(&self, rig: &Rig, frame: usize) -> Option<Frame> {
        let pose = nitro::camera_pose(&self.moves, frame)?;
        let world = rig.stand(&|i| pose.get(i).copied().flatten(), None)?.world;
        let of = |name: &str| rig.names.iter().position(|n| n == name).map(|i| world[i][3]);
        let (eye, look) = (of("eye")?, of("lookat")?);
        let up = of("roll").map_or([0., 1., 0.], |r| std::array::from_fn(|i| r[i] - eye[i]));
        Some(Frame { eye, look, up })
    }
}

fn cast(script: &Script, ours: &[Role], theirs: &[Role]) -> Option<Vec<(Thing, Role)>> {
    // The players, in the order the script names them, and their side: `at` or `df` in their movements' names
    // (a few of the second also borrow one of the first).
    let mut who: Vec<(Thing, bool)> = vec![];
    for (_, act) in script.parts.iter().flat_map(|p| &p.acts) {
        if let Act::Move(t @ Thing::Player(..), name, _) = act {
            let defends = name.contains("_df_");
            match who.iter_mut().find(|w| w.0 == *t) {
                Some(w) => w.1 |= defends,
                None => who.push((*t, defends)),
            }
        }
    }
    who.truncate(MOST_PLAYERS);
    let own = who.iter().find(|(t, _)| matches!(t, Thing::Player(n, 0) if *n == script.user)).or(who.first()).copied()?;
    let (mut partners, mut rivals, mut given) = (ours.iter().skip(1).chain(ours).cycle(), theirs.iter().cycle(), HashMap::new());
    let mut roles = vec![];
    for (thing, side) in &who {
        let Thing::Player(n, _) = *thing else {
            continue;
        };
        let is_user = matches!(own.0, Thing::Player(u, _) if u == n);
        let role = match given.get(&n) {
            Some(role) => *role,
            None if is_user => *ours.first()?,
            None if *side == own.1 => *partners.next()?,
            None => *rivals.next()?,
        };
        given.insert(n, role);
        roles.push((*thing, role));
    }
    Some(roles)
}


/// The scene of a technique of an IE1 or IE2 cartridge, played by `ours` (who does it, then their partners)
/// and `theirs`. `None`: the technique has no scene of its own.
pub fn ds<R: Read + Seek>(nds: &mut NdsFile<R>, faces: &Faces, technique: u16, ours: &[Role], theirs: &[Role]) -> Option<Scene> {
    let mut read = figure::ds_files(nds);
    let row = tongues("logic/", "/command.dat").find_map(|p| read(&p, None))?.get(technique as usize * ROW..)?.get(..ROW)?.to_vec();
    if !(5..=8).contains(&row[0]) {
        return None;
    }
    let scene = u32_at(&row, 0x18).filter(|&n| n <= LAST_SCENE)?;
    let script = script(&packed(&mut read, "script/act", scene)?, scene, Header::Long)?;
    let asset = script.asset_scene;
    let camera = {
        let pack = packed(&mut read, "model/pac/cmr", asset * 100)?;
        let files = inside(&pack);
        Camera { model: one(&files, b"BMD0")?.to_vec(), moves: one(&files, b"BCA0")?.to_vec(), clips: clips(one(&files, b"CTB\0")?)? }
    };
    let effects = std::iter::once("effect3d/eff".to_string()).chain(tongues("effect3d/", "/eff")).find(|p| read(&format!("{p}.pkh"), None).is_some())?;

    let rig = Rig::read(&camera.model)?;
    let (mut parts, mut frames) = (vec![], vec![]);
    for p in &script.parts {
        let c = *camera.clips.get(&p.camera)?;
        let count = (c.last - c.first).max(0.) as usize + 1;
        if frames.len() + count > MOST_FRAMES {
            return None;
        }
        for k in 0..count {
            frames.push(camera.at(&rig, c.first as usize + k)?);
        }
        parts.push((p, count, 1. / (RATE * c.speed.max(0.05))));
    }

    let mut actors = vec![];
    for (thing, role) in cast(&script, ours, theirs)? {
        let Some((pieces, skeleton)) = player(faces, role, &mut read) else {
            continue;
        };
        let Some(pack) = packed(&mut read, "model/char/pcm", asset * 100 + skeleton) else {
            continue;
        };
        let Some(clips) = one(&inside(&pack), b"CTB\0").and_then(clips) else {
            continue;
        };
        actors.push(Actor { thing, pieces, pack, clips });
    }
    let ball = [asset * 100, asset * 100 + 1].into_iter().find_map(|n| packed(&mut read, "model/pac/bal_pac", n));
    for (thing, model) in script.balls() {
        let (Some(pack), Some(model)) = (&ball, packed(&mut read, "model/obj/ball_nsbmd", model)) else { continue };
        if let Some(clips) = one(&inside(pack), b"CTB\0").and_then(clips) {
            actors.push(Actor { thing, pieces: vec![Piece { model, cloth: None, held: false }], pack: pack.clone(), clips });
        }
    }
    for &(slot, number) in &script.effects {
        let Some(pack) = packed(&mut read, &effects, number) else {
            continue;
        };
        let files = inside(&pack);
        let (Some(model), Some(clips)) = (one(&files, b"BMD0").map(<[u8]>::to_vec), one(&files, b"CTB\0").and_then(clips)) else {
            continue;
        };
        actors.push(Actor { thing: Thing::Effect(slot), pieces: vec![Piece { model, cloth: None, held: false }], pack, clips });
    }

    if let Some(pieces) = around(STADIUM[usize::from(effects != "effect3d/eff")], &mut read) {
        actors.push(Actor { thing: Thing::Around, pieces, pack: vec![], clips: HashMap::new() });
    }

    let (mut pictures, mut objects) = (Pictures::default(), vec![]);
    for (i, actor) in actors.iter().enumerate() {
        let flat = script.effects.iter().any(|e| actor.thing == Thing::Effect(e.0) && e.1 < scene);
        if let Some(o) = actor.object(i, flat, &track(&parts, actor.thing, &actor.clips), &frames, &mut pictures) {
            objects.push(o);
        }
    }
    let field = track(&parts, Thing::Around, &HashMap::new());
    // On the ground, under the smoke and the lights.
    let shadows: Vec<Object> = actors.iter().filter(|a| matches!(a.thing, Thing::Player(..) | Thing::Ball(_)))
        .filter_map(|a| a.shadow(&track(&parts, a.thing, &a.clips), &field, &mut pictures)).collect();
    objects.splice(0..0, shadows);
    Some(Scene { parts: parts.iter().map(|p| (p.1 as u32, p.2)).collect(), frames, objects, pictures: pictures.all })
}

/// What a scene is heard at, and the longest one.
const HEARD: u32 = 32_728;
const MOST_SECONDS: f32 = 30.;

/// The files of a sound (`sedl`, then `swdl`), by name. IE1 keeps them one by one in `sound.pb`, `sound.ph` with the names,
/// places and sizes; IE2 two by two in `sound.pkb`, whose index (`sound.pkh`) has no names: each pair has its own inside.
fn sound_files(read: &mut File, name: &str) -> Option<(Vec<u8>, Vec<u8>)> {
    let u32s = |d: &[u8], at: usize| u32_at(d, at).map(|n| n as usize);
    let named = |d: &[u8], name: &str| d.split(|&c| c == 0).next().is_some_and(|n| n.eq_ignore_ascii_case(name.as_bytes()));
    let sed = format!("{name}.SED");
    for folder in tongues("sound/", "").chain(std::iter::once("sound".to_string())) {
        if let Some(index) = read(&format!("{folder}/sound.ph"), None) {
            let mut file = |name: &str| {
                let row = index.chunks_exact(32).find(|r| named(&r[..24], name))?;
                read(&format!("{folder}/sound.pb"), Some((u32s(row, 24)?, u32s(row, 28)?)))
            };
            if let (Some(a), Some(b)) = (file(&sed), file(&format!("{name}.SWD"))) {
                return Some((a, b));
            }
        }
        let Some(index) = read(&format!("{folder}/sound.pkh"), None) else { continue };
        let pack = format!("{folder}/sound.pkb");
        for row in index.chunks_exact(16) {
            let (at, size) = (u32s(row, 4)?, u32s(row, 8)?);
            if size < 0x40 || !read(&pack, Some((at + 0x30, 16))).is_some_and(|d| named(&d, &sed)) {
                continue;
            }
            let pair = read(&pack, Some((at, size)))?;
            let piece = |i: usize| Some(pair.get(u32s(&pair, i)?..)?.get(..u32s(&pair, i + 4)?)?.to_vec());
            return Some((piece(0)?, piece(8)?));
        }
    }
    None
}

/// What the scene of a technique of an IE1 or IE2 cartridge sounds like: how many samples a second, then the samples, left
/// and right, for the interface's `sceneSound.ts`.
pub fn ds_heard<R: Read + Seek>(nds: &mut NdsFile<R>, technique: u16) -> Option<Vec<u8>> {
    let mut read = figure::ds_files(nds);
    let row = tongues("logic/", "/command.dat").find_map(|p| read(&p, None))?.get(technique as usize * ROW..)?.get(..ROW)?.to_vec();
    let scene = u32_at(&row, 0x18).filter(|&n| (5..=8).contains(&row[0]) && n <= LAST_SCENE)?;
    let script = script(&packed(&mut read, "script/act", scene)?, scene, Header::Long)?;
    heard(&script, &mut read)
}

/// The same from an IE3 cartridge, whose sounds are of the same kind, in `sound.pkb` of each language, out of the archive.
pub fn ie3_heard<R: Read + Seek>(romfs: &mut RomFs3ds<R>, technique: u16) -> Option<Vec<u8>> {
    let archive = B123Index::open(romfs).ok()??;
    let trees = ie3_tree_order(romfs.product_code());
    let langs = ie3_lang_order(None);
    let command = trees.iter().flat_map(|tree| langs.iter().map(move |lang| format!("{lang}/{tree}/data_iz/logic/command.dat")))
        .find_map(|name| read_b123_table(&archive, romfs, &name))?;
    let row = command.get(technique as usize * IE3_COMMAND_RECORD..)?.get(..IE3_COMMAND_RECORD)?;
    let scene = u32_at(row, 0x1C).filter(|&n| (5..=8).contains(&row[0]) && n <= LAST_SCENE)?;
    let script = {
        let mut read = |path: &str, part: Option<(usize, usize)>| {
            let (at, whole) = trees.iter().find_map(|tree| archive.locate(&format!("{tree}/data_iz/{path}")))?;
            let (start, size) = part.unwrap_or((0, whole as usize));
            (start.checked_add(size)? as u64 <= whole as u64).then(|| romfs.read_range(at + start as u64, size).ok())?
        };
        script(&packed(&mut read, "script/act", scene)?, scene, Header::Short)?
    };
    heard(&script, &mut |path, part| {
        let (at, whole) = trees.iter().find_map(|tree| langs.iter().find_map(|lang| romfs.locate(&format!("{lang}/{tree}/data_iz/{path}"))))?;
        let (start, size) = part.unwrap_or((0, usize::try_from(whole).ok()?));
        (start.checked_add(size)? as u64 <= whole).then(|| romfs.read_range(at + start as u64, size).ok())?
    })
}

fn heard(script: &Script, read: &mut File) -> Option<Vec<u8>> {
    let (name, entry) = script.sound.as_ref()?;
    let (sed, swd) = sound_files(read, name)?;
    let sound = dse::render(&dse::Song::effect(&sed, *entry)?, &dse::Bank::parse(&swd)?, HEARD, 127, 64, MOST_SECONDS);
    Some(HEARD.to_le_bytes().into_iter().chain(sound.iter().flatten().flat_map(|s| ((s.clamp(-1., 1.) * 32767.) as i16).to_le_bytes())).collect())
}

/// Assign distinct players to the script's numbered participants. Each list has
/// the original choice first, then compatible teammates. Moving a less constrained
/// choice out of the way allows a participant with only one possible build to play.
fn match_roles(choices: &[Vec<Role>]) -> Option<Vec<Role>> {
    fn place(i: usize, choices: &[Vec<Role>], seen: &mut std::collections::HashSet<u16>, occupied: &mut HashMap<u16, usize>, selected: &mut [Option<Role>]) -> bool {
        for &role in &choices[i] {
            if !seen.insert(role.0) { continue; }
            if occupied.get(&role.0).copied().is_none_or(|old| place(old, choices, seen, occupied, selected)) {
                occupied.insert(role.0, i);
                selected[i] = Some(role);
                return true;
            }
        }
        false
    }
    let mut occupied = HashMap::new();
    let mut selected = vec![None; choices.len()];
    let mut order: Vec<_> = (0..choices.len()).collect();
    order.sort_by_key(|&i| choices[i].len());
    for i in order {
        if !place(i, choices, &mut std::collections::HashSet::new(), &mut occupied, &mut selected) { return None; }
    }
    selected.into_iter().collect()
}

/// A movement belongs to the body's actual skeleton. Using a different skeleton's
/// animation changes the lengths of its limbs, so no plain-motion fallback is valid.
fn ctr_movement(scene: u32, skeleton: u32, read: &mut File) -> Option<(Vec<u8>, HashMap<String, Clip>)> {
    let pack = packed(read, "model/char/pcm", scene * 100 + skeleton)?;
    let clips = clips(one(&inside(&pack), b"CTB\0")?)?;
    Some((pack, clips))
}

/// Some scenes only contain movements for certain body skeletons. Keep the technique
/// user, and recast the other numbered participants with real players of their side
/// whose cartridge animation has every clip they need: a build's set can also hold the
/// movements of one participant only ("Super trampoline du tonnerre", where the two
/// partners of another build than the user's were missing). The original cast is used
/// unchanged when it has all its movements.
fn ctr_cast(script: &Script, faces: &Faces, scene: u32, ours: &[Role], theirs: &[Role], read: &mut File) -> Option<(Vec<(Thing, Role)>, HashMap<u32, (Vec<u8>, HashMap<String, Clip>)>)> {
    let mut cast = cast(script, ours, theirs)?;
    // Resolve the actual kit and body first, just as ctr_player does (home-kit fallback).
    let mut resolved = HashMap::<Role, Option<u32>>::new();
    let mut skeleton_of = |role: Role, read: &mut File| {
        *resolved.entry(role).or_insert_with(|| figure::resolved_skeleton(faces, role.0, role.1, role.2, read)
            .or_else(|| figure::resolved_skeleton(faces, role.0, role.1, 0, read)))
    };
    let skeletons: Vec<_> = cast.iter().map(|(_, role)| skeleton_of(*role, read)).collect::<Option<_>>()?;
    let mut packs = HashMap::new();
    for &skeleton in &skeletons {
        packs.entry(skeleton).or_insert_with(|| ctr_movement(scene, skeleton, read));
    }
    let plays = |things: &[Thing], clips: &HashMap<String, Clip>| script.parts.iter().flat_map(|p| &p.acts).all(|(_, action)| match action {
        Act::Move(thing, name, _) if things.contains(thing) => clips.contains_key(name),
        _ => true,
    });
    let unread = skeletons.iter().any(|s| packs.get(s).is_none_or(Option::is_none));
    if unread || cast.iter().zip(&skeletons).any(|((thing, _), s)| packs[s].as_ref().is_some_and(|(_, clips)| !plays(&[*thing], clips))) {
        // Both scripted doubles and the original actor must retain the same player.
        let mut groups: Vec<(i32, Role, Vec<Thing>)> = vec![];
        for &(thing, role) in &cast {
            let Thing::Player(n, _) = thing else { continue; };
            if let Some(group) = groups.iter_mut().find(|g| g.0 == n) { group.2.push(thing); }
            else { groups.push((n, role, vec![thing])); }
        }
        let mut choices: Vec<Vec<Role>> = groups.iter().map(|(_, preferred, things)| {
            let primary = Some(preferred) == ours.first();
            let side = if ours.contains(preferred) { ours } else { theirs };
            std::iter::once(*preferred).chain(side.iter().copied().filter(|r| !primary && r.0 != preferred.0 && r.1 == preferred.1))
                .filter(|role| {
                    let Some(skeleton) = skeleton_of(*role, read) else { return false; };
                    packs.entry(skeleton).or_insert_with(|| ctr_movement(scene, skeleton, read)).as_ref().is_some_and(|(_, clips)| plays(things, clips))
                }).collect()
        }).collect();
        if !unread {
            // One nobody can play in full keeps their player, and the scene shows what it can of them.
            for (choice, group) in choices.iter_mut().zip(&groups) {
                if choice.is_empty() { choice.push(group.1); }
            }
        }
        match match_roles(&choices) {
            Some(picked) => for (thing, role) in &mut cast {
                let Thing::Player(n, _) = thing else { continue; };
                *role = picked[groups.iter().position(|g| g.0 == *n)?];
            },
            None if unread => return None,
            None => {}
        }
    }
    Some((cast, packs.into_iter().filter_map(|(skeleton, pack)| Some((skeleton, pack?))).collect()))
}

/// Assemble the same scene protocol from the 3DS cartridge. Missing original components
/// are not replaced with invented movements or effects.
pub fn ie3<R: Read + Seek>(romfs: &mut RomFs3ds<R>, faces: &Faces, technique: u16, ours: &[Role], theirs: &[Role]) -> Option<Scene> {
    let archive = B123Index::open(romfs).ok()??;
    let trees = ie3_tree_order(romfs.product_code());
    let command = trees.iter().flat_map(|tree| ie3_lang_order(None).into_iter().map(move |lang| format!("{lang}/{tree}/data_iz/logic/command.dat")))
        .find_map(|name| read_b123_table(&archive, romfs, &name))?;
    let row = command.get(technique as usize * IE3_COMMAND_RECORD..)?.get(..IE3_COMMAND_RECORD)?;
    if !(5..=8).contains(&row[0]) { return None; }
    let scene = u32_at(row, 0x1C).filter(|&n| n <= LAST_SCENE)?;
    let mut index_cache = HashMap::<String, Vec<u8>>::new();
    let mut read = |path: &str, part: Option<(usize, usize)>| {
        let mut names = trees.iter().map(|tree| format!("{tree}/data_iz/{path}"));
        let Some((start, size)) = part else {
            if let Some(bytes) = index_cache.get(path) { return Some(bytes.clone()); }
            let bytes = names.find_map(|name| read_b123_table(&archive, romfs, &name))?;
            if path.ends_with(".pkh") { index_cache.insert(path.into(), bytes.clone()); }
            return Some(bytes);
        };
        let (at, whole) = names.find_map(|name| archive.locate(&name))?;
        (start.checked_add(size)? as u64 <= whole as u64).then(|| romfs.read_range(at + start as u64, size).ok())?
    };
    let script = script(&packed(&mut read, "script/act", scene)?, scene, Header::Short)?;
    let asset = script.asset_scene;
    let camera = packed(&mut read, "model/pac/cmr", asset * 100)?;
    let files = inside(&camera);
    let moves = cgfx::CameraTrack::read(one(&files, b"BCA0")?)?;
    let camera_clips = clips(one(&files, b"CTB\0")?)?;
    let (mut parts, mut frames) = (vec![], vec![]);
    for p in &script.parts {
        let c = *camera_clips.get(&p.camera)?;
        let count = (c.last - c.first).max(0.) as usize + 1;
        if frames.len() + count > MOST_FRAMES { return None; }
        for k in 0..count {
            let [eye, look, up] = moves.at(c.first + k as f32);
            frames.push(Frame { eye, look, up });
        }
        parts.push((p, count, 1. / (RATE * c.speed.max(0.05))));
    }

    let mut actors = vec![];
    let (roles, movements) = ctr_cast(&script, faces, asset, ours, theirs, &mut read)?;
    for (thing, role) in roles {
        let (pieces, skeleton) = ctr_player(faces, role, &mut read)?;
        let (pack, clips) = movements.get(&skeleton)?.clone();
        actors.push(CtrActor { thing, pieces, pack, clips });
    }
    let ball = [asset * 100, asset * 100 + 1].into_iter().find_map(|n| packed(&mut read, "model/pac/bal_pac", n));
    for (thing, model) in script.balls() {
        let (Some(pack), Some(model)) = (&ball, packed(&mut read, "model/obj/ball_nsbmd", model)) else { continue };
        if let (Some(clips), Some(piece)) = (one(&inside(pack), b"CTB\0").and_then(clips), CtrPiece::read(&model, &model, &[], false)) {
            actors.push(CtrActor { thing, pieces: vec![piece], pack: pack.clone(), clips });
        }
    }
    for &(slot, number) in &script.effects {
        let Some(pack) = packed(&mut read, "effect3d/eff", number) else { continue; };
        let files = inside(&pack);
        let Some(piece) = one(&files, b"BMD0").and_then(|d| CtrPiece::read(d, d, &[], false)) else { continue; };
        let Some(clips) = one(&files, b"CTB\0").and_then(clips) else { continue; };
        actors.push(CtrActor { thing: Thing::Effect(slot), pieces: vec![piece], pack, clips });
    }
    // The scene renderer uses the same scene protocol for both generations; the arena is
    // read from the cartridge, not generated.
    if let Some(piece) = (|| {
        let model = packed(&mut read, "model/obj/mv_nsbmd", 12401)?;
        let cloth = packed(&mut read, "model/obj/mv_nsbtx", 12401)?;
        CtrPiece::read(&model, &cloth, &[], false)
    })() {
        actors.push(CtrActor { thing: Thing::Around, pieces: vec![piece], pack: vec![], clips: HashMap::new() });
    }

    let (mut pictures, mut objects) = (Pictures::default(), vec![]);
    let mut animated_player = false;
    for actor in &actors {
        let flat = script.effects.iter().any(|e| actor.thing == Thing::Effect(e.0) && e.1 < scene);
        let track = track(&parts, actor.thing, &actor.clips);
        if track.iter().all(Option::is_none) { continue; }
        let o = actor.object(&track, &frames, &mut pictures, flat);
        if matches!(actor.thing, Thing::Player(..)) {
            let o = o.as_ref()?;
            animated_player |= o.states.windows(2).any(|s| s[0].0 != s[1].0);
        }
        if let Some(o) = o { objects.push(o); }
    }
    let field = track(&parts, Thing::Around, &HashMap::new());
    let shadows: Vec<Object> = actors.iter().filter(|a| matches!(a.thing, Thing::Player(..) | Thing::Ball(_)))
        .filter_map(|a| a.shadow(&track(&parts, a.thing, &a.clips), &field, &mut pictures)).collect();
    objects.splice(0..0, shadows);
    animated_player.then_some(Scene { parts: parts.iter().map(|p| (p.1 as u32, p.2)).collect(), frames, objects, pictures: pictures.all })
}

/// The field of the scenes, with its stands and its goals.
fn around(field: u32, read: &mut File) -> Option<Vec<Piece>> {
    tongues("model/obj/", "/mv_nsb").find_map(|l| {
        let (model, cloth) = (packed(read, &format!("{l}md"), field)?, packed(read, &format!("{l}tx"), field)?);
        Some(vec![Piece { model, cloth: Some(cloth), held: false }])
    })
}

/// The places of a file kept once for each language: a cartridge has only its own.
fn tongues<'a>(before: &'a str, after: &'a str) -> impl Iterator<Item = String> + 'a {
    ["fr", "en", "it", "es", "de", "ja", "jp"].into_iter().map(move |l| format!("{before}{l}{after}"))
}

/// The models of a player in the kit of a team, and their build.
fn player(faces: &Faces, (uid, team, kit): Role, read: &mut File) -> Option<(Vec<Piece>, u32)> {
    let f = figure::Files::read(faces, uid, team, kit, read)?;
    let skin = |d: Vec<u8>| tanned(d, &f.skins, f.skin);
    let whole = |d: Vec<u8>, held| Piece { model: skin(d), cloth: None, held };
    let mut pieces = vec![Piece { model: f.body, cloth: Some(skin(f.cloth)), held: false }, whole(f.head, false), whole(f.face, true)];
    pieces.extend(f.boots.map(|d| whole(d, false)));
    Some((pieces, f.skeleton))
}

impl Scene {
    pub fn seconds(&self) -> f32 {
        self.parts.iter().map(|(n, lasts)| (n - 1) as f32 * lasts).sum()
    }

    /// The scene for the interface (`src/lib/scene.ts`), in little-endian, 32 bits a number:
    /// - the parts: how many, then for each how many frames it has and how long one lasts;
    /// - for each frame the camera: where it is, where it looks, what is up for it;
    /// - the pictures: how many, then for each its width, its height, its points (4 bytes);
    /// - the objects: how many, then for each: whether it is flat over the picture, how many joints,
    ///   states and meshes; the state shown at each frame (all ones: none); for each mesh how its texture
    ///   repeats (bits: across, down, turned over across, down) its sides drawn (front, back), then its
    ///   number on the console and one more (none: 0; 7 bits), whether it is laid whole, its turn among
    ///   what is seen through (8 bits), whether it hides what comes after it, whether a dark line runs around it,
    ///   how many corners, and the corners: the joint, the place, the place on the texture, the colour (one
    ///   byte each, and whether it has one), and for a line its normal (a signed byte each); for each state the joints (4 lines of 3), then for each mesh
    ///   its colour (4), its texture's scale, turn and move (2 each) and its picture.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out: Vec<u8> = vec![];
        let mut put = |v: u32| out.extend(v.to_le_bytes());
        put(self.parts.len() as u32);
        for (frames, lasts) in &self.parts {
            put(*frames);
            put(lasts.to_bits());
        }
        for f in &self.frames {
            f.eye.into_iter().chain(f.look).chain(f.up).for_each(|v| put(v.to_bits()));
        }
        put(self.pictures.len() as u32);
        for p in &self.pictures {
            put(p.width as u32);
            put(p.height as u32);
            p.rgba.chunks_exact(4).for_each(|c| put(u32::from_le_bytes([c[0], c[1], c[2], c[3]])));
        }
        put(self.objects.len() as u32);
        for o in &self.objects {
            [o.flat as usize, o.joints, o.states.len(), o.meshes.len()].into_iter().for_each(|v| put(v as u32));
            o.shown.iter().for_each(|&s| put(s));
            for m in &o.meshes {
                put(m.paint.repeat.into_iter().chain(m.paint.flip).chain(m.paint.sides).enumerate().fold(m.paint.number.map_or(0, |n| (1 + n as u32) << 6) | (m.paint.whole as u32) << 13 | (m.paint.turn as u32) << 14 | (m.paint.hides as u32) << 22 | (m.paint.lined as u32) << 23, |all, (i, on)| all | (on as u32) << i));
                put(m.corners.len() as u32);
                for (joint, c) in &m.corners {
                    put(*joint as u32);
                    c.at.into_iter().chain(c.uv).for_each(|v| put(v.to_bits()));
                    put(c.colour.map_or(0, |[r, g, b]| u32::from_le_bytes([r, g, b, 1])));
                    if m.paint.lined {
                        let [x, y, z] = nitro::unit(c.normal).map(|v| (v * 127.).round() as i8 as u8);
                        put(u32::from_le_bytes([x, y, z, 0]));
                    }
                }
            }
            for (joints, looks) in &o.states {
                joints.iter().flatten().flatten().for_each(|v| put(v.to_bits()));
                for l in looks {
                    l.colour.into_iter().chain(l.placed.scale).chain(l.placed.turn).chain(l.placed.by).for_each(|v| put(v.to_bits()));
                    put(l.picture);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn a_missing_skeleton_motion_never_falls_back_to_another_body() {
        let scene = 42u32;
        let mut ctb = vec![0u8; 32];
        ctb[..4].copy_from_slice(b"CTB\0");
        ctb[8..12].copy_from_slice(&32u32.to_le_bytes());
        let mut pack = vec![0u8; 12];
        pack[..4].copy_from_slice(&1u32.to_le_bytes());
        pack[4..8].copy_from_slice(&12u32.to_le_bytes());
        pack[8..12].copy_from_slice(&(ctb.len() as u32).to_le_bytes());
        pack.extend(ctb);
        let mut header = vec![0u8; 16];
        header[..4].copy_from_slice(&(scene * 100).to_le_bytes());
        header[8..12].copy_from_slice(&(pack.len() as u32).to_le_bytes());
        let mut read = |path: &str, part: Option<(usize, usize)>| match (path, part) {
            ("model/char/pcm.pkh", None) => Some(header.clone()),
            ("model/char/pcm.pkb", Some((0, size))) if size == pack.len() => Some(pack.clone()),
            _ => None,
        };
        assert!(ctr_movement(scene, 0, &mut read).is_some());
        assert!(ctr_movement(scene, 1, &mut read).is_none());
        assert!(ctr_movement(scene, 2, &mut read).is_none());
    }

    #[test]
    fn script_names_the_shared_asset_set_and_uses_it_for_default_effects() {
        use super::super::tests::{record, script as synthetic_script};
        let short = |index: u16, text: &[u8]| {
            let mut out = index.to_le_bytes().to_vec();
            out.extend([1, (4 + text.len() + 1) as u8]);
            out.extend(text); out.push(0); out
        };
        let build = |reference| synthetic_script(&[
            record(1, 0x304A, &[(1, reference)]),
            record(2, 0x3031, &[(1, 1), (1, 2)]),
            record(3, 0x3031, &[(1, 2), (1, 3), (1, 4)]), // an explicit shared effect keeps its own set
            record(4, 0x6013, &[]),
            record(5, 0x3048, &[(3, 0)]),
        ], &[short(5, b"synthetic_clip")]);
        let out = script(&build(200), 100, Header::Short).unwrap();
        assert_eq!(out.asset_scene, 200);
        assert_eq!(out.parts[0].asset_scene, 200);
        assert_eq!(out.effects, [(1, 20_002), (2, 403)]);
        assert!(script(&build(-1), 100, Header::Short).is_none());
        let next = synthetic_script(&[
            record(1, 0x304A, &[(1, 200)]),
            record(2, 0x3031, &[(1, 1), (1, 2)]),
            record(3, 0x6013, &[]), record(4, 0x3048, &[(3, 0)]),
            record(5, 0x304A, &[(1, 300)]),
            record(6, 0x3031, &[(1, 1), (1, 3)]), // the next outcome replaces the first
            record(7, 0x6013, &[]), record(8, 0x3048, &[(3, 1)]),
        ], &[short(4, b"first_clip"), short(8, b"second_clip")]);
        let out = script(&next, 100, Header::Short).unwrap();
        assert_eq!(out.asset_scene, 300);
        assert_eq!(out.effects, [(1, 30_003)]);
        assert_eq!(out.parts[0].camera, "second_clip");
    }

    #[test]
    fn a_double_of_the_player_is_put_away_when_the_script_says_so() {
        use super::super::tests::{record, script as synthetic_script};
        let text = [5u16.to_le_bytes().to_vec(), vec![1, 9], b"clip\0".to_vec()].concat();
        let all = synthetic_script(&[record(1, 0x6013, &[]), record(2, 0x6014, &[(1, 7)]), record(3, 0x3020, &[(1, 1), (1, 2)]), record(5, 0x3048, &[(3, 0)])], &[text]);
        let out = script(&all, 100, Header::Short).unwrap();
        assert!(matches!(out.parts[0].acts[..], [(at, Act::Gone(Thing::Player(1, 2)))] if at == 7.));
    }

    #[test]
    fn original_user_and_compatible_partners_are_kept_distinct() {
        let user = (1, 2, 1);
        let common = (2, 2, 0);
        let rare = (3, 2, 0);
        let choices = vec![vec![user], vec![rare, common], vec![rare]];
        assert_eq!(match_roles(&choices), Some(vec![user, common, rare]));
        assert!(match_roles(&[vec![user], vec![user]]).is_none());
    }

    /// IE3 camera tracks and effect textures, independently of scene assembly.
    #[test]
    #[ignore]
    fn real_ie3_camera_tracks() {
        use crate::cartridge_3ds::{B123Index, RomFs3ds};
        use crate::save_edit::{ie3_tree_order, read_b123_table};
        use super::super::cgfx::{self, CameraTrack};
        let path = std::env::var("IE_TEST_3DS").expect("real IE3 cartridge path");
        let mut romfs = RomFs3ds::open(Path::new(&path)).unwrap();
        let archive = B123Index::open(&mut romfs).unwrap().unwrap();
        let tree = ie3_tree_order(romfs.product_code())[0];
        let folder = format!("{tree}/data_iz");
        let header = archive.read_file(&mut romfs, &format!("{folder}/model/pac/cmr.pkh")).unwrap().unwrap();
        let (base, whole) = archive.locate(&format!("{folder}/model/pac/cmr.pkb")).unwrap();
        let index = super::super::entries(&header);
        let mut read = 0;
        for &(start, size) in index.values() {
            if start + size > whole as usize || size > 1 << 20 { continue; }
            let Ok(bytes) = romfs.read_range(base + start as u64, size) else { continue };
            let pack = super::super::unpacked(bytes);
            let Some(data) = one(&inside(&pack), b"BCA0") else { continue };
            let Some(camera) = CameraTrack::read(data) else { continue };
            for i in [0, camera.frames / 2, camera.frames - 1] {
                assert!(camera.at(i as f32).iter().flatten().all(|f| f.is_finite()));
            }
            read += 1;
        }
        println!("{read}/{} original camera tracks decoded", index.len());
        assert!(read > 300 && read * 100 >= index.len() * 95);
        // The command row supplies the 3DS scene number at 0x1C (rather than the DS's 0x18).
        let cmd = read_b123_table(&archive, &mut romfs, &format!("fr/{folder}/logic/command.dat"))
            .or_else(|| read_b123_table(&archive, &mut romfs, &format!("en/{folder}/logic/command.dat"))).unwrap();
        let data_header = read_b123_table(&archive, &mut romfs, &format!("{folder}/script/act.pkh")).unwrap();
        let (script_base, script_size) = archive.locate(&format!("{folder}/script/act.pkb")).unwrap();
        let script_index = super::super::entries(&data_header);
        let mut scripts = 0;
        for row in cmd.chunks_exact(crate::save_edit::IE3_COMMAND_RECORD).filter(|r| (5..=8).contains(&r[0])) {
            let Some(number) = u32_at(row, 0x1C) else { continue };
            let Some(&(start, size)) = script_index.get(&number) else { continue };
            if start + size > script_size as usize || size > 1 << 20 { continue; }
            let Ok(bytes) = romfs.read_range(script_base + start as u64, size) else { continue };
            let data = super::super::unpacked(bytes);
            if let Some(script) = script(&data, number, Header::Short) {
                assert!(index.contains_key(&(script.asset_scene * 100)), "the camera set named by the script");
                scripts += 1;
            }
        }
        println!("{scripts} active techniques with readable scene scripts");
        assert!(scripts > 200);
        let header = read_b123_table(&archive, &mut romfs, &format!("{folder}/effect3d/eff.pkh")).unwrap();
        let (base, whole) = archive.locate(&format!("{folder}/effect3d/eff.pkb")).unwrap();
        let (mut textured, mut animated) = (0, 0);
        for &(start, size) in super::super::entries(&header).values() {
            if start + size > whole as usize || size > 1 << 20 { continue; }
            let Ok(bytes) = romfs.read_range(base + start as u64, size) else { continue };
            let pack = super::super::unpacked(bytes);
            if let Some(model) = one(&inside(&pack), b"BMD0") {
                if cgfx::textures(model, &[]).is_some_and(|p| !p.is_empty()) { textured += 1; }
                let files = inside(&pack);
                if cgfx::Rig::read(model).is_some() && one(&files, b"BCA0").and_then(|d| cgfx::pose(d, 1, None)).is_some()
                    && cgfx::MaterialTrack::read(&files).is_some() { animated += 1; }
            }
        }
        println!("{textured} effect packs with readable textures; {animated} with animation and rig");
        assert!(textured > 100 && animated > 100);
    }

    #[test]
    #[ignore]
    fn real_ie3_scenes() {
        let path = std::env::var("IE_TEST_3DS").expect("real IE3 cartridge path");
        let mut romfs = RomFs3ds::open(Path::new(&path)).unwrap();
        let faces = Faces::ie3(&mut romfs).unwrap();
        let world = super::super::ie3::read(&mut romfs, Some("fr")).unwrap();
        let teams: Vec<_> = world.teams.iter().filter(|t| t.players.len() > 1).collect();
        let only = std::env::var("IE_TEST_TECHNIQUE").ok().and_then(|s| s.parse::<u16>().ok());
        // A list tests the shared scene references without rereading the cartridge for each one.
        let requested: Vec<u16> = std::env::var("IE_TEST_TECHNIQUES").ok().map(|s| s.split(',').map(|x| x.trim().parse().expect("technique ID")).collect()).unwrap_or_default();
        let limit = std::env::var("IE_TEST_SCENE_LIMIT").ok().and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
        let mut made = 0;
        for t in world.techniques.iter().filter(|t| t.kind != "skill" && only.is_none_or(|o| o == t.id) && (requested.is_empty() || requested.contains(&t.id))).take(limit) {
            // Match the wiki's castOf: the learner first, their teammates and an opposing team.
            let mut learners: Vec<_> = world.players.iter().filter(|p| !p.position.is_empty())
                .filter_map(|p| p.techniques.iter().find(|m| m[0] == t.id).map(|m| (p.uid, m[1]))).collect();
            learners.sort_by_key(|l| l.1);
            let uid = learners.iter().map(|l| l.0).find(|u| teams.iter().any(|t| t.players.iter().any(|p| p.uid == *u)));
            let own = teams.iter().copied().find(|t| t.players.iter().any(|p| Some(p.uid) == uid)).unwrap_or(teams[0]);
            let other = teams.iter().copied().find(|t| t.id != own.id).unwrap_or(own);
            let mut members = own.players.iter().collect::<Vec<_>>();
            members.sort_by_key(|p| if Some(p.uid) == uid || (uid.is_none() && t.kind == "catch" && p.position == "GK") { 0 }
                else if learners.iter().any(|l| l.0 == p.uid) { 1 } else if p.position == "GK" { 3 } else { 2 });
            let ours: Vec<Role> = members.into_iter().map(|p| (p.uid, own.id, u16::from(p.position == "GK"))).collect();
            let theirs: Vec<Role> = other.players.iter().filter(|p| p.position != "GK").map(|p| (p.uid, other.id, 0)).collect();
            let Some(s) = ie3(&mut romfs, &faces, t.id, &ours, &theirs) else { println!("{}: missing", t.id); continue; };
            assert!(s.frames.len() > 1);
            assert!(s.objects.iter().any(|o| o.states.len() > 1 && o.states.windows(2).any(|s| s[0].0 != s[1].0)));
            assert!(s.objects.iter().all(|o| o.shown.len() == s.frames.len() && o.shown.iter().all(|&id| id == NONE || (id as usize) < o.states.len())));
            println!("{}: {:.1}s, {} objects, {} textures, {} bytes", t.id, s.seconds(), s.objects.len(), s.pictures.len(), s.bytes().len());
            if let Ok(out) = std::env::var("IE_TEST_OUT") {
                std::fs::write(out, s.bytes()).unwrap();
            }
            if let Ok(d) = std::env::var("IE_TEST_DIR") {
                std::fs::write(Path::new(&d).join(format!("{}.scene", t.id)), s.bytes()).unwrap();
            }
            println!("SCENE {} {}", t.id, t.name);
            made += 1;
        }
        println!("{made} animated scenes");
        assert!(made > 0);
        if !requested.is_empty() {
            assert_eq!(made, requested.len(), "every explicitly requested scene must animate");
        }
    }

    /// With a real cartridge: IE_TEST_ROM=….nds (or IE_TEST_3DS=….3ds) cargo test --lib real_sounds -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_sounds() {
        let mut ctr = std::env::var("IE_TEST_3DS").ok().map(|p| RomFs3ds::open(Path::new(&p)).unwrap());
        let mut nds = std::env::var("IE_TEST_ROM").ok().map(|p| NdsFile::open(Path::new(&p)).unwrap());
        let world = ctr.as_mut().map_or_else(|| crate::world::read(nds.as_mut().unwrap()).unwrap(), |c| super::super::ie3::read(c, Some("fr")).unwrap());
        let only: Option<u16> = std::env::var("IE_TEST_TECHNIQUE").ok().and_then(|t| t.parse().ok());
        let (mut heard, mut silent) = (0, vec![]);
        for t in world.techniques.iter().filter(|t| t.kind != "skill" && only.is_none_or(|o| o == t.id)) {
            let sound = match &mut ctr { Some(c) => ie3_heard(c, t.id), None => ds_heard(nds.as_mut().unwrap(), t.id) }.unwrap_or_default();
            if sound.chunks_exact(2).skip(2).any(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs() > 1_000) {
                heard += 1;
                if let Ok(d) = std::env::var("IE_TEST_DIR") {
                    std::fs::write(Path::new(&d).join(format!("{}.pcm", t.id)), &sound).unwrap();
                }
            } else {
                silent.push((t.id, t.name.clone(), sound.len()));
            }
        }
        println!("{heard} heard, silent: {silent:?}");
        assert!(heard > silent.len() * 10);
    }

    /// With a real cartridge: IE_TEST_ROM=….nds cargo test --lib real_scenes -- --ignored --nocapture
    /// Every scene; writes that of IE_TEST_TECHNIQUE to IE_TEST_OUT.
    #[test]
    #[ignore]
    fn real_scenes() {
        let var = |name: &str| std::env::var(name).ok();
        let Some(mut nds) = var("IE_TEST_ROM").and_then(|p| NdsFile::open(Path::new(&p)).ok()) else {
            return;
        };
        let (faces, world) = (Faces::ds(&mut nds).unwrap(), crate::world::read(&mut nds).unwrap());
        let cast = |i: usize| -> Vec<Role> { world.teams[i].players.iter().skip(5).map(|p| (p.uid, world.teams[i].id, 0)).collect() };
        let teams: Vec<usize> = (0..world.teams.len()).filter(|&i| world.teams[i].players.len() > 10).collect();
        let (ours, theirs) = (cast(teams[0]), cast(teams[1]));
        let only: Option<u16> = var("IE_TEST_TECHNIQUE").and_then(|t| t.parse().ok());
        let (mut made, mut missing, mut size, mut most, start) = (0, vec![], 0, 0, std::time::Instant::now());
        for t in world.techniques.iter().filter(|t| t.kind != "skill" && only.is_none_or(|o| o == t.id)) {
            let Some(s) = ds(&mut nds, &faces, t.id, &ours, &theirs) else {
                missing.push((t.id, t.name.clone()));
                continue;
            };
            let b = s.bytes();
            if let Some(d) = var("IE_TEST_DIR") {
                std::fs::write(Path::new(&d).join(format!("{}.scene", t.id)), &b).unwrap();
            }
            if let (Some(_), Some(out)) = (only, var("IE_TEST_OUT")) {
                println!("{}: {:.1} s, {} parts, {} objects, {} pictures", t.name, s.seconds(), s.parts.len(), s.objects.len(), s.pictures.len());
                for o in &s.objects {
                    println!("  flat {} joints {} states {} meshes {} corners {}", o.flat, o.joints, o.states.len(), o.meshes.len(), o.meshes.iter().map(|m| m.corners.len()).sum::<usize>());
                }
                std::fs::write(out, &b).unwrap();
            }
            (made, size, most) = (made + 1, size + b.len(), most.max(b.len()));
        }
        println!("{made} scenes, {} missing, {} bytes each, {most} at most, {:?} each", missing.len(), size / made.max(1), start.elapsed() / (made as u32).max(1));
        println!("{:?}", &missing[..missing.len().min(60)]);
        assert!(made > missing.len());
    }
}
