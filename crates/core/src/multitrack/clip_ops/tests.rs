//! Unit tests for multitrack clip operations, grouping, overlap order, and processing.

use super::super::{ModelBuffer, Multitrack};
use crate::rack::RackConfig;
use soundcraft_model::{BitDepthSetting, ClipId, TrackId};

const RATE: u32 = 48_000;

#[path = "tests/editing.rs"]
mod editing;
#[path = "tests/playback_and_processing.rs"]
mod playback_and_processing;

/// Generate a constant-frequency sine [`ModelBuffer`].
fn tone(secs: f32, ch: usize) -> ModelBuffer {
    let n = (RATE as f32 * secs) as usize;
    ModelBuffer { sample_rate: RATE, channels: vec![(0..n).map(|i| (i as f32 * 0.05).sin() * 0.5).collect(); ch] }
}

/// Two stereo tracks and a mono one; a 1 s clip at 0 s and a 1 s clip at 2 s on the first.
fn session() -> (Multitrack, [TrackId; 3], [ClipId; 2]) {
    let mut m = Multitrack::new("Ops", RATE, BitDepthSetting::Float32).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let b = m.add_track(None, 2).unwrap_or_else(|e| panic!("{e}"));
    let c = m.add_track(None, 1).unwrap_or_else(|e| panic!("{e}"));
    let x = m.add_clip_buffer(a, "X", "x.wav", tone(1.0, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let y = m.add_clip_buffer(a, "Y", "y.wav", tone(1.0, 2), 2.0).unwrap_or_else(|e| panic!("{e}"));
    (m, [a, b, c], [x, y])
}

/// Return the start frame of clip `c`, or `-1` if missing.
fn start(m: &Multitrack, c: ClipId) -> i64 {
    m.clip(c).map_or(-1, |c| c.start)
}
