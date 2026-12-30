//! Unit tests for saving, reopening, relinking, and validating session files.

use std::path::{Path, PathBuf};

use soundcraft_audio_io::{AudioBuffer, BitDepth, EncodeOptions};
use soundcraft_model::BitDepthSetting;

use super::*;

#[path = "tests/offline_and_errors.rs"]
mod offline_and_errors;
#[path = "tests/round_trip.rs"]
mod round_trip;

/// Generate a constant-frequency sine [`AudioBuffer`].
fn tone(rate: u32, secs: f32, ch: usize, hz: f32) -> AudioBuffer {
    let n = (rate as f32 * secs) as usize;
    AudioBuffer { sample_rate: rate, channels: (0..ch).map(|_| (0..n).map(|i| (i as f32 * hz).sin() * 0.5).collect()).collect() }
}

/// Create and return an isolated temporary directory for this test case.
fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wavcraft-sf-{tag}-{}-{}", std::process::id(), crate::random::hex(4).unwrap_or_default()));
    std::fs::create_dir_all(&d).unwrap_or_else(|e| panic!("{e}"));
    d.canonicalize().unwrap_or(d)
}

/// Encode and write `buf` as a float32 WAV file at `path`.
fn write_wav(path: &Path, buf: &AudioBuffer) {
    let bytes = soundcraft_audio_io::encode(buf, &EncodeOptions { bit_depth: BitDepth::Float32, ..EncodeOptions::default() })
        .unwrap_or_else(|e| panic!("{e}"));
    std::fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(path, bytes).unwrap_or_else(|e| panic!("{e}"));
}

/// A session with a file clip (in `root/media`) and a buffer clip with no file.
fn build(root: &Path) -> Multitrack {
    write_wav(&root.join("media/a.wav"), &tone(48_000, 1.0, 2, 0.05));
    let mut m = Multitrack::new("Demo", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let a = m.add_track(Some("Music"), 2).unwrap_or_else(|e| panic!("{e}"));
    let b = m.add_track(Some("Voice"), 1).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_file(a, &root.join("media/a.wav"), 1.5).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(b, "Mem", "mem", tone(48_000, 0.5, 1, 0.1), 0.25).unwrap_or_else(|e| panic!("{e}"));
    m.set_mute(b, true).unwrap_or_else(|e| panic!("{e}"));
    m.set_volume_db(a, -4.5).unwrap_or_else(|e| panic!("{e}"));
    if let Some(c) = m.session.track_mut(a).and_then(|t| t.playlist_mut()).and_then(|p| p.clips.first_mut()) {
        c.gain_db = 3.0;
    }
    m
}
