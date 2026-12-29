//! C111: split a stereo track into two mono tracks (`Multitrack::split_to_mono`).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use soundcraft_audio_io::AudioBuffer;
use soundcraft_model::{BitDepthSetting, ChannelFormat, Clip, ClipContent, MAX_NAME_CHARS, Playlist, SourceId, Track, TrackId, TrackKind};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::split::split_name;

#[path = "split_to_mono/playlists_and_errors.rs"]
mod playlists_and_errors;
#[path = "split_to_mono/split_behavior.rs"]
mod split_behavior;

const RATE: u32 = 48_000;

const A_LEFT: [f32; 4] = [0.5, 0.25, -0.5, 0.125];
const A_RIGHT: [f32; 4] = [-0.25, 1.0, 0.0, -0.125];
const B_LEFT: [f32; 2] = [0.75, 0.5];
const B_RIGHT: [f32; 2] = [0.5, 0.75];

/// Construct a stereo [`AudioBuffer`] at [`RATE`].
fn stereo(left: &[f32], right: &[f32]) -> AudioBuffer {
    AudioBuffer { sample_rate: RATE, channels: vec![left.to_vec(), right.to_vec()] }
}

/// Create a fresh multitrack session for splitting tests.
fn new_session() -> Multitrack {
    Multitrack::new("Split", RATE, BitDepthSetting::Int24).unwrap()
}

/// A stereo track "Drums" with clip "Kick" at 0 s and clip "Snare" at 1 s.
fn drums(m: &mut Multitrack) -> TrackId {
    let t = m.add_track_format(Some("Drums"), ChannelFormat::Stereo).unwrap();
    m.add_clip_buffer(t, "Kick", "kick.wav", stereo(&A_LEFT, &A_RIGHT), 0.0).unwrap();
    m.add_clip_buffer(t, "Snare", "snare.wav", stereo(&B_LEFT, &B_RIGHT), 1.0).unwrap();
    t
}

/// Look up a track by ID.
fn track(m: &Multitrack, id: TrackId) -> &Track {
    m.session.track(id).unwrap()
}

/// The audio tracks' names: a new session also carries its Master track (f113), which these lists skip.
fn names(m: &Multitrack) -> Vec<String> {
    m.session.tracks.iter().filter(|t| t.kind == TrackKind::Audio).map(|t| t.name.clone()).collect()
}

/// Return the audio source ID of `c`.
fn source_of(c: &Clip) -> SourceId {
    c.source().unwrap()
}

/// Return the audio offset of `c`, or `-1` if non-audio.
fn offset_of(c: &Clip) -> i64 {
    match c.content {
        ClipContent::Audio { offset, .. } => offset,
        _ => -1,
    }
}

/// The channels of the audio a clip plays.
fn audio_of(m: &Multitrack, c: &Clip) -> Vec<Vec<f32>> {
    m.session.pool.get(source_of(c)).unwrap().buffer.channels.clone()
}

/// What an edit that is refused must not change.
fn snapshot(m: &Multitrack) -> (String, usize, usize) {
    (m.state_json(), m.session.sources.len(), m.session.pool.len())
}
