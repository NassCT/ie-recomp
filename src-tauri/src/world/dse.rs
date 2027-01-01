//! Player for one DSE sound effect ("sedl" entry) with its wave bank ("swdl"), ported from
//! native_sound.cpp: the driver's integer arithmetic on its 100 Hz tick, sinc-interpolated mixing.
//! Damaged files give None, silence or a stopped track, never a panic.

use std::sync::OnceLock;

const VERSION: u16 = 0x415;
/// That of the 3DS: the same player, but the chunks of a bank are in a table and each sample is a `CWAV` file.
const VERSION_3DS: u16 = 0x480;
const STEP_SIZE: [i32; 89] = [7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767];
const INDEX_DELTA: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
/// Envelope durations in ms: the short table is times the multiplier, the long one is for 0.
const SHORT_MS: [u16; 128] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 35, 40, 45, 51, 57, 64, 72, 80, 88, 98, 109, 120, 131, 144, 158, 172, 188, 204, 222, 240, 260, 281, 303, 327, 352, 378, 406, 435, 466, 498, 532, 568, 606, 645, 686, 729, 775, 822, 871, 923, 977, 1030, 1090, 1150, 1220, 1280, 1350, 1420, 1570, 1650, 1740, 1820, 1910, 2010, 2100, 2200, 2310, 2410, 2520, 2640, 2750, 2880, 3000, 3130, 3260, 3400, 3550, 3690, 3840, 4000, 4160, 4330, 4500, 4670, 4850, 5040, 5230, 5430, 5630, 5840, 6050, 6270, 6490, 6720, 6960, 7200, 7450, 7710, 7970, 8240, 8520, 8800, 9090, 10000, 32767];
const LONG_MS: [u32; 128] = [0, 4, 7, 10, 15, 21, 28, 36, 46, 58, 72, 87, 104, 123, 145, 168, 195, 224, 255, 290, 327, 368, 412, 460, 511, 566, 626, 689, 757, 830, 907, 989, 1076, 1168, 1266, 1369, 1478, 1593, 1714, 1842, 1976, 2117, 2264, 2419, 2581, 2750, 2928, 3113, 3306, 3507, 3717, 3935, 4161, 4398, 4643, 4897, 5161, 5435, 5719, 6013, 6318, 6633, 6958, 7295, 7642, 8001, 8372, 8754, 9147, 9552, 9970, 10399, 10842, 11296, 11764, 12244, 12737, 13244, 13764, 14298, 14846, 15407, 15983, 16573, 17177, 17796, 18430, 19079, 19743, 20422, 21116, 21826, 22552, 23294, 24051, 24825, 25615, 26422, 27245, 28085, 28942, 29816, 30707, 31616, 32542, 33486, 34447, 35426, 36424, 37440, 38474, 39527, 40598, 41688, 42797, 43925, 45073, 46240, 47426, 48632, 49858, 51104, 52370, 53656, 54962, 2147483647, 0, 0]; // the C++ gives 126 values: the last two are 0
/// Pauses 0x80-0x8F, in ticks.
const FIXED_PAUSE: [u8; 16] = [96, 72, 64, 48, 36, 32, 24, 18, 16, 12, 9, 8, 6, 4, 3, 2];
/// Bytes after each event 0x90-0xFF; '-' for codes the driver does not know.
const LENGTHS: &[u8; 112] = b"011231--00--100-11--11--21111--30111211-----1-110--1-------2----111232222--154-1113154-1113-54-15423--1-2-------";

const VOICES: usize = 16;
const SOUNDS: usize = 40;
const HELD_NOTES: usize = 128;
const TICK_US: i32 = 10000;
const LFO_FULL: i32 = 0x1000000;
const BUS_HALF: i32 = 0xFFB0FF; // the channel timers' clock, 33513982 / 2 Hz
const GLIDE_MS: f64 = 4.0; // a sound's volume moves
const CUT_MS: f64 = 2.0; // a cut sound fades
const TAPS: usize = 8;
const PHASES: usize = 1024;

/// Limits against damaged files, far above what the games' files hold.
const MAX_PCM: usize = 1 << 24;
const MAX_SPLITS: usize = 1 << 14;
const MAX_TRACKS: usize = 32;
const MAX_EVENTS: u32 = 2_000_000;
const MAX_FRAMES: usize = 1 << 25;

/// The changes of a voice, applied to its channel at the end of the tick.
const START: u16 = 1;
const STOP: u16 = 2;
const TIMER: u16 = 0x10;
const VOLUME: u16 = 0x20;
const PAN: u16 = 0x40;

/// Envelope stages.
const IDLE: u8 = 0;
const SILENT: u8 = 2;
const ATTACK: u8 = 3;
const HOLD: u8 = 4;
const DECAY: u8 = 5;
const DECAY2: u8 = 6;
const RELEASE: u8 = 7;
const OVER: u8 = 8;

fn bytes<const N: usize>(d: &[u8], at: usize) -> Option<[u8; N]> {
    d.get(at..at.checked_add(N)?)?.try_into().ok()
}
fn le16(d: &[u8], at: usize) -> Option<u16> {
    bytes(d, at).map(u16::from_le_bytes)
}
fn le32(d: &[u8], at: usize) -> Option<u32> {
    bytes(d, at).map(u32::from_le_bytes)
}

// --- bank ---------------------------------------------------------------------------------

#[derive(Default)]
struct Sample {
    id: u16,
    adpcm: bool,
    loops: bool,
    loop_start: u32, // in samples
    pcm: Vec<i16>,
}

struct Split {
    low_key: u8,
    high_key: u8,
    low_vel: u8,
    high_vel: u8,
    bend_range: u8,
    sample: u16,
    fine_tune: u8,
    coarse_tune: i8,
    transpose: i8,
    volume: u8,
    pan: u8,
    key_group: u8,
    /// multiplier, attack level, attack, decay, sustain, hold, decay 2, release
    env: [u8; 8],
}

/// Which voices the splits of a group may use, how many at once (id 0: no limit), and priority.
#[derive(Clone, Copy)]
struct KeyGroup {
    id: u8,
    max_voices: u8,
    priority: u8,
    low_voice: u8,
    high_voice: u8,
}

/// A program's low-frequency oscillator (tremolo, vibrato, auto-pan); mode 0: off.
#[derive(Clone, Copy, Default)]
struct Lfo {
    mode: u8,
    dest: u8, // 1 pitch, 2 volume, 3 pan
    shape: u8,
    amplitude: i32,
    period_ms: u16,
    delay_ms: u16,
    fade_ms: u16,
}

struct Program {
    id: u16,
    volume: u8,
    lfos: [Lfo; 4],
    splits: Vec<Split>,
}

/// A wave bank ("swdl"): samples and programs sorted by id, and key groups.
pub struct Bank {
    id: u16,
    samples: Vec<Sample>,
    programs: Vec<Program>,
    key_groups: Vec<KeyGroup>,
}

/// IMA-ADPCM as the DS decodes it.
/// The first side of a 3DS sound file (`CWAV`), and where it starts again.
fn cwav(d: &[u8], most: usize) -> Option<(Vec<i16>, Option<u32>)> {
    let d = d.get(..le32(d, 0x0C).filter(|_| d.starts_with(b"CWAV"))? as usize)?;
    let (info, data) = (le32(d, 0x18)? as usize, le32(d, 0x24)? as usize);
    let (info, data) = (d.get(info..)?, d.get(data..)?.get(8..)?);
    let (codec, loops) = (*info.get(8)?, *info.get(9)? != 0);
    let (from, count) = (le32(info, 0x10)?, le32(info, 0x14)? as usize);
    if count > most {
        return None;
    }
    let sides = info.get(0x1C..)?;
    let side = sides.get(le32(sides, 8)? as usize..)?;
    let data = data.get(le32(side, 4)? as usize..)?;
    let pcm: Vec<i16> = match codec {
        0 => data.iter().take(count).map(|&b| (b as i8 as i16) << 8).collect(),
        1 => data.chunks_exact(2).take(count).map(|c| i16::from_le_bytes([c[0], c[1]])).collect(),
        2 => {
            let set = side.get(le32(side, 0x0C)? as usize..)?;
            let weights = (0..16).map(|i| Some(le16(set, 2 * i)? as i16 as i32)).collect::<Option<Vec<_>>>()?;
            let (mut last, mut before) = (le16(set, 0x22)? as i16 as i32, le16(set, 0x24)? as i16 as i32);
            let mut out = Vec::with_capacity(count.min(data.len() * 2));
            // Frames of eight bytes: which weights and which scale, then 14 samples of four bits.
            for frame in data.chunks(8).take(count.div_ceil(14)) {
                let (scale, set) = (frame[0] & 15, (frame[0] >> 4 & 7) as usize * 2);
                for code in frame[1..].iter().flat_map(|b| [b >> 4, b & 15]) {
                    let step = ((code as i32) << 28 >> 28) * (1 << scale) * 2048;
                    let sample = ((step + 1024).wrapping_add(weights[set] * last).wrapping_add(weights[set + 1] * before) >> 11).clamp(-32768, 32767);
                    (before, last) = (last, sample);
                    out.push(sample as i16);
                }
            }
            out.truncate(count);
            out
        }
        _ => return None,
    };
    Some((pcm, loops.then_some(from)))
}

fn decode_adpcm(data: &[u8]) -> Vec<i16> {
    let [a, b, c, _, rest @ ..] = data else { return Vec::new() };
    let mut sample = i16::from_le_bytes([*a, *b]) as i32;
    let mut index = ((c & 0x7F) as i32).clamp(0, 88);
    let mut out = Vec::with_capacity(rest.len() * 2);
    for &byte in rest {
        for code in [byte & 15, byte >> 4] {
            let step = STEP_SIZE.get(index as usize).copied().unwrap_or(0);
            let mut delta = step / 8;
            if code & 1 != 0 {
                delta += step / 4;
            }
            if code & 2 != 0 {
                delta += step / 2;
            }
            if code & 4 != 0 {
                delta += step;
            }
            sample = (sample + if code & 8 != 0 { -delta } else { delta }).clamp(-0x7FFF, 0x7FFF);
            index = (index + INDEX_DELTA.get((code & 7) as usize).copied().unwrap_or(0)).clamp(0, 88);
            out.push(sample as i16);
        }
    }
    out
}

impl Bank {
    pub fn parse(d: &[u8]) -> Option<Bank> {
        if d.len() < 0x50 || !d.starts_with(b"swdl") || ![VERSION, VERSION_3DS].contains(&le16(d, 0x0C)?) {
            return None;
        }
        let ctr = le16(d, 0x0C)? == VERSION_3DS;
        let mut bank = Bank { id: le16(d, 0x0E)?, samples: Vec::new(), programs: Vec::new(), key_groups: Vec::new() };
        let (wave_slots, program_slots) = (le16(d, 0x46)? as usize, le16(d, 0x48)? as usize);
        let (mut wavi, mut prgi, mut pcmd) = (None, None, None);
        let mut p = if ctr { 0x60 } else { 0x50usize };
        while p.checked_add(16)? <= d.len() {
            let len = le32(d, p + 0x0C)? as usize;
            let start = if ctr { le32(d, p + 8)? as usize } else { p + 16 };
            let end = start.checked_add(len)?;
            let body = d.get(start..end)?;
            match &bytes::<4>(d, p)? {
                b"wavi" => wavi = Some(body),
                b"prgi" => prgi = Some(body),
                b"pcmd" => pcmd = Some(body),
                b"kgrp" => {
                    for g in body.chunks_exact(8).take(*d.get(0x4A)? as usize) {
                        if let [id, _, max_voices, priority, low_voice, high_voice, ..] = *g {
                            bank.key_groups.push(KeyGroup { id, max_voices, priority, low_voice, high_voice });
                        }
                    }
                }
                b"eod " => break,
                _ => {}
            }
            p = if ctr { p + 16 } else { end.checked_add(15)? & !15 }; // chunks start on 16 bytes
        }

        let wavi = wavi?;
        if wave_slots * 2 > wavi.len() {
            return None;
        }
        let mut decoded = 0usize;
        for i in 0..wave_slots {
            let off = le16(wavi, i * 2)? as usize;
            if off == 0 {
                continue;
            }
            let e = wavi.get(off..off + 0x40)?;
            let mut s = Sample { id: i as u16, loops: *e.get(0x15)? != 0, ..Default::default() };
            if ctr {
                let sound = pcmd.and_then(|c| c.get(le32(e, 0x24)? as usize..)).and_then(|d| cwav(d, MAX_PCM - decoded));
                if let Some((pcm, loops)) = sound {
                    decoded += pcm.len();
                    (s.loops, s.loop_start, s.pcm) = (loops.is_some(), loops.unwrap_or(0), pcm);
                }
                s.loops &= (s.loop_start as usize) < s.pcm.len();
                bank.samples.push(s);
                continue;
            }
            let (format, rate) = (le16(e, 0x12)?, le32(e, 0x20)?);
            let (pos, loop_words, len_words) = (le32(e, 0x24)? as u64, le32(e, 0x28)?, le32(e, 0x2C)?);
            let size = loop_words.wrapping_add(len_words) as u64 * 4;
            let data = pcmd.filter(|c| pos + size <= c.len() as u64 && rate != 0);
            if let Some(src) = data.and_then(|c| c.get(pos as usize..(pos + size) as usize)) {
                decoded = decoded.checked_add(src.len().checked_mul(2)?)?;
                if decoded > MAX_PCM {
                    return None;
                }
                match format {
                    0x200 => {
                        s.adpcm = true;
                        s.pcm = decode_adpcm(src);
                        s.loop_start = if loop_words >= 1 { (loop_words - 1).wrapping_mul(8) } else { 0 };
                    }
                    0x100 => {
                        s.pcm = src.chunks_exact(2).map(|c| le16(c, 0).unwrap_or(0) as i16).collect();
                        s.loop_start = loop_words.wrapping_mul(2);
                    }
                    0x000 => {
                        s.pcm = src.iter().map(|&b| (b as i8 as i16) << 8).collect();
                        s.loop_start = loop_words.wrapping_mul(4);
                    }
                    _ => {}
                }
            }
            // samples without data stay silent
            if s.loop_start as usize >= s.pcm.len() {
                s.loops = false;
            }
            bank.samples.push(s);
        }

        let Some(prgi) = prgi else { return Some(bank) };
        if program_slots * 2 > prgi.len() {
            return None;
        }
        let mut total_splits = 0;
        for i in 0..program_slots {
            let off = le16(prgi, i * 2)? as usize;
            if off == 0 {
                continue;
            }
            let h = prgi.get(off..off + 0x10)?;
            let splits = le16(h, 2)? as usize;
            let lfo_count = *h.get(0x0B)? as usize;
            let mut prog = Program { id: i as u16, volume: *h.get(4)?, lfos: Default::default(), splits: Vec::new() };
            for (k, lfo) in prog.lfos.iter_mut().take(lfo_count).enumerate() {
                if off + 0x20 + (k + 1) * 0x10 > prgi.len() {
                    break;
                }
                let e = prgi.get(off + 0x10 + k * 0x10..off + 0x20 + k * 0x10)?;
                if *e.get(1)? == 0 {
                    continue;
                }
                *lfo = Lfo {
                    mode: *e.get(1)?,
                    dest: *e.get(2)?,
                    shape: *e.get(3)?,
                    amplitude: le32(e, 4)? as i32,
                    period_ms: le16(e, 8)?,
                    delay_ms: le16(e, 0x0A)?,
                    fade_ms: le16(e, 0x0C)?,
                };
            }
            let first = off + 0x20 + lfo_count * 0x10;
            let table = prgi.get(first..first.checked_add(splits * 0x30)?)?;
            total_splits += splits;
            if total_splits > MAX_SPLITS {
                return None;
            }
            for sp in table.chunks_exact(0x30) {
                let b = |at: usize| sp.get(at).copied().unwrap_or(0);
                prog.splits.push(Split {
                    bend_range: b(2),
                    low_key: b(4),
                    high_key: b(5),
                    low_vel: b(8),
                    high_vel: b(9),
                    sample: le16(sp, 0x12)?,
                    fine_tune: b(0x14),
                    coarse_tune: b(0x15) as i8,
                    transpose: b(0x17) as i8,
                    volume: b(0x18),
                    pan: b(0x19),
                    key_group: b(0x1A),
                    env: [b(0x21), b(0x28), b(0x29), b(0x2A), b(0x2B), b(0x2C), b(0x2D), b(0x2E)],
                });
            }
            bank.programs.push(prog);
        }
        Some(bank)
    }

    fn sample(&self, id: u16) -> Option<&Sample> {
        self.samples.get(self.samples.binary_search_by_key(&id, |s| s.id).ok()?)
    }
    fn program(&self, id: u16) -> Option<&Program> {
        self.programs.get(self.programs.binary_search_by_key(&id, |p| p.id).ok()?)
    }
    /// The first group for an index past the last.
    fn key_group(&self, index: u8) -> KeyGroup {
        let any = KeyGroup { id: 0, max_voices: 255, priority: 8, low_voice: 0, high_voice: 255 };
        self.key_groups.get(index as usize).or(self.key_groups.first()).copied().unwrap_or(any)
    }
}

// --- song ---------------------------------------------------------------------------------

struct Track {
    channel: u8,
    events: Vec<u8>,
}

/// One sound effect of a "sedl" file: ticks per quarter note and its tracks' events.
pub struct Song {
    tpqn: u16,
    tracks: Vec<Track>,
}

impl Song {
    pub fn effect(sedl: &[u8], entry: usize) -> Option<Song> {
        if !sedl.starts_with(b"sedl") || entry >= le16(sedl, 0x30)? as usize {
            return None;
        }
        let off = le16(sedl, 0x40 + entry * 2)? as usize;
        if off == 0 {
            return None;
        }
        Song::parse_se(sedl.get(off..)?)
    }

    /// A 0x30-byte header, then "trk " chunks (aligned as their +8 says) up to "eoc ".
    fn parse_se(d: &[u8]) -> Option<Song> {
        if d.len() < 0x30 {
            return None;
        }
        let tpqn = match le16(d, 2)? {
            0 => 48,
            t => t,
        };
        let count = (*d.get(6)? as usize).min(MAX_TRACKS);
        let mut tracks = Vec::new();
        let mut p = 0x30usize;
        while p.checked_add(16)? <= d.len() {
            let kind = bytes::<4>(d, p)?;
            if &kind == b"eoc " {
                break;
            }
            let len = le32(d, p + 0x0C)? as usize;
            let align = (*d.get(p + 8)? as usize).max(1);
            let end = (p + 16).checked_add(len)?;
            let body = d.get(p + 16..end)?;
            if &kind == b"trk " {
                // a 4-byte preamble (track id, channel), then the events
                let [_, channel, _, _, events @ ..] = body else { return None };
                if tracks.len() >= count {
                    return None;
                }
                tracks.push(Track { channel: *channel, events: events.to_vec() });
            }
            p = end.checked_add(align - 1)? / align * align;
        }
        (!tracks.is_empty()).then_some(Song { tpqn, tracks })
    }
}

// --- player state -------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct Repeat {
    start: usize,
    end: usize,
    count: u8,
    octave: i8,
}

#[derive(Clone, Default)]
struct TrackState {
    pos: usize,
    wait: u32, // ticks of the sequence until the next event
    last_pause: u32,
    last_duration: u32,
    loop_pos: Option<usize>,
    channel: usize,
    octave: i8,
    gate: u8,
    last_key: u8,
    ended: bool,
    depth: usize,
    repeats: [Repeat; 4],
}

/// A value that slides towards another in 16.16 fixed point.
#[derive(Clone, Copy, Default)]
struct Slide {
    value: i32,
    step: i32,
    target: i32,
    left: i32,
}

impl Slide {
    fn set(&mut self, v: i32) {
        self.value = v.wrapping_mul(0x10000);
        self.target = self.value;
        self.left = 0;
    }
    fn to(&mut self, target: i32, ticks: i32) {
        self.target = target;
        if ticks == 0 {
            self.value = target;
            self.left = 0;
            return;
        }
        let d = target.wrapping_sub(self.value);
        self.left = if d == 0 { 0 } else { ticks };
        if d != 0 {
            self.step = d.checked_div(ticks).unwrap_or(0);
        }
    }
    fn tick(&mut self) -> bool {
        if self.left == 0 {
            return false;
        }
        self.left -= 1;
        self.value = if self.left == 0 { self.target } else { self.value.wrapping_add(self.step) };
        true
    }
    fn now(&self) -> i32 {
        self.value >> 16
    }
}

/// A channel group: what its events set, which its voices share.
#[derive(Clone, Default)]
struct Channel {
    program: Option<u16>,
    number: u16, // the program asked for last
    bank: u16,   // the id its events select
    sustain: bool,
    tie: bool, // the next note continues the last one
    volume: Slide,
    pan: Slide,
    tune: Slide,
    detune: i32,
    bend: i32,
    bend_range: u8, // 0: the split's
    expression: i32,
    modulation: i32,
    random_low: u8,
    random_high: u8,
    random_detune: u16,
    envelope: [Option<u8>; 8], // set by events, over the splits'
    lfo_select: u8,
    lfos: [Lfo; 4],
    pitch_sum: i32,
    volume_sum: i32,
    pan_sum: i32,
}

#[derive(Clone, Copy, Default)]
struct HeldNote {
    left: i32,
    channel: usize,
    key: u8,
    used: bool,
}

#[derive(Clone, Copy, Default)]
struct LfoState {
    dest: u8,
    shape: u8,
    flags: u8,
    mode: u8,
    period: u16, // in driver ticks
    counter: u16,
    value: i32,
    amplitude: i32,
    step: i32,
    delay: u16,
    fade: u16,
    level: i32,
    level_step: i32,
}

/// One of the driver's 16 DS channels.
#[derive(Clone, Default)]
struct Voice {
    channel: Option<usize>, // its owner
    word: u32,              // priority << 16 | 0x100 while it starts | envelope level
    group: u16,
    flags: u16,
    key: u8,
    base_volume: u8,
    split_pan: u8,
    bend_range: u8,
    tune: i32,
    pitch: i32,
    bend: i32,
    env: [u8; 8],
    level: i32, // 8.23 fixed point
    level_step: i32,
    left: i32,
    stage: u8,
    target: u8,
    active: bool,
    lfo_count: usize,
    lfos: [LfoState; 4],
    lfo_out: [i16; 4], // by destination
    sample: u16,
    timer: i32,
    volume: i32,
    pan: i32,
    sound: Option<usize>, // what its channel plays
}

/// A sample being mixed; a cut one fades out after its voice has left it.
#[derive(Clone, Copy, Default)]
struct Sound {
    on: bool,
    fading: bool,
    sample: u16,
    pos: f64,
    step: f64,
    left: f32,
    right: f32,
    to_left: f32,
    to_right: f32,
    step_left: f32,
    step_right: f32,
    glide: i32, // frames until to_left / to_right
}

// --- the driver's routines ----------------------------------------------------------------

/// The driver's random numbers, 15 bits.
fn random(seed: &mut u32) -> u32 {
    *seed ^= *seed << 17;
    *seed ^= ((*seed as i32) >> 15) as u32;
    *seed & 0x7FFF
}

/// One driver tick of an LFO's shape: its new value.
fn lfo_shape(o: &mut LfoState, seed: &mut u32) -> i32 {
    let due = o.counter == 0;
    if due && o.shape <= 7 {
        o.counter = o.period;
    }
    match o.shape {
        0 if due => o.value = if o.value != 0 { 0 } else { o.amplitude },
        1 if due => {
            o.value = if o.flags & 2 != 0 { o.amplitude.wrapping_neg() } else { o.amplitude };
            o.flags ^= 2;
        }
        2 | 3 => {
            if due {
                if o.flags & 1 != 0 {
                    o.step = o.step.wrapping_neg();
                } else if o.shape == 3 {
                    o.counter = (o.period >> 1).max(1);
                }
                o.flags |= 1;
            }
            o.value = o.value.wrapping_add(o.step);
        }
        4 => o.value = if due { 0 } else { o.value.wrapping_add(o.step) },
        5 => o.value = if due { o.amplitude } else { o.value.wrapping_sub(o.step) },
        6 if due => o.value = (random(seed) as i32).wrapping_mul(o.amplitude >> 16),
        7 if due => o.value = (random(seed) as i32).wrapping_mul(o.amplitude >> 15).wrapping_sub(o.amplitude >> 1),
        0..=7 => {}
        _ => return 0,
    }
    o.counter = o.counter.wrapping_sub(1);
    o.value
}

/// A channel timer for a pitch in 1/256 semitone (key 60 plays a sample at 32 728 Hz).
fn driver_timer(pitch: i32) -> i32 {
    let word = pitch as u16 as u32;
    let mut key = (word >> 8) & 127;
    if key > 116 {
        key = key.saturating_sub(120);
    }
    let at = (key % 12) * 256 + (word & 255);
    let rate = (16364.0 * (at as f64 / 3072.0).exp2()).round() as u32;
    let octave = key / 12;
    let shifted = if octave <= 4 { rate >> (4 - octave) } else { rate << (octave - 4) };
    BUS_HALF / (shifted as i32).max(1)
}

fn envelope_ticks(param: u8, mult: u8) -> i32 {
    let i = (param & 127) as usize;
    let ms = if mult == 0 {
        LONG_MS.get(i).map_or(0, |&v| v as i64)
    } else {
        SHORT_MS.get(i).map_or(0, |&v| v as i64) * mult as i64
    };
    (ms * 1000 / TICK_US as i64) as i32
}

fn slide_envelope(v: &mut Voice, target: u8, param: u8) {
    if param == 127 {
        v.level_step = 0;
        v.left = i32::MAX;
        return;
    }
    v.target = target;
    v.left = envelope_ticks(param, v.env[0]);
    v.level_step = (((target as i32) << 23).wrapping_sub(v.level)).checked_div(v.left).unwrap_or(0);
}

fn start_envelope(v: &mut Voice) {
    let [_, attack_level, attack, decay, sustain, hold, decay2, _] = v.env;
    if attack != 0 {
        v.level = (attack_level as i32) << 23;
        v.stage = ATTACK;
        slide_envelope(v, 127, attack);
    } else {
        v.level = 0x3F800000;
        let (stage, target, param) = if hold != 0 {
            (HOLD, 127, hold)
        } else if decay != 0 {
            (DECAY, sustain, decay)
        } else {
            (DECAY2, 0, decay2)
        };
        v.stage = stage;
        slide_envelope(v, target, param);
    }
    v.active = true;
}

fn step_envelope(v: &mut Voice) -> i32 {
    if v.stage <= SILENT {
        return v.level >> 23;
    }
    if v.left != 0 {
        v.level = (v.level as i64 + v.level_step as i64).clamp(0, 0x3FFFFFFF) as i32;
        v.left = v.left.wrapping_sub(1);
        return v.level >> 23;
    }
    v.level = (v.target as i32) << 23;
    let [_, _, _, decay, sustain, hold, decay2, _] = v.env;
    let mut next = v.stage;
    if next == ATTACK {
        if hold != 0 {
            slide_envelope(v, 127, hold);
            v.stage = HOLD;
            return v.level >> 23;
        }
        next = HOLD;
    }
    if next == HOLD {
        if decay != 0 {
            slide_envelope(v, sustain, decay);
            v.stage = DECAY;
            return v.level >> 23;
        }
        v.level = (sustain as i32) << 23;
        next = DECAY;
    }
    if next == DECAY {
        if decay2 != 0 {
            slide_envelope(v, 0, decay2);
            v.stage = DECAY2;
            return v.level >> 23;
        }
        next = DECAY2;
    }
    if next == DECAY2 {
        slide_envelope(v, 0, 0);
        v.stage = SILENT;
    } else if next == RELEASE {
        v.stage = OVER;
        v.level = 0;
        v.left = 0;
    }
    v.level >> 23
}

fn reset_envelope(v: &mut Voice) {
    v.stage = IDLE;
    v.level = 0;
    v.left = 0;
    v.active = false;
}

fn bend_of(c: &Channel, v: &Voice) -> i32 {
    (c.bend.wrapping_mul(256).wrapping_mul(v.bend_range as i32) / 8192) as i16 as i32
}

/// The windowed sinc filter, 4 samples on each side, exact on a constant and on a straight line.
fn sinc_table() -> &'static [[f32; TAPS]] {
    static TABLE: OnceLock<Vec<[f32; TAPS]>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let pi = std::f64::consts::PI;
        let sinc = |x: f64| if x == 0.0 { 1.0 } else { (pi * x).sin() / (pi * x) };
        (0..=PHASES)
            .map(|p| {
                let frac = p as f64 / PHASES as f64;
                let (mut x, mut window, mut tap) = ([0.0f64; TAPS], [0.0f64; TAPS], [0.0f64; TAPS]);
                let (mut sum, mut window_sum, mut mean) = (0.0, 0.0, 0.0);
                for (k, ((x, window), tap)) in x.iter_mut().zip(&mut window).zip(&mut tap).enumerate() {
                    *x = (k as i32 - (TAPS as i32 / 2 - 1)) as f64 - frac;
                    let a = TAPS as f64 / 2.0;
                    *window = if x.abs() >= a {
                        0.0
                    } else if *x == 0.0 {
                        1.0
                    } else {
                        (pi * *x / a).sin() / (pi * *x / a)
                    };
                    *tap = *window * sinc(*x);
                    sum += *tap;
                    window_sum += *window;
                    mean += *window * *x;
                }
                let (mut slope, mut spread) = (0.0, 0.0);
                mean /= window_sum;
                for ((x, window), tap) in x.iter().zip(&window).zip(&mut tap) {
                    *tap /= sum;
                    slope += *tap * x;
                    spread += window * (x - mean) * (x - mean);
                }
                let mut w = [0.0f32; TAPS];
                for (((w, x), window), tap) in w.iter_mut().zip(&x).zip(&window).zip(&tap) {
                    *w = (tap - slope * window * (x - mean) / spread) as f32;
                }
                w
            })
            .collect()
    })
}

fn fetch(smp: &Sample, mut i: i64) -> f32 {
    let n = smp.pcm.len() as i64;
    if i < 0 {
        return 0.0;
    }
    if i >= n {
        if !smp.loops {
            return 0.0;
        }
        // loops implies loop_start < n
        i = smp.loop_start as i64 + (i - n) % (n - smp.loop_start as i64);
    }
    smp.pcm.get(i as usize).map_or(0.0, |&v| v as f32 * (1.0 / 32768.0))
}

fn sample_at(smp: &Sample, pos: f64) -> f32 {
    let whole = pos.floor();
    let frac = pos - whole;
    let Some(w) = sinc_table().get((frac * PHASES as f64 + 0.5) as usize) else { return 0.0 };
    let first = (whole as i64).saturating_sub(TAPS as i64 / 2 - 1);
    let mut acc = 0.0f32;
    let direct = usize::try_from(first).ok().and_then(|f| smp.pcm.get(f..f.checked_add(TAPS)?));
    if let Some(p) = direct {
        for (w, &x) in w.iter().zip(p) {
            acc += w * x as f32;
        }
        return acc * (1.0 / 32768.0);
    }
    for (k, w) in w.iter().enumerate() {
        acc += w * fetch(smp, first.saturating_add(k as i64));
    }
    acc
}

// --- player -------------------------------------------------------------------------------

struct Player<'a> {
    song: &'a Song,
    bank: &'a Bank,
    rate: f64,
    volume: i32, // of the whole effect, 0-127
    pan: i32,    // 64: as written
    tracks: Vec<TrackState>,
    channels: Vec<Channel>,
    held: [HeldNote; HELD_NOTES],
    voices: [Voice; VOICES],
    sounds: [Sound; SOUNDS],
    seed: u32,
    beat_us: i32,
    counter: i32, // microseconds
    budget: u32,  // events left to run
}

impl<'a> Player<'a> {
    fn new(song: &'a Song, bank: &'a Bank, rate: f64, volume: u8, pan: u8) -> Self {
        let tracks: Vec<TrackState> = song
            .tracks
            .iter()
            .map(|t| TrackState { channel: t.channel as usize, octave: 4, gate: 127, ..Default::default() })
            .collect();
        let count = tracks.iter().map(|t| t.channel + 1).max().unwrap_or(0);
        let mut channel = Channel { expression: 127, pan_sum: 64, ..Default::default() };
        channel.volume.set(100);
        channel.pan.set(64);
        let mut p = Player {
            song,
            bank,
            rate,
            volume: volume.min(127) as i32,
            pan: pan.min(127) as i32,
            tracks,
            channels: vec![channel; count],
            held: [HeldNote::default(); HELD_NOTES],
            voices: std::array::from_fn(|_| Voice { split_pan: 64, pan: 64, ..Default::default() }),
            sounds: [Sound::default(); SOUNDS],
            seed: 0xBC614E,
            beat_us: 500000,
            counter: 0,
            budget: MAX_EVENTS,
        };
        for ch in 0..count {
            p.set_bank(ch, 0);
            p.sum_pitch(ch);
            p.sum_volume(ch);
            p.sum_pan(ch);
        }
        p
    }

    fn fade_sound(&mut self, index: usize) {
        let rate = self.rate;
        if let Some(o) = self.sounds.get_mut(index) {
            if o.on && !o.fading {
                o.fading = true;
                glide(o, 0.0, 0.0, rate, CUT_MS);
            }
        }
    }

    fn stop_channel(&mut self, vi: usize) {
        if let Some(sound) = self.voices.get_mut(vi).and_then(|v| v.sound.take()) {
            self.fade_sound(sound);
        }
    }

    /// The voice loses its owner and its channel stops.
    fn detach(&mut self, vi: usize) {
        self.stop_channel(vi);
        let Some(v) = self.voices.get_mut(vi) else { return };
        v.channel = None;
        reset_envelope(v);
        v.word &= 0xFF;
        v.group = 0;
        v.flags = 0;
    }

    fn release_key(&mut self, channel: usize, key: u8) {
        if self.channels.get(channel).is_none_or(|c| c.sustain) {
            return;
        }
        for v in self.voices.iter_mut().filter(|v| v.channel == Some(channel) && v.key == key) {
            v.word &= 0xFF;
            if v.stage != IDLE {
                let release = v.env[7];
                slide_envelope(v, 0, release);
                v.stage = RELEASE;
            }
            v.flags &= !START;
        }
    }

    fn cut_channel_group(&mut self, channel: usize) {
        for i in 0..VOICES {
            if self.voices.get(i).is_some_and(|v| v.channel == Some(channel)) {
                self.detach(i);
            }
        }
    }

    /// A voice for a note of the key group `g`: with too many voices in the group its least
    /// important one, else the first free voice or the least important one in its range.
    fn allocate(&mut self, g: KeyGroup, group: u16) -> Option<usize> {
        let last = (g.high_voice as usize).min(VOICES - 1);
        let first = g.low_voice as usize;
        let mut limit = ((g.priority as u32) << 16) + 0x1FF;
        if g.id != 0 {
            let (mut least, mut count, mut found) = (limit, 0u32, last);
            for (i, v) in self.voices.iter().enumerate().take(last + 1).skip(first) {
                if v.channel.is_some() && v.group == group {
                    count += 1;
                    if least > v.word {
                        least = v.word;
                        found = i;
                    }
                    if count >= g.max_voices as u32 {
                        break;
                    }
                }
            }
            if count >= g.max_voices as u32 {
                self.detach(found);
                return Some(found);
            }
        }
        let mut found = None;
        for (i, v) in self.voices.iter().enumerate().take(last + 1).skip(first) {
            if limit > v.word {
                found = Some(i);
                if v.word == 0 {
                    break;
                }
                limit = v.word;
            }
        }
        self.detach(found?);
        found
    }

    // --- the channel groups' sums -----------------------------------------------------------

    fn changed(&mut self, channel: usize, flag: u16) {
        for v in self.voices.iter_mut().filter(|v| v.channel == Some(channel)) {
            v.flags |= flag;
        }
    }
    fn sum_pitch(&mut self, ch: usize) {
        let Some(c) = self.channels.get_mut(ch) else { return };
        c.pitch_sum = c.detune.wrapping_add(c.tune.now()) as i16 as i32;
        self.changed(ch, TIMER);
    }
    fn sum_volume(&mut self, ch: usize) {
        let Some(c) = self.channels.get_mut(ch) else { return };
        c.volume_sum = c.volume.now().wrapping_mul(c.expression).wrapping_mul(self.volume) / 16129;
        self.changed(ch, VOLUME);
    }
    fn sum_pan(&mut self, ch: usize) {
        let Some(c) = self.channels.get_mut(ch) else { return };
        c.pan_sum = c.pan.now() + self.pan - 64;
        self.changed(ch, PAN);
    }

    fn set_program(&mut self, ch: usize, id: u16) {
        let bank = self.bank;
        let Some(c) = self.channels.get_mut(ch) else { return };
        let there = c.bank == bank.id;
        let program = if there { bank.program(id) } else { None };
        c.program = program.map(|p| p.id);
        c.number = if there { id } else { 0 };
        if let Some(p) = program {
            c.bend_range = 0;
            c.lfos = p.lfos;
        }
        c.envelope = [None; 8];
    }
    fn set_bank(&mut self, ch: usize, id: u16) {
        let Some(c) = self.channels.get_mut(ch) else { return };
        c.bank = id;
        c.program = None;
        let number = c.number;
        if id == self.bank.id {
            self.set_program(ch, number);
        }
    }

    // --- notes ------------------------------------------------------------------------------

    fn key_on(&mut self, channel: usize, key: u8, velocity: u8) {
        let bank = self.bank;
        let Some(c) = self.channels.get(channel) else { return };
        let mut detune = 0i32;
        if c.random_detune != 0 {
            let range = c.random_detune as i16 as i32;
            detune = range.wrapping_sub((random(&mut self.seed) as i32).wrapping_mul(range).wrapping_mul(2) / 32768) as i16 as i32;
        }
        let Some(prog) = c.program.and_then(|id| bank.program(id)) else { return };
        for sp in &prog.splits {
            if key < sp.low_key || key > sp.high_key || velocity < sp.low_vel || velocity > sp.high_vel {
                continue;
            }
            if bank.sample(sp.sample).is_none_or(|s| s.pcm.is_empty()) {
                continue;
            }
            // a group's limit counts the voices of this channel only
            let group = sp.key_group as u16 | (channel << 8) as u16;
            let key_group = bank.key_group(sp.key_group);
            let Some(vi) = self.allocate(key_group, group) else { continue };
            let (Some(c), Some(v)) = (self.channels.get(channel), self.voices.get_mut(vi)) else { continue };
            let word = v.word;
            *v = Voice { channel: Some(channel), group, key, sample: sp.sample, pan: 64, ..Default::default() };
            v.tune = detune + sp.fine_tune as i32 + (sp.coarse_tune as i32 + sp.transpose as i32) * 256;
            v.pitch = (v.tune + key as i32 * 256) as i16 as i32;
            v.split_pan = sp.pan;
            v.base_volume = (velocity as u32 * prog.volume as u32 * sp.volume as u32 / 16129) as u8;
            v.bend_range = if c.bend_range != 0 { c.bend_range } else { sp.bend_range };
            v.bend = bend_of(c, v);
            start_lfos(v, c);
            v.env = sp.env;
            for (to, set) in v.env.iter_mut().zip(c.envelope) {
                if let Some(value) = set.filter(|&b| b <= 127) {
                    *to = value;
                }
            }
            v.flags = START | TIMER | VOLUME | PAN;
            v.word = word | (((key_group.priority as u32) << 16) + 0x1FF);
            start_envelope(v);
        }
    }

    /// Returns the key played (an event may ask for one at random).
    fn note(&mut self, ti: usize, velocity: u8, mut key: u8, duration: u32) -> u8 {
        let Some(t) = self.tracks.get(ti) else { return key };
        let (ch, last_key) = (t.channel, t.last_key);
        let Some(c) = self.channels.get_mut(ch) else { return key };
        if c.tie {
            // the last note goes on at the new key
            if let Some(h) = self.held.iter_mut().find(|h| h.used && h.channel == ch && h.key == last_key) {
                h.key = key;
                h.left = duration as i32;
            }
            for v in self.voices.iter_mut().filter(|v| v.channel == Some(ch) && v.key == last_key) {
                v.key = key;
                v.pitch = (v.tune + key as i32 * 256) as i16 as i32;
                v.flags |= TIMER;
            }
            return key;
        }
        if let Some(i) = self.held.iter().position(|h| h.used && h.channel == ch && h.key == key) {
            self.release_key(ch, key);
            if let Some(h) = self.held.get_mut(i) {
                h.used = false;
            }
        }
        let Some(c) = self.channels.get_mut(ch) else { return key };
        c.tune.value = 0;
        if c.random_high != 0 {
            let span = c.random_high as i32 - c.random_low as i32 + 1;
            key = (c.random_low as i32 + random(&mut self.seed) as i32 * span / 32768) as u8;
        }
        if let Some(h) = self.held.iter_mut().find(|h| !h.used) {
            *h = HeldNote { left: duration as i32, channel: ch, key, used: true };
            self.key_on(ch, key, velocity);
        }
        key
    }

    fn tick_held_notes(&mut self) {
        for i in 0..HELD_NOTES {
            let Some(h) = self.held.get_mut(i) else { return };
            if !h.used {
                continue;
            }
            h.left = h.left.wrapping_sub(1);
            if h.left > 0 {
                continue;
            }
            h.left = 0;
            let (ch, key) = (h.channel, h.key);
            if self.channels.get(ch).is_none_or(|c| c.sustain || c.tie) {
                continue;
            }
            h.used = false;
            self.release_key(ch, key);
        }
    }

    // --- events -----------------------------------------------------------------------------

    /// Runs one event of track `ti`.
    fn step(&mut self, ti: usize) {
        let song = self.song;
        let (Some(track), Some(t)) = (song.tracks.get(ti), self.tracks.get_mut(ti)) else { return };
        let ch = t.channel;
        let Some(c) = self.channels.get_mut(ch) else { return };
        let ev = &track.events;
        let Some(&code) = ev.get(t.pos) else {
            t.ended = true;
            return;
        };
        t.pos += 1;
        if code < 0x80 {
            let Some(&p) = ev.get(t.pos) else {
                t.ended = true;
                return;
            };
            t.pos += 1;
            t.octave = (t.octave as i32 + ((p >> 4) & 3) as i32 - 2) as i8;
            let key = (t.octave as i32 * 12 + (p & 15) as i32) as u8;
            if p >> 6 != 0 {
                let mut duration = 0u32;
                for _ in 0..p >> 6 {
                    let Some(&b) = ev.get(t.pos) else { break };
                    duration = duration << 8 | b as u32;
                    t.pos += 1;
                }
                t.last_duration = duration;
            }
            let duration = t.last_duration.wrapping_mul(t.gate as u32) / 127;
            let played = self.note(ti, code, key, duration);
            if let Some(t) = self.tracks.get_mut(ti) {
                t.last_key = played;
            }
            if let Some(c) = self.channels.get_mut(ch) {
                c.tie = false;
            }
            return;
        }
        if code < 0x90 {
            t.last_pause = FIXED_PAUSE.get((code - 0x80) as usize).map_or(0, |&v| v as u32);
            t.wait = t.last_pause;
            return;
        }
        // an unknown or cut-off event stops the track, as in the driver
        let len = LENGTHS.get((code - 0x90) as usize).filter(|b| b.is_ascii_digit()).map(|b| (b - b'0') as usize);
        let Some(args) = len.and_then(|n| ev.get(t.pos..t.pos + n)) else {
            t.ended = true;
            return;
        };
        t.pos += args.len();
        let mut a = [0u8; 5];
        for (to, from) in a.iter_mut().zip(args) {
            *to = *from;
        }
        let le = u16::from_le_bytes([a[0], a[1]]);
        let be = u16::from_be_bytes([a[0], a[1]]);
        let signed = a[0] as i8 as i32;
        let pause = |t: &mut TrackState, ticks: u32| {
            t.last_pause = ticks;
            t.wait = ticks;
        };
        let lfo = |c: &mut Channel, i: u8, dest: u8| {
            let l = &mut c.lfos[(i & 3) as usize];
            l.mode = 1;
            l.dest = dest;
            l.shape = a[4];
            l.amplitude = le as i16 as i32;
            l.period_ms = u16::from_le_bytes([a[2], a[3]]);
            l.delay_ms = 0;
            l.fade_ms = 0;
        };
        let lfo_delay = |c: &mut Channel, i: u8| {
            let l = &mut c.lfos[(i & 3) as usize];
            l.delay_ms = le;
            l.fade_ms = u16::from_le_bytes([a[2], a[3]]);
        };
        let lfo_switch = |c: &mut Channel, i: u8, dest: u8| {
            let l = &mut c.lfos[(i & 3) as usize];
            l.mode = if a[0] == 2 { 1 } else { a[0] };
            l.dest = if a[0] != 0 { dest } else { 0 };
        };
        match code {
            0x90 => pause(t, t.last_pause),
            0x91 => pause(t, t.last_pause.wrapping_add(signed as u32)),
            0x92 => pause(t, a[0] as u32),
            0x93 => pause(t, le as u32),
            0x94 => pause(t, u32::from_le_bytes([a[0], a[1], a[2], 0])),
            0x95 => {
                // until this channel's voices are silent, looking again every a[0] ticks
                if self.voices.iter().any(|v| v.channel == Some(ch) && v.word & 0xFF != 0) {
                    t.pos = t.pos.saturating_sub(2);
                    t.wait = a[0] as u32;
                }
            }
            0x98 => match t.loop_pos {
                Some(p) => t.pos = p,
                None => {
                    t.pos = t.pos.saturating_sub(1);
                    t.ended = true;
                    self.cut_channel_group(ch);
                }
            },
            0x99 => t.loop_pos = Some(t.pos),
            0x9C => {
                if let Some(r) = t.repeats.get_mut(t.depth) {
                    *r = Repeat { start: t.pos, end: 0, count: a[0], octave: t.octave };
                    t.depth += 1;
                }
            }
            0x9D => {
                if let Some(r) = t.depth.checked_sub(1).and_then(|i| t.repeats.get_mut(i)) {
                    r.count = r.count.wrapping_sub(1);
                    if r.count == 0 {
                        t.depth -= 1;
                    } else {
                        r.end = t.pos;
                        t.octave = r.octave;
                        t.pos = r.start;
                    }
                }
            }
            0x9E => {
                // the last time through, on to the repeat's end
                if let Some(r) = t.depth.checked_sub(1).and_then(|i| t.repeats.get(i)) {
                    if r.count == 1 {
                        t.pos = r.end;
                        t.depth -= 1;
                    }
                }
            }
            0xA0 => t.octave = a[0] as i8,
            0xA1 => t.octave = t.octave.wrapping_add(a[0] as i8),
            0xA4 | 0xA5 => self.beat_us = 60000000 / (a[0] as i32).max(1),
            0xA8 => self.set_bank(ch, be),
            0xA9 => {
                let id = (c.bank & 0xFF) | (a[0] as u16) << 8;
                self.set_bank(ch, id);
            }
            0xAA => {
                let id = (c.bank & 0xFF00) | a[0] as u16;
                self.set_bank(ch, id);
            }
            0xAC => self.set_program(ch, a[0] as u16),
            // 0xAF (the sequence's own volume slide) does nothing once the caller sets the volume
            0xB0 => c.envelope = [None; 8],
            0xB1 => c.envelope[1] = Some(a[0]),
            0xB2 => c.envelope[2] = Some(a[0]),
            0xB3 => c.envelope[5] = Some(a[0]),
            0xB4 => {
                if a[0] != 0xFF {
                    c.envelope[3] = Some(a[0]);
                }
                if a[1] != 0xFF {
                    c.envelope[4] = Some(a[1]);
                }
            }
            0xB5 => c.envelope[6] = Some(a[0]),
            0xB6 => c.envelope[7] = Some(a[0]),
            0xBC => t.gate = a[0],
            0xBE => {
                c.modulation = signed;
                let level = ((signed * 256 / 127) as u32) << 16;
                for v in self.voices.iter_mut().filter(|v| v.channel == Some(ch)) {
                    for o in v.lfos.iter_mut().take(v.lfo_count).filter(|o| o.mode == 3) {
                        o.level = level as i32;
                    }
                }
            }
            0xBF => {
                c.sustain = a[0] >= 0x40;
                if !c.sustain && !c.tie {
                    // the pedal is up: the notes that are over end
                    for i in 0..HELD_NOTES {
                        let Some(h) = self.held.get_mut(i) else { break };
                        if !h.used || h.channel != ch || h.left > 0 {
                            continue;
                        }
                        h.used = false;
                        let key = h.key;
                        self.release_key(ch, key);
                    }
                }
            }
            0xC0 => c.tie = true,
            0xD0..=0xD3 => {
                c.detune = match code {
                    0xD0 => signed * 256,
                    0xD1 => c.detune.wrapping_add(signed * 256) as i16 as i32,
                    0xD2 => c.detune.wrapping_add(signed * 4) as i16 as i32,
                    _ => c.detune.wrapping_add(le as i32) as i16 as i32,
                };
                self.sum_pitch(ch);
            }
            0xD4 => {
                if !c.tie {
                    c.tune.value = 0;
                }
                let to = c.tune.now().wrapping_add(a[2] as i8 as i32 * 256) as u16;
                c.tune.to(((to as u32) << 16) as i32, le as i32);
                self.sum_pitch(ch);
            }
            0xD5 => {
                c.random_low = a[0].min(a[1]);
                c.random_high = a[0].max(a[1]);
            }
            0xD6 => c.random_detune = le,
            0xD7 => {
                c.bend = be as i16 as i32;
                for v in self.voices.iter_mut().filter(|v| v.channel == Some(ch)) {
                    v.bend = bend_of(c, v);
                    v.flags |= TIMER;
                }
            }
            0xDB => c.bend_range = a[0],
            0xDC => lfo(c, 0, 1),
            0xDD => lfo_delay(c, 0),
            0xDF => lfo_switch(c, 0, 1),
            0xE0 => {
                c.volume.set(signed);
                self.sum_volume(ch);
            }
            0xE1 => {
                c.volume.set(c.volume.now().wrapping_add(signed).clamp(0, 127));
                self.sum_volume(ch);
            }
            0xE2 => c.volume.to(a[2] as i8 as i32 * 0x10000, le as i32),
            0xE3 => {
                c.expression = a[0] as i32;
                self.sum_volume(ch);
            }
            0xE4 => lfo(c, 1, 2),
            0xE5 => lfo_delay(c, 1),
            0xE7 => lfo_switch(c, 1, 2),
            0xE8 => {
                c.pan.set(a[0].min(127) as i32);
                self.sum_pan(ch);
            }
            0xE9 => {
                c.pan.set(c.pan.now().wrapping_add(signed).clamp(0, 127));
                self.sum_pan(ch);
            }
            0xEA => c.pan.to(a[2] as i8 as i32 * 0x10000, le as i32),
            0xEC => lfo(c, 2, 3),
            0xED => lfo_delay(c, 2),
            0xEF => lfo_switch(c, 2, 3),
            0xF0 => {
                let dest = c.lfos[(c.lfo_select & 3) as usize].dest;
                lfo(c, c.lfo_select, dest);
            }
            0xF1 => lfo_delay(c, c.lfo_select),
            0xF3 => {
                c.lfo_select = a[0];
                let l = &mut c.lfos[(a[0] & 3) as usize];
                l.mode = if a[1] == 2 { 1 } else { a[1] };
                l.dest = a[2];
            }
            _ => {} // signals to the game, and what the driver only skips
        }
    }

    // --- the tick ---------------------------------------------------------------------------

    fn all_ended(&self) -> bool {
        self.tracks.iter().all(|t| t.ended)
    }

    fn tick_sequence(&mut self) {
        self.tick_held_notes();
        for ch in 0..self.channels.len() {
            let Some(c) = self.channels.get_mut(ch) else { break };
            let (tune, volume, pan) = (c.tune.tick(), c.volume.tick(), c.pan.tick());
            if tune {
                self.sum_pitch(ch);
            }
            if volume {
                self.sum_volume(ch);
            }
            if pan {
                self.sum_pan(ch);
            }
        }
        for ti in 0..self.tracks.len() {
            if self.tracks.get(ti).is_none_or(|t| t.ended) {
                continue;
            }
            for _ in 0..100000 {
                if self.tracks.get(ti).is_none_or(|t| t.ended || t.wait != 0) {
                    break;
                }
                if self.budget == 0 {
                    if let Some(t) = self.tracks.get_mut(ti) {
                        t.ended = true;
                    }
                    break;
                }
                self.budget -= 1;
                self.step(ti);
            }
            if let Some(t) = self.tracks.get_mut(ti) {
                t.wait = t.wait.wrapping_sub(1);
            }
        }
    }

    /// The driver's tick: the sequence, envelopes and LFOs, then the channels.
    fn tick_driver(&mut self) {
        self.counter = self.counter.wrapping_add((self.song.tpqn >> 3 << 3) as i32 * TICK_US);
        for _ in 0..256 {
            if self.counter <= self.beat_us {
                break;
            }
            if !self.all_ended() {
                self.tick_sequence();
            }
            self.counter = self.counter.wrapping_sub(self.beat_us);
        }
        for v in &mut self.voices {
            let level = step_envelope(v) as u32;
            if v.active {
                v.flags |= tick_lfos(v, &mut self.seed);
                if v.stage == OVER {
                    v.stage = SILENT;
                    v.flags |= STOP;
                }
                if v.word & 0xFF != level {
                    v.flags |= VOLUME;
                }
            }
            v.word = (v.word & !0xFF) | level;
        }
        for v in &mut self.voices {
            if let Some(c) = v.channel.and_then(|ch| self.channels.get(ch)) {
                if v.flags != 0 {
                    set_channel(v, c);
                }
            }
        }
        for vi in 0..VOICES {
            let Some(flags) = self.voices.get(vi).map(|v| v.flags) else { break };
            if flags & START != 0 {
                self.start_sound(vi);
            } else if flags & STOP != 0 {
                self.stop_channel(vi);
            }
            let Some(v) = self.voices.get_mut(vi) else { break };
            if flags & START != 0 {
                v.word |= 0x1FF;
            } else if flags & STOP != 0 {
                v.word &= !0xFF00;
            } else if flags != 0 {
                if let Some(o) = v.sound.and_then(|i| self.sounds.get_mut(i)) {
                    aim(o, v, self.rate, GLIDE_MS);
                }
            }
            v.flags = 0;
        }
        for v in &mut self.voices {
            if v.active && v.sound.is_none() {
                reset_envelope(v);
                v.word &= 0xFFFF0000;
            }
        }
    }

    // --- the sounds -------------------------------------------------------------------------

    fn start_sound(&mut self, vi: usize) {
        self.stop_channel(vi);
        // a free one, else a fading one
        let index = self.sounds.iter().position(|o| !o.on).or_else(|| self.sounds.iter().position(|o| o.fading)).unwrap_or(SOUNDS - 1);
        let (Some(v), Some(o)) = (self.voices.get_mut(vi), self.sounds.get_mut(index)) else { return };
        // the hardware starts a channel a few samples late
        let pos = if self.bank.sample(v.sample).is_some_and(|s| s.adpcm) { -11.0 } else { -3.0 };
        *o = Sound { on: true, sample: v.sample, pos, ..Default::default() };
        aim(o, v, self.rate, 0.0);
        v.sound = Some(index);
    }

    /// The sound ended by itself: its channel is not busy any more.
    fn free_channel(&mut self, index: usize) {
        for v in self.voices.iter_mut().filter(|v| v.sound == Some(index)) {
            v.sound = None;
        }
    }

    /// Adds one frame of sound `index` to `out`.
    fn mix_sound(&mut self, index: usize, out: &mut [f32; 2]) {
        let bank = self.bank;
        let Some(o) = self.sounds.get_mut(index) else { return };
        let Some(smp) = bank.sample(o.sample).filter(|s| !s.pcm.is_empty()) else {
            o.on = false;
            self.free_channel(index);
            return;
        };
        let size = smp.pcm.len() as f64;
        let cycle = size - smp.loop_start as f64;
        let x = sample_at(smp, o.pos);
        out[0] += x * o.left;
        out[1] += x * o.right;
        o.pos += o.step;
        if o.glide > 0 {
            o.glide -= 1;
            if o.glide == 0 {
                o.left = o.to_left;
                o.right = o.to_right;
                if o.fading {
                    o.on = false;
                    return;
                }
            } else {
                o.left += o.step_left;
                o.right += o.step_right;
            }
        }
        if o.pos >= size {
            if smp.loops {
                // stay a whole loop past the end once: the filter's taps before the loop point
                // are then the loop's own
                if o.pos >= size + cycle {
                    o.pos -= cycle * ((o.pos - size) / cycle).floor();
                }
            } else {
                if o.pos >= size + TAPS as f64 {
                    o.on = false;
                }
                if !o.fading {
                    self.free_channel(index);
                }
            }
        }
    }
}

/// The LFOs of a new voice, from its channel's.
fn start_lfos(v: &mut Voice, c: &Channel) {
    v.lfo_count = 0;
    let modulation = c.modulation * 256 / 127;
    for l in c.lfos.iter().filter(|l| l.mode != 0) {
        let Some(o) = v.lfos.get_mut(v.lfo_count) else { break };
        v.lfo_count += 1;
        *o = LfoState { dest: l.dest, shape: l.shape, mode: l.mode, ..Default::default() };
        if l.mode == 1 {
            o.delay = (l.delay_ms as i32 * 1000 / TICK_US) as u16;
            o.fade = (l.fade_ms as i32 * 1000 / TICK_US) as u16;
            o.level = if o.fade != 0 { 0 } else { LFO_FULL };
            o.level_step = LFO_FULL.checked_div(o.fade as i32).unwrap_or(0);
        } else {
            o.level = ((modulation as u32) << 16) as i32;
        }
        if l.period_ms != 0 {
            o.period = (l.period_ms as i32 * 1000 / TICK_US).max(1) as u16;
            o.amplitude = ((l.amplitude as u32) << 10) as i32;
            o.step = o.amplitude.checked_div(o.period as i32).unwrap_or(0);
        }
    }
}

/// One driver tick of a voice's LFOs: what they changed.
fn tick_lfos(v: &mut Voice, seed: &mut u32) -> u16 {
    let mut changes = 0;
    v.lfo_out = [0; 4];
    for o in v.lfos.iter_mut().take(v.lfo_count) {
        if o.delay != 0 {
            o.delay -= 1;
            continue;
        }
        let value = lfo_shape(o, seed) >> 8;
        if o.fade != 0 {
            o.fade -= 1;
            o.level = if o.fade == 0 { LFO_FULL } else { o.level.wrapping_add(o.level_step) };
        }
        let add = ((value as u32).wrapping_mul((o.level as u32) >> 8) as i32) >> 16;
        if let Some(out) = v.lfo_out.get_mut(o.dest as usize) {
            *out = (*out as i32).wrapping_add(add) as i16;
            changes |= [0, TIMER, VOLUME, PAN].get(o.dest as usize).copied().unwrap_or(0);
        }
    }
    changes
}

/// The timer, volume and panning of the voice's channel.
fn set_channel(v: &mut Voice, c: &Channel) {
    if v.flags & TIMER != 0 {
        v.timer = driver_timer(c.pitch_sum.wrapping_add(v.pitch).wrapping_add(v.bend).wrapping_add(v.lfo_out[1] as i32));
    }
    if v.flags & VOLUME != 0 {
        let base = (v.base_volume as i32 + (v.lfo_out[2] >> 6) as i32).clamp(0, 127);
        let level = ((v.word & 0xFF) as i32).wrapping_mul(c.volume_sum).wrapping_mul(base) / 8032;
        v.volume = level.wrapping_mul(level) / 512;
    }
    if v.flags & PAN != 0 {
        v.pan = (v.split_pan as i32 - 64 + c.pan_sum + (v.lfo_out[3] >> 6) as i32).clamp(0, 127);
    }
}

fn glide(o: &mut Sound, l: f32, r: f32, rate: f64, ms: f64) {
    o.to_left = l;
    o.to_right = r;
    o.glide = ((rate * ms / 1000.0) as i32).max(1);
    o.step_left = (l - o.left) / o.glide as f32;
    o.step_right = (r - o.right) / o.glide as f32;
}

/// The sound at its channel's timer, volume and panning, as the DS mixer takes them (127 counts
/// as 128), reached in `ms`.
fn aim(o: &mut Sound, v: &Voice, rate: f64, ms: f64) {
    let volume = (if v.volume >= 127 { 128 } else { v.volume }) as f32 / 128.0;
    let pan = (if v.pan >= 127 { 128 } else { v.pan }) as f32 / 128.0;
    o.step = BUS_HALF as f64 / v.timer.max(1) as f64 / rate;
    let (l, r) = (volume * (1.0 - pan), volume * pan);
    if ms <= 0.0 {
        o.left = l;
        o.to_left = l;
        o.right = r;
        o.to_right = r;
        o.glide = 0;
    } else if l != o.to_left || r != o.to_right {
        glide(o, l, r, rate, ms);
    }
}

/// The whole effect from its start until finished, or `most_seconds`: stereo frames at `rate` Hz
/// (0: 48000), full scale [-1, 1]. `volume` 0-127 and `pan` 0-127 (64: as written).
pub fn render(song: &Song, bank: &Bank, rate: u32, volume: u8, pan: u8, most_seconds: f32) -> Vec<[f32; 2]> {
    let rate = if rate == 0 { 48000.0 } else { rate as f64 };
    let most = ((most_seconds as f64 * rate) as usize).min(MAX_FRAMES);
    let tick_step = 100.0 / rate;
    let mut p = Player::new(song, bank, rate, volume, pan);
    let mut frac = 1.0f64; // driver ticks into the current frame: the first is at once
    let mut out = Vec::new();
    while out.len() < most {
        while frac >= 1.0 {
            frac -= 1.0;
            p.tick_driver();
        }
        frac += tick_step;
        let mut frame = [0.0f32; 2];
        for i in 0..SOUNDS {
            if p.sounds.get(i).is_some_and(|o| o.on) {
                p.mix_sound(i, &mut frame);
            }
        }
        out.push(frame);
        if p.all_ended() && p.sounds.iter().all(|o| !o.on) {
            break;
        }
    }
    out
}
