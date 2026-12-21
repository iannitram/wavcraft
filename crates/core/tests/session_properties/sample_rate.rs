//! Tests for session sample rate property.

use wavcraft_core::multitrack::bits_of;

use super::{message, new_session, with_clip};

#[test]
fn rate_changes_on_an_empty_session_and_returns_the_old_rate() {
    let mut m = new_session();
    m.add_track(Some("A"), 1).unwrap();
    assert_eq!(m.set_rate(44_100), Ok(48_000));
    assert_eq!(m.rate(), 44_100);
    assert_eq!(m.session.sample_rate.hz(), 44_100);
    assert_eq!(m.set_rate(96_000), Ok(44_100));
    assert_eq!(m.rate(), 96_000);
}

#[test]
fn rate_bounds_are_8000_and_768000() {
    let mut m = new_session();
    assert!(m.set_rate(7_999).is_err());
    assert_eq!(m.rate(), 48_000);
    assert!(m.set_rate(8_000).is_ok());
    assert_eq!(m.rate(), 8_000);
    assert!(m.set_rate(768_000).is_ok());
    assert_eq!(m.rate(), 768_000);
    assert!(m.set_rate(768_001).is_err());
    assert_eq!(m.rate(), 768_000);
    assert!(m.set_rate(0).is_err());
    assert!(m.set_rate(u32::MAX).is_err());
    assert_eq!(m.rate(), 768_000);
}

#[test]
fn a_bad_rate_is_refused_with_the_range() {
    let mut m = new_session();
    assert_eq!(message(m.set_rate(100)), "a session's sample rate must be 8000 to 768000 Hz, not 100");
    assert_eq!(m.rate(), 48_000);
}

#[test]
fn rate_is_refused_while_the_session_holds_a_clip() {
    let (mut m, _) = with_clip();
    let text = message(m.set_rate(44_100));
    assert_eq!(
        text,
        "the session already holds audio, so its sample rate cannot change from 48000 Hz to 44100 Hz without retiming it; remove every clip and source first"
    );
    assert_eq!(m.rate(), 48_000);
}

#[test]
fn rate_is_refused_for_a_source_alone_and_for_a_clip_alone() {
    let (mut m, t) = with_clip();
    m.session.track_mut(t).unwrap().playlist_mut().unwrap().clips.clear();
    assert!(m.set_rate(44_100).is_err());
    assert_eq!(m.rate(), 48_000);
    let (mut m, _) = with_clip();
    m.session.sources.clear();
    assert!(m.set_rate(44_100).is_err());
    assert_eq!(m.rate(), 48_000);
}

#[test]
fn the_same_rate_is_accepted_while_the_session_holds_audio() {
    let (mut m, _) = with_clip();
    assert_eq!(m.set_rate(48_000), Ok(48_000));
    assert_eq!(m.rate(), 48_000);
    assert!(m.holds_audio());
}

#[test]
fn a_bad_rate_on_a_session_with_audio_gets_the_range_message() {
    let (mut m, _) = with_clip();
    let text = message(m.set_rate(1));
    assert!(text.contains("8000 to 768000 Hz"), "{text}");
}

#[test]
fn rate_changes_again_once_the_audio_is_removed() {
    let (mut m, t) = with_clip();
    assert!(m.set_rate(44_100).is_err());
    m.remove_track(t).unwrap();
    assert_eq!(m.set_rate(44_100), Ok(48_000));
    assert_eq!(m.rate(), 44_100);
}

#[test]
fn changing_the_rate_leaves_the_other_properties_alone() {
    let mut m = new_session();
    m.set_tempo_bpm(100.0).unwrap();
    m.set_time_signature(3, 4).unwrap();
    m.set_rate(96_000).unwrap();
    assert_eq!(m.name(), "Mix");
    assert_eq!(m.tempo_bpm(), 100.0);
    assert_eq!(m.time_signature(), (3, 4));
    assert_eq!(bits_of(m.session.bit_depth), 24);
}
