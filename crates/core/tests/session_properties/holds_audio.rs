//! Tests for `Multitrack::holds_audio`.

use soundcraft_audio_io::AudioBuffer;
use soundcraft_model::Playlist;

use super::{RATE, new_session, with_clip};

#[test]
fn an_empty_session_holds_no_audio_even_with_tracks() {
    let mut m = new_session();
    assert!(!m.holds_audio());
    m.add_track(Some("A"), 1).unwrap();
    m.add_track(Some("B"), 2).unwrap();
    assert!(!m.holds_audio());
}

#[test]
fn a_clip_with_its_source_is_audio() {
    let (m, _) = with_clip();
    assert!(m.holds_audio());
}

#[test]
fn a_source_alone_is_audio() {
    let (mut m, t) = with_clip();
    m.session.track_mut(t).unwrap().playlist_mut().unwrap().clips.clear();
    assert_eq!(m.session.sources.len(), 1);
    assert!(m.holds_audio());
}

#[test]
fn a_clip_alone_is_audio() {
    let (mut m, _) = with_clip();
    m.session.sources.clear();
    assert!(m.holds_audio());
}

#[test]
fn a_clip_on_an_inactive_playlist_is_audio() {
    let (mut m, t) = with_clip();
    m.session.sources.clear();
    let track = m.session.track_mut(t).unwrap();
    track.playlists.push(Playlist::new("alt"));
    track.active_playlist = 1;
    assert!(track.clips().is_empty());
    assert!(m.holds_audio());
}

#[test]
fn a_clip_on_the_second_track_only_is_audio() {
    let mut m = new_session();
    m.add_track(Some("A"), 1).unwrap();
    let b = m.add_track(Some("B"), 1).unwrap();
    let audio = AudioBuffer { sample_rate: RATE, channels: vec![vec![0.5, 0.25]] };
    m.add_clip_buffer(b, "c", "c.wav", audio, 0.0).unwrap();
    m.session.sources.clear();
    assert!(m.holds_audio());
}

#[test]
fn removing_the_track_empties_the_session_again() {
    let (mut m, t) = with_clip();
    m.remove_track(t).unwrap();
    assert!(!m.holds_audio());
}
