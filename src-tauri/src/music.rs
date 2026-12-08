//! The launcher's music, read from the player's own cartridge: nothing of the game ships with the
//! launcher. The tracks are the game's streamed music (`data_iz/sound/fr/*.SAD`: the title theme,
//! the opening, the story's scene music and the ending). One track at a time is decoded to a WAV
//! file in the local folder (`music/`), which the interface plays; the previous one is removed.
//! The interface chooses the order (its queue, src/lib/music.ts).
//!
//! The SAD format ("sadl", Procyon Studio): a 0x100-byte header (0x31 loop flag, 0x32 channels,
//! 0x33 codec in the high nibble (0xB0 = Procyon ADPCM) and rate in bits 1-2 (4 = 32728 Hz,
//! 2 = 16364 Hz), 0x48 data start, 0x54 loop start, 0x58 loop end), then frames of 16 bytes per
//! channel, interleaved: 15 bytes of 4-bit samples (30 samples, low nibble first) and a last byte
//! with the predictor (high nibble) and the shift (low nibble), all XORed with 0x80.
//!
//! The field and match music is sequenced (`sound.pkb`, SMD files played by the game's own
//! synthesizer) and is not here yet.

use crate::art::rom_file;
use crate::error::fail;
use serde::Serialize;
use std::path::Path;

const DIR: &str = "data_iz/sound/fr";

/// The tracks, in the order the launcher plays them: the title theme first, then the rest.
pub const TRACKS: &[&str] = &[
    "TITLE", "op00", "a2m02", "a2m03", "a2m04", "a2m05", "a2m06", "a2m07", "a2m08", "a2m09", "a2m10",
    "a2m11", "a2m13", "a2m14", "a2m16", "a2m17", "a2m18a", "a2m18b", "a2m19", "a2m20", "a2m21",
    "a2m23", "a2m26", "a2m27", "a2m28", "a2m29", "a2m31", "a2m33", "a2m35", "a2m36", "a2m37",
    "a2m40", "a2m41", "bg_end",
];

const COEF: [(i32, i32); 5] = [(0, 0), (0x3C, 0), (0x73, -0x34), (0x62, -0x37), (0x7A, -0x3C)];

/// A decoded track: interleaved 16-bit samples.
pub struct Pcm {
    pub channels: usize,
    pub rate: u32,
    pub samples: Vec<i16>,
}

fn u32_at(d: &[u8], at: usize) -> Option<usize> {
    d.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// Decodes a SAD file (Procyon ADPCM only).
pub fn decode(sad: &[u8]) -> Option<Pcm> {
    if sad.get(0..4)? != b"sadl" {
        return None;
    }
    let channels = *sad.get(0x32)? as usize;
    let format = *sad.get(0x33)?;
    if format & 0xF0 != 0xB0 || channels == 0 || channels > 2 {
        return None;
    }
    let rate = if format & 6 == 4 { 32728 } else { 16364 };
    let start = u32_at(sad, 0x48).filter(|s| *s >= 0x100).unwrap_or(0x100);
    let end = u32_at(sad, 0x58).filter(|e| *e > start && *e <= sad.len()).unwrap_or(sad.len());
    let data = sad.get(start..end)?;
    let frames = data.len() / (16 * channels);
    let mut out = vec![0i16; frames * 30 * channels];
    for c in 0..channels {
        let (mut h1, mut h2) = (0i32, 0i32);
        for f in 0..frames {
            let fr = &data[(f * channels + c) * 16..(f * channels + c + 1) * 16];
            let head = fr[15] ^ 0x80;
            let scale = 12 - (head & 15) as i32;
            let (c1, c2) = COEF.get((head >> 4) as usize).copied().unwrap_or((0, 0));
            for i in 0..30 {
                let b = fr[i / 2] ^ 0x80;
                let nib = if i & 1 == 1 { b >> 4 } else { b & 15 } as i32;
                let mut s = (if nib >= 8 { nib - 16 } else { nib }) * 64 * 64;
                s = if scale < 0 { s << -scale } else { s >> scale };
                s = (h1 * c1 + h2 * c2 + 32).div_euclid(64) + s * 64;
                h2 = h1;
                h1 = s;
                let o = ((s + 32).div_euclid(64)).clamp(-32768, 32767) as i16;
                out[(f * 30 + i) * channels + c] = o;
            }
        }
    }
    Some(Pcm { channels, rate, samples: out })
}

/// A 16-bit PCM WAV file.
pub fn wav(pcm: &Pcm) -> Vec<u8> {
    let data = pcm.samples.len() * 2;
    let ch = pcm.channels as u32;
    let mut w = Vec::with_capacity(44 + data);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data as u32).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    w.extend_from_slice(&1u16.to_le_bytes());
    w.extend_from_slice(&(ch as u16).to_le_bytes());
    w.extend_from_slice(&pcm.rate.to_le_bytes());
    w.extend_from_slice(&(pcm.rate * ch * 2).to_le_bytes());
    w.extend_from_slice(&((ch * 2) as u16).to_le_bytes());
    w.extend_from_slice(&16u16.to_le_bytes());
    w.extend_from_slice(b"data");
    w.extend_from_slice(&(data as u32).to_le_bytes());
    for s in &pcm.samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

/// A track of the list: its name (the file's) and its length in seconds.
#[derive(Serialize)]
pub struct Entry {
    pub id: &'static str,
    pub seconds: f64,
}

/// The length of a SAD file, from its header and size.
fn seconds(sad: &[u8]) -> Option<f64> {
    let channels = *sad.get(0x32)? as usize;
    let rate = if sad.get(0x33)? & 6 == 4 { 32728.0 } else { 16364.0 };
    let start = u32_at(sad, 0x48).filter(|s| *s >= 0x100).unwrap_or(0x100);
    let end = u32_at(sad, 0x58).filter(|e| *e > start && *e <= sad.len()).unwrap_or(sad.len());
    (channels > 0).then(|| ((end - start) / (16 * channels) * 30) as f64 / rate)
}

/// The tracks found on the cartridge, in TRACKS order; empty without a cartridge.
pub fn list(cartridge: &Path) -> Vec<Entry> {
    let Ok(rom) = std::fs::read(cartridge) else { return Vec::new() };
    TRACKS
        .iter()
        .filter_map(|id| {
            let sad = rom_file(&rom, &format!("{DIR}/{id}.SAD"))?;
            Some(Entry { id, seconds: seconds(sad)? })
        })
        .collect()
}

/// Decodes the track `id` from the cartridge into `dir` (once; the other tracks there are
/// removed) and returns the WAV file's path. `None` without a cartridge or for an unknown id.
pub fn track(cartridge: &Path, dir: &Path, id: &str) -> Result<Option<String>, String> {
    let Some(name) = TRACKS.iter().find(|t| **t == id) else { return Ok(None) };
    if !cartridge.is_file() {
        return Ok(None);
    }
    let path = dir.join(format!("{name}.wav"));
    if !path.is_file() {
        let rom = std::fs::read(cartridge).map_err(|e| String::from(fail("fs.readFailed").with("path", cartridge.display()).detail(e)))?;
        let Some(pcm) = rom_file(&rom, &format!("{DIR}/{name}.SAD")).and_then(decode) else { return Ok(None) };
        std::fs::create_dir_all(dir).map_err(|e| String::from(fail("fs.createFailed").with("path", dir.display()).detail(e)))?;
        let tmp = path.with_extension("new");
        std::fs::write(&tmp, wav(&pcm)).map_err(|e| String::from(fail("fs.writeFailed").with("path", tmp.display()).detail(e)))?;
        std::fs::rename(&tmp, &path).map_err(|e| String::from(fail("fs.writeFailed").with("path", path.display()).detail(e)))?;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if e.path() != path {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(Some(path.display().to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_frame() {
        // One stereo frame of zero samples (every byte XORed with 0x80), predictor 0, shift 0.
        let mut sad = vec![0u8; 0x100];
        sad[0..4].copy_from_slice(b"sadl");
        sad[0x32] = 2;
        sad[0x33] = 0xB4;
        sad.extend(std::iter::repeat(0x80u8).take(32));
        let pcm = decode(&sad).unwrap();
        assert_eq!((pcm.channels, pcm.rate, pcm.samples.len()), (2, 32728, 60));
        assert!(pcm.samples.iter().all(|s| *s == 0));
        let w = wav(&pcm);
        assert_eq!(&w[0..4], b"RIFF");
        assert_eq!(w.len(), 44 + 120);
    }

    #[test]
    fn rejects_other_files() {
        assert!(decode(b"swdl").is_none());
    }

    /// With a real cartridge: IE_TEST_ROM=…/ie2.nds cargo test --lib music -- --ignored
    #[test]
    #[ignore]
    fn real_cartridge() {
        let rom = std::env::var("IE_TEST_ROM").unwrap();
        let dir = std::env::temp_dir().join(format!("ie-music-{}", std::process::id()));
        let list = list(Path::new(&rom));
        assert_eq!(list.len(), TRACKS.len());
        assert!((list[0].seconds - 49.9).abs() < 0.5, "title theme: {}", list[0].seconds);
        for id in TRACKS {
            let path = track(Path::new(&rom), &dir, id).unwrap().expect(id);
            assert!(std::fs::metadata(&path).unwrap().len() > 100_000, "{id}");
        }
        assert!(track(Path::new(&rom), &dir, "nope").unwrap().is_none());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
