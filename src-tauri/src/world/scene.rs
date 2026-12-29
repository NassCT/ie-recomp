//! The scene of a special technique, played from the player's own cartridge the way the matches of IE1
//! and IE2 do it. Everything is data of the game:
//! - `command.dat`: the number of the scene (0x18), shared by the files below;
//! - `script/act`: its script, a list of parts. Each starts together the movements of the players
//!   (`3026`), of the ball (`302e`), of the effects (`3038`) and of the camera (`3048`), by the names of
//!   their parts (`CTB`: first and last frame, speed); the next one waits for the camera's end (`6013`);
//! - `model/char/pcm`, the players' movements, one for each build, `model/pac/cmr`, `model/pac/bal_pac`
//!   and `effect3d/eff`, those of the camera, of the ball and of the effects, with the effects' models.
//!
//! Read from the files, and compared with pictures of the game, not followed in its code.

use super::faces::Faces;
use super::figure::{self, packed, tanned, File};
use super::nitro::{self, then, Change, Corner, Material, Matrix, Picture, Placed, Rig, Textures, STILL};
use super::{records, strings, u32_at, Header};
use crate::nds::NdsFile;
use std::collections::HashMap;
use std::io::{Read, Seek};

const ROW: usize = 28;
/// The field of the player's own school (`mv01g01`: 1 600 + 3 600 * 1 + 1), and in IE2, once built again.
const SCHOOL: [u32; 2] = [5201, 8801];
/// The fields are made five times smaller than the players of the scenes: the goal is then where the game shows it.
const AROUND: f32 = 5.;
/// The frames of a movement in a second, at the speed 1; the scripts count in 60ths.
const RATE: f32 = 15.;
const TICKS: f32 = 60.;
/// Far more than any scene's: a false file stops there.
const MOST_FRAMES: usize = 2_000;
const MOST_PLAYERS: usize = 12;
const MOST_EFFECTS: usize = 32;
const MOST_CLIPS: usize = 256;
const MOST_JOINTS: usize = 1 << 20; // over the states of an object
const LAST_SCENE: u32 = 1_000_000;
const MOST_POINTS: usize = 1 << 21;

/// Who plays a scene: a player, the team whose kit they wear, and which of its kits.
pub type Role = (u16, u16, u16);

/// A part of a movement: its name, its first and last frames, its speed.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Clip {
    first: f32,
    last: f32,
    speed: f32,
}

fn clips(d: &[u8]) -> Option<HashMap<String, Clip>> {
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
fn inside(d: &[u8]) -> Vec<&[u8]> {
    let count = u32_at(d, 0).unwrap_or(0).min(32) as usize;
    (0..count).filter_map(|i| d.get(u32_at(d, 4 + 8 * i)? as usize..)?.get(..u32_at(d, 8 + 8 * i)? as usize)).collect()
}
fn one<'a>(files: &[&'a [u8]], name: &[u8; 4]) -> Option<&'a [u8]> {
    files.iter().find(|f| f.starts_with(name)).copied()
}

/// What a script moves: a player (who, and which of their doubles), the ball, an effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Thing {
    Player(i32, i32),
    Ball,
    Effect(i32),
    /// The field and its stands.
    Around,
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Move(Thing, String, bool),
    /// An effect put away.
    Gone(Thing),
    /// The field put elsewhere, for the scenes with a background of their own.
    Away([f32; 3]),
}

/// A part of a scene: the camera's movement, and what happens at which 60th of a second.
#[derive(Clone, Debug, Default, PartialEq)]
struct Part {
    camera: String,
    acts: Vec<(f32, Act)>,
}

/// What a script says, for the outcome it gives first.
#[derive(Clone, Debug, Default, PartialEq)]
struct Script {
    parts: Vec<Part>,
    /// The effects: which of the scene's files each is (or one of all scenes), its place and size on the screen.
    effects: Vec<(i32, u32)>,
    ball: i32,
    /// Who the technique is shown for.
    user: i32,
}

fn script(d: &[u8], scene: u32, header: Header) -> Option<Script> {
    let (lines, end) = records(d);
    let words: HashMap<(u16, u16), &[u8]> = strings(d.get(end..)?, header).into_iter().map(|(r, a, t)| ((r, a), t)).collect();
    let mut out = Script { user: 1, ..Default::default() };
    let (mut at, mut choice): (f32, Option<bool>) = (0., None); // `choice`: inside one, whether its first case was read
    let mut skip = false;
    for r in &lines {
        let n = |i: usize| r.int(i).unwrap_or(0);
        let word = |i: u16| words.get(&(r.index, i)).map(|t| String::from_utf8_lossy(t).to_string());
        // Its effects loaded again: another version of the scene follows, the one a match shows ("Main céleste" of IE2, first
        // with a second hand, blue, over its own).
        if r.op == 0x3031 && !skip && out.parts.iter().any(|p| !p.camera.is_empty()) && out.effects.iter().any(|e| e.0 == n(0)) {
            (out.parts, out.effects) = (vec![], vec![]);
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
            0x3029 => out.ball = n(1),
            0x3078 => out.user = n(0),
            0x3031 if out.effects.len() < MOST_EFFECTS => out.effects.push((n(0), (if n(2) != 0 { n(2) as u32 } else { scene }).checked_mul(100)?.checked_add(n(1) as u32)?)),
            0x3048 => out.parts.last_mut()?.camera = word(1)?,
            _ => {
                let act = match r.op {
                    0x3026 => word(3).map(|w| Act::Move(Thing::Player(n(0), n(1)), w, false)),
                    0x302E if n(0) == 0 => word(2).map(|w| Act::Move(Thing::Ball, w, false)),
                    0x3038 => word(2).map(|w| Act::Move(Thing::Effect(n(0)), w, n(2) == 1)),
                    0x3032 => Some(Act::Gone(Thing::Effect(n(0)))),
                    0x3071 => Some(Act::Away([r.number(0)?, r.number(1)?, r.number(2)?])),
                    _ => None,
                };
                let Some(act) = act else { continue };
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
    (!out.parts.is_empty()).then_some(out)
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
            out.push(frame.map(|f| (f, by)));
            if k + 1 < *frames {
                since += lasts;
            }
        }
    }
    out
}

impl Actor {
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
            for (m, paint) in rig.materials.iter().enumerate().filter(|&(m, _)| !rig.corners[m].is_empty()) {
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
                let mut shown = (&mesh.paint.texture, &mesh.paint.palette);
                for (_, c) in changes.iter().flatten().filter(|(n, _)| n == name) {
                    look.colour = c.colour.unwrap_or(look.colour);
                    look.placed = c.placed.unwrap_or(look.placed);
                    shown = c.picture.as_ref().map_or(shown, |(t, p)| (t, p));
                }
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
        let pose = nitro::pose(&self.moves, frame)?;
        let world = rig.stand(&|i| pose.get(i).copied().flatten(), None)?.world;
        let of = |name: &str| rig.names.iter().position(|n| n == name).map(|i| world[i][3]);
        let (eye, look) = (of("eye")?, of("lookat")?);
        let up = of("roll").map_or([0., 1., 0.], |r| std::array::from_fn(|i| r[i] - eye[i]));
        Some(Frame { eye, look, up })
    }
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
    let camera = {
        let pack = packed(&mut read, "model/pac/cmr", scene * 100)?;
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
        let Some((pieces, build)) = player(faces, role, &mut read) else {
            continue;
        };
        let Some(pack) = [build, 0].into_iter().find_map(|b| packed(&mut read, "model/char/pcm", scene * 100 + b)) else {
            continue;
        };
        let Some(clips) = one(&inside(&pack), b"CTB\0").and_then(clips) else {
            continue;
        };
        actors.push(Actor { thing: *thing, pieces, pack, clips });
    }
    let ball = [scene * 100, scene * 100 + 1].into_iter().find_map(|n| packed(&mut read, "model/pac/bal_pac", n));
    if let (Some(pack), Some(model)) = (ball, packed(&mut read, "model/obj/ball_nsbmd", script.ball.max(0) as u32)) {
        if let Some(clips) = one(&inside(&pack), b"CTB\0").and_then(clips) {
            actors.push(Actor { thing: Thing::Ball, pieces: vec![Piece { model, cloth: None, held: false }], pack, clips });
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

    if let Some(pieces) = around(SCHOOL[usize::from(effects != "effect3d/eff")], &mut read) {
        actors.push(Actor { thing: Thing::Around, pieces, pack: vec![], clips: HashMap::new() });
    }

    let (mut pictures, mut objects) = (Pictures::default(), vec![]);
    for (i, actor) in actors.iter().enumerate() {
        let flat = script.effects.iter().any(|e| actor.thing == Thing::Effect(e.0) && e.1 < scene);
        if let Some(o) = actor.object(i, flat, &track(&parts, actor.thing, &actor.clips), &frames, &mut pictures) {
            objects.push(o);
        }
    }
    Some(Scene { parts: parts.iter().map(|p| (p.1 as u32, p.2)).collect(), frames, objects, pictures: pictures.all })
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
    Some((pieces, faces.body(uid)?.build))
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
    ///   repeats (bits: across, down, turned over across, down) and its sides drawn (front, back), how
    ///   many corners, and the corners: the joint, the place, the place on the texture, the colour (one
    ///   byte each, and whether it has one); for each state the joints (4 lines of 3), then for each mesh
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
                put(m.paint.repeat.into_iter().chain(m.paint.flip).chain(m.paint.sides).enumerate().fold(0, |all, (i, on)| all | (on as u32) << i));
                put(m.corners.len() as u32);
                for (joint, c) in &m.corners {
                    put(*joint as u32);
                    c.at.into_iter().chain(c.uv).for_each(|v| put(v.to_bits()));
                    put(c.colour.map_or(0, |[r, g, b]| u32::from_le_bytes([r, g, b, 1])));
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

    /// IE3 camera tracks and effect textures, without enabling an incomplete scene in the wiki.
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
            if script(&data, number, Header::Short).is_some() { scripts += 1; }
        }
        println!("{scripts} active techniques with readable scene scripts");
        assert!(scripts > 200);
        let header = read_b123_table(&archive, &mut romfs, &format!("{folder}/effect3d/eff.pkh")).unwrap();
        let (base, whole) = archive.locate(&format!("{folder}/effect3d/eff.pkb")).unwrap();
        let mut textured = 0;
        for &(start, size) in super::super::entries(&header).values() {
            if start + size > whole as usize || size > 1 << 20 { continue; }
            let Ok(bytes) = romfs.read_range(base + start as u64, size) else { continue };
            let pack = super::super::unpacked(bytes);
            if let Some(model) = one(&inside(&pack), b"BMD0") {
                if cgfx::textures(model, &[]).is_some_and(|p| !p.is_empty()) { textured += 1; }
            }
        }
        println!("{textured} effect packs with readable textures");
        assert!(textured > 100);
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
