//! Tests for reading and setting track colour on `Multitrack`.

use wavcraft_core::multitrack::soundcraft_model::Session;

use super::{gone_id, msg, two_tracks};

#[test]
fn track_color_reads_the_models_colour() {
    let (m, a, b) = two_tracks();
    assert_eq!(m.track_color(a), Ok(m.session.track(a).expect("track a").color));
    assert_eq!(m.track_color(b), Ok(m.session.track(b).expect("track b").color));
    assert_ne!(m.track_color(a), m.track_color(b));
}

#[test]
fn set_track_color_changes_one_track_and_returns_the_old_colour() {
    let (mut m, a, b) = two_tracks();
    let old_a = m.track_color(a).expect("colour a");
    let old_b = m.track_color(b).expect("colour b");
    assert_eq!(m.set_track_color(a, [1, 2, 3]), Ok(old_a));
    assert_eq!(m.track_color(a), Ok([1, 2, 3]));
    assert_eq!(m.track_color(b), Ok(old_b));
    assert_eq!(m.session.track(a).expect("track a").color, [1, 2, 3]);
    assert_eq!(m.set_track_color(a, [9, 9, 9]), Ok([1, 2, 3]));
}

#[test]
fn set_track_color_to_the_same_colour_is_accepted() {
    let (mut m, a, _) = two_tracks();
    let old = m.track_color(a).expect("colour a");
    assert_eq!(m.set_track_color(a, old), Ok(old));
    assert_eq!(m.track_color(a), Ok(old));
}

#[test]
fn set_track_color_leaves_the_rest_of_the_track_alone() {
    let (mut m, a, _) = two_tracks();
    m.set_mute(a, true).expect("mute");
    let before = m.session.track(a).expect("track a").clone();
    m.set_track_color(a, [7, 8, 9]).expect("colour");
    let mut after = m.session.track(a).expect("track a").clone();
    assert_eq!(after.color, [7, 8, 9]);
    after.color = before.color;
    assert_eq!(after, before);
}

#[test]
fn an_unknown_track_is_refused_for_colour() {
    let (mut m, a, b) = two_tracks();
    let gone = gone_id(&mut m);
    let (ca, cb) = (m.track_color(a).expect("colour a"), m.track_color(b).expect("colour b"));
    assert_eq!(msg(m.track_color(gone)), "no such track");
    assert_eq!(msg(m.set_track_color(gone, [1, 2, 3])), "no such track");
    assert_eq!(msg(m.set_track_color_hex(gone, "#010203")), "no such track");
    assert_eq!(m.track_color(a), Ok(ca));
    assert_eq!(m.track_color(b), Ok(cb));
}

#[test]
fn set_track_color_hex_sets_and_returns_the_old_colour() {
    let (mut m, a, b) = two_tracks();
    let old_a = m.track_color(a).expect("colour a");
    let old_b = m.track_color(b).expect("colour b");
    assert_eq!(m.set_track_color_hex(a, "#dc3c3c"), Ok(old_a));
    assert_eq!(m.track_color(a), Ok([220, 60, 60]));
    assert_eq!(m.track_color(b), Ok(old_b));
    assert_eq!(m.set_track_color_hex(a, " 0A0b0C "), Ok([220, 60, 60]));
    assert_eq!(m.track_color(a), Ok([10, 11, 12]));
}

#[test]
fn set_track_color_hex_refuses_malformed_text_and_changes_nothing() {
    let (mut m, a, _) = two_tracks();
    let old = m.track_color(a).expect("colour a");
    for text in ["", "#fff", "#12345", "#1234567", "#GG0000", "#+1+2+3", "red"] {
        assert!(msg(m.set_track_color_hex(a, text)).contains("#RRGGBB"), "{text:?}");
        assert_eq!(m.track_color(a), Ok(old), "{text:?}");
    }
}

#[test]
fn the_colour_survives_the_models_json_round_trip() {
    let (mut m, a, b) = two_tracks();
    m.set_track_color(a, [11, 22, 33]).expect("colour a");
    let text = m.to_json().expect("to json");
    let back = Session::from_json(&text).expect("from json");
    assert_eq!(back.track(a).expect("track a").color, [11, 22, 33]);
    assert_eq!(back.track(b).expect("track b").color, m.track_color(b).expect("colour b"));
}
