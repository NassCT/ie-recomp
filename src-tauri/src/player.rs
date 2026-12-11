//! The launcher's music on Linux, played by the launcher itself (rodio, through ALSA: PulseAudio
//! and PipeWire answer through their ALSA plugins), never by the web view. WebKitGTK plays audio
//! with GStreamer, and a system without GStreamer's audio plugins (Fedora, Arch, SteamOS with the
//! AppImage of 0.1.31) made the web process abort a few seconds after the start: a grey window.
//! On Windows the interface plays the music itself (src/lib/music.ts), as before.
//!
//! One track at a time: the WAV file music.rs decodes from the cartridge. The interface keeps the
//! queue, the loop and the volume, and asks for the position (and the end of the track) about
//! twice a second while it plays. Without an audio output, the music is silent and says why in
//! the startup log, once.

use std::io::BufReader;
use std::path::Path;
use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use serde::Serialize;

/// The audio output: its handle, kept by a thread that owns the stream for the launcher's
/// lifetime (rodio's stream cannot move between threads). `Err`: no output (said once).
fn output() -> &'static Result<OutputStreamHandle, String> {
    static OUT: OnceLock<Result<OutputStreamHandle, String>> = OnceLock::new();
    OUT.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("music".into()).spawn(move || match OutputStream::try_default() {
            Ok((stream, handle)) => {
                let _ = tx.send(Ok(handle));
                // The stream plays as long as it lives.
                let _keep = stream;
                loop {
                    std::thread::park();
                }
            }
            Err(e) => {
                let _ = tx.send(Err(e.to_string()));
            }
        });
        let got = match spawned {
            Ok(_) => rx.recv_timeout(Duration::from_secs(10)).unwrap_or_else(|_| Err("the audio output did not answer".into())),
            Err(e) => Err(e.to_string()),
        };
        if let Err(e) = &got {
            crate::paths::startup_log(&crate::dirs(), &format!("music: no audio output, the launcher's music is silent ({e})"));
        }
        got
    })
}

/// The track being played.
struct Playing {
    id: String,
    sink: Sink,
}

fn playing() -> &'static Mutex<Option<Playing>> {
    static P: OnceLock<Mutex<Option<Playing>>> = OnceLock::new();
    P.get_or_init(|| Mutex::new(None))
}

/// Where the track is: seconds in, and whether it ended.
#[derive(Serialize, Debug, PartialEq)]
pub struct Status {
    pub time: f64,
    pub ended: bool,
}

/// Loads the track `id` from its WAV file (paused, at `volume`): the one already loaded stays as
/// it is (the interface reloaded).
pub fn load(id: &str, wav: &Path, volume: f32) -> Result<(), String> {
    let mut p = playing().lock().map_err(|e| e.to_string())?;
    if p.as_ref().is_some_and(|p| p.id == id && !p.sink.empty()) {
        return Ok(());
    }
    *p = None;
    let handle = output().as_ref().map_err(|e| e.clone())?;
    let file = std::fs::File::open(wav).map_err(|e| e.to_string())?;
    let source = Decoder::new_wav(BufReader::new(file)).map_err(|e| e.to_string())?;
    let sink = Sink::try_new(handle).map_err(|e| e.to_string())?;
    sink.pause();
    sink.set_volume(volume);
    sink.append(source);
    *p = Some(Playing { id: id.to_string(), sink });
    Ok(())
}

fn with(f: impl FnOnce(&Sink)) {
    if let Ok(p) = playing().lock() {
        if let Some(p) = p.as_ref() {
            f(&p.sink);
        }
    }
}

/// Plays (`true`) or pauses the track loaded.
pub fn set_playing(on: bool) {
    with(|s| if on { s.play() } else { s.pause() });
}

pub fn set_volume(volume: f32) {
    with(|s| s.set_volume(volume.clamp(0.0, 1.0)));
}

/// To `seconds` into the track; a track that ended starts again (loop on one track).
pub fn seek(seconds: f64) {
    let Ok(mut p) = playing().lock() else { return };
    let Some(cur) = p.as_mut() else { return };
    if cur.sink.empty() {
        return;
    }
    let _ = cur.sink.try_seek(Duration::from_secs_f64(seconds.max(0.0)));
}

/// The track's id loaded, if any (the interface's `loaded`).
pub fn loaded() -> Option<String> {
    playing().lock().ok().and_then(|p| p.as_ref().map(|p| p.id.clone()))
}

pub fn status() -> Status {
    let p = playing().lock().ok();
    match p.as_ref().and_then(|p| p.as_ref()) {
        Some(p) => Status { time: p.sink.get_pos().as_secs_f64(), ended: p.sink.empty() },
        None => Status { time: 0.0, ended: false },
    }
}
