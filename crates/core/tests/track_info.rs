//! Track colour and notes (C105): the validated colour setter, the named palette and the track
//! notes on `Multitrack`.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use wavcraft_core::multitrack::soundcraft_model::{BitDepthSetting, TrackId};
use wavcraft_core::multitrack::{MtError, Multitrack};

#[path = "track_info/notes_text.rs"]
mod notes_text;
#[path = "track_info/palette_and_hex.rs"]
mod palette_and_hex;
#[path = "track_info/track_color.rs"]
mod track_color;
#[path = "track_info/track_notes.rs"]
mod track_notes;

/// Creates a demo session with two tracks ("Guitar" stereo and "Voice" mono).
fn two_tracks() -> (Multitrack, TrackId, TrackId) {
    let mut m = Multitrack::new("Demo", 48_000, BitDepthSetting::Int24).expect("new session");
    let a = m.add_track(Some("Guitar"), 2).expect("track a");
    let b = m.add_track(Some("Voice"), 1).expect("track b");
    (m, a, b)
}

/// Adds and immediately removes a temporary track to produce an unknown `TrackId`.
fn gone_id(m: &mut Multitrack) -> TrackId {
    let id = m.add_track(Some("Temp"), 1).expect("temp track");
    m.remove_track(id).expect("remove temp");
    id
}

/// Extracts the inner error message from a refused multitrack result.
fn msg(r: Result<impl std::fmt::Debug, MtError>) -> String {
    r.expect_err("should be refused").0
}
