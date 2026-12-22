//! C078: change a multitrack session's name, tempo, time signature, rate and bit depth later
//! (`wavcraft_core::multitrack::properties`).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use soundcraft_audio_io::AudioBuffer;
use soundcraft_model::{BitDepthSetting, TrackId};
use wavcraft_core::multitrack::Multitrack;

#[path = "session_properties/bit_depth.rs"]
mod bit_depth;
#[path = "session_properties/holds_audio.rs"]
mod holds_audio;
#[path = "session_properties/name_and_tempo.rs"]
mod name_and_tempo;
#[path = "session_properties/sample_rate.rs"]
mod sample_rate;
#[path = "session_properties/time_signature.rs"]
mod time_signature;

/// Default sample rate used by `session_properties` tests.
const RATE: u32 = 48_000;

/// Creates a fresh 24-bit 48 kHz multitrack session named `"Mix"`.
fn new_session() -> Multitrack {
    Multitrack::new("Mix", RATE, BitDepthSetting::Int24).unwrap()
}

/// A session with one mono track "A" and one clip "c" (two samples) on it.
fn with_clip() -> (Multitrack, TrackId) {
    let mut m = new_session();
    let t = m.add_track(Some("A"), 1).unwrap();
    let audio = AudioBuffer { sample_rate: RATE, channels: vec![vec![0.5, 0.25]] };
    m.add_clip_buffer(t, "c", "c.wav", audio, 0.0).unwrap();
    (m, t)
}

/// Extracts the inner error message string from a failed multitrack operation.
fn message<T: std::fmt::Debug>(r: Result<T, wavcraft_core::multitrack::MtError>) -> String {
    r.unwrap_err().0
}
