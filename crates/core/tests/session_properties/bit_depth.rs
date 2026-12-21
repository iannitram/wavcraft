//! Tests for session bit depth property.

use wavcraft_core::multitrack::bits_of;

use super::{message, new_session, with_clip};

#[test]
fn bit_depth_changes_on_an_empty_session_and_returns_the_old_one() {
    let mut m = new_session();
    m.add_track(Some("A"), 1).unwrap();
    assert_eq!(bits_of(m.session.bit_depth), 24);
    assert_eq!(m.set_bit_depth(16), Ok(24));
    assert_eq!(bits_of(m.session.bit_depth), 16);
    assert_eq!(m.set_bit_depth(32), Ok(16));
    assert_eq!(bits_of(m.session.bit_depth), 32);
    assert_eq!(m.set_bit_depth(24), Ok(32));
    assert_eq!(bits_of(m.session.bit_depth), 24);
}

#[test]
fn a_bad_bit_depth_is_refused_with_the_choices_and_changes_nothing() {
    let mut m = new_session();
    for bits in [0, 8, 12, 15, 17, 20, 23, 25, 31, 33, 64] {
        let text = message(m.set_bit_depth(bits));
        assert_eq!(text, format!("a bit depth must be 16, 24 or 32 (float), not {bits}"));
        assert_eq!(bits_of(m.session.bit_depth), 24);
    }
}

#[test]
fn bit_depth_is_refused_while_the_session_holds_audio() {
    let (mut m, _) = with_clip();
    let text = message(m.set_bit_depth(16));
    assert_eq!(text, "the session already holds audio, so its bit depth cannot change from 24 to 16 bits; remove every clip and source first");
    assert_eq!(bits_of(m.session.bit_depth), 24);
}

#[test]
fn bit_depth_is_refused_for_a_source_alone_and_for_a_clip_alone() {
    let (mut m, t) = with_clip();
    m.session.track_mut(t).unwrap().playlist_mut().unwrap().clips.clear();
    assert!(m.set_bit_depth(16).is_err());
    let (mut m, _) = with_clip();
    m.session.sources.clear();
    assert!(m.set_bit_depth(16).is_err());
    assert_eq!(bits_of(m.session.bit_depth), 24);
}

#[test]
fn the_same_bit_depth_is_accepted_while_the_session_holds_audio() {
    let (mut m, _) = with_clip();
    assert_eq!(m.set_bit_depth(24), Ok(24));
    assert_eq!(bits_of(m.session.bit_depth), 24);
}

#[test]
fn a_bad_bit_depth_on_a_session_with_audio_gets_the_choices_message() {
    let (mut m, _) = with_clip();
    let text = message(m.set_bit_depth(20));
    assert!(text.contains("16, 24 or 32 (float)"), "{text}");
}

#[test]
fn bit_depth_changes_again_once_the_audio_is_removed() {
    let (mut m, t) = with_clip();
    assert!(m.set_bit_depth(16).is_err());
    m.remove_track(t).unwrap();
    assert_eq!(m.set_bit_depth(16), Ok(24));
    assert_eq!(bits_of(m.session.bit_depth), 16);
}
