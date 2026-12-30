//! Reorder tracks (roadmap C104, core only): `Multitrack::move_track(from, to)`.
//!
//! Positions are 0-based among the audio tracks. Ids, names, clips and mixer state belong to the
//! track and travel with it; the selection is kept by id; non-audio tracks keep their slots.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use wavcraft_core::multitrack::soundcraft_model::{BitDepthSetting, ChannelFormat, TrackId, TrackKind};
use wavcraft_core::multitrack::{MtError, Multitrack};

use soundcraft_audio_io::AudioBuffer as ModelBuffer;

#[path = "track_reorder/state.rs"]
mod state;

/// A session with four audio tracks named T1 to T4; returns their ids in order.
fn four() -> (Multitrack, Vec<TrackId>) {
    let mut m = Multitrack::new("Demo", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let ids = ["T1", "T2", "T3", "T4"].iter().map(|n| m.add_track(Some(n), 2).unwrap_or_else(|e| panic!("{e}"))).collect();
    (m, ids)
}

/// Moves the audio track at `from` to `to`, failing the test on error.
fn mv(m: &mut Multitrack, from: usize, to: usize) {
    m.move_track(from, to).unwrap_or_else(|e| panic!("{e}"));
}

/// Builds a mono constant-level buffer lasting `secs` seconds at 48 kHz.
fn tone(secs: f64) -> ModelBuffer {
    let n = (48_000.0 * secs) as usize;
    ModelBuffer { sample_rate: 48_000, channels: vec![vec![0.25; n]] }
}

/// Returns the current ordered list of audio track ids.
fn order(m: &Multitrack) -> Vec<TrackId> {
    m.track_ids()
}

/// Selects elements from `ids` in the order specified by `idx`.
fn pick(ids: &[TrackId], idx: &[usize]) -> Vec<TrackId> {
    idx.iter().map(|i| ids[*i]).collect()
}

/// Extracts the error message from `r`, or an empty string if `Ok`.
fn msg(r: Result<(), MtError>) -> String {
    match r {
        Ok(()) => String::new(),
        Err(e) => e.0,
    }
}

#[test]
fn moving_forward_shifts_the_tracks_in_between_back() {
    let (mut m, ids) = four();
    mv(&mut m, 0, 2);
    assert_eq!(order(&m), pick(&ids, &[1, 2, 0, 3]));
}

#[test]
fn moving_backward_shifts_the_tracks_in_between_forward() {
    let (mut m, ids) = four();
    mv(&mut m, 3, 1);
    assert_eq!(order(&m), pick(&ids, &[0, 3, 1, 2]));
}

#[test]
fn moving_to_a_neighbour_swaps_the_pair_and_back_again() {
    let (mut m, ids) = four();
    mv(&mut m, 0, 1);
    assert_eq!(order(&m), pick(&ids, &[1, 0, 2, 3]));
    mv(&mut m, 1, 0);
    assert_eq!(order(&m), ids);
}

#[test]
fn moving_to_the_ends_works() {
    let (mut m, ids) = four();
    mv(&mut m, 0, 3);
    assert_eq!(order(&m), pick(&ids, &[1, 2, 3, 0]));
    mv(&mut m, 3, 0);
    assert_eq!(order(&m), ids);
    mv(&mut m, 3, 0);
    assert_eq!(order(&m), pick(&ids, &[3, 0, 1, 2]));
}

#[test]
fn the_same_position_changes_nothing() {
    let (mut m, _) = four();
    m.set_mute(order(&m)[1], true).unwrap_or_else(|e| panic!("{e}"));
    let before = m.session.tracks.clone();
    mv(&mut m, 2, 2);
    assert_eq!(m.session.tracks, before);
}

#[test]
fn a_position_past_the_last_track_is_refused_and_nothing_changes() {
    let (mut m, _) = four();
    let before = m.session.tracks.clone();
    let from = msg(m.move_track(4, 0));
    assert!(from.contains("track position 4"), "{from}");
    assert!(from.contains("4 audio tracks"), "{from}");
    let to = msg(m.move_track(0, 7));
    assert!(to.contains("track position 7"), "{to}");
    assert!(to.contains("4 audio tracks"), "{to}");
    assert!(m.move_track(0, 4).is_err(), "the first position past the end is refused");
    assert!(m.move_track(9, 9).is_err(), "the same bad position is still refused");
    assert!(m.move_track(usize::MAX, 0).is_err());
    assert_eq!(m.session.tracks, before);
}

#[test]
fn the_from_position_is_reported_first_when_both_are_bad() {
    let (mut m, _) = four();
    let text = msg(m.move_track(5, 9));
    assert!(text.contains("track position 5"), "{text}");
    assert!(!text.contains("position 9"), "{text}");
}

#[test]
fn an_empty_session_refuses_every_move() {
    let mut m = Multitrack::new("Empty", 48_000, BitDepthSetting::Int24).unwrap_or_else(|e| panic!("{e}"));
    let text = msg(m.move_track(0, 0));
    assert!(text.contains("0 audio tracks"), "{text}");
}
