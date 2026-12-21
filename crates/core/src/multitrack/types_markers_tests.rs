//! Unit tests for clip audio-type tags, type filtering, and session markers/ranges.

use soundcraft_model::{BitDepthSetting, ClipId, Session};

use super::session_tests::{tone, two_tracks};
use super::{AudioType, Multitrack};

#[test]
fn a_clip_is_given_a_type_and_it_can_be_cleared() {
    let (mut m, a, _) = two_tracks();
    let c = m.add_clip_buffer(a, "V", "v.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_type(c), None);
    m.set_clip_type(&[c], Some(AudioType::Dialogue)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_type(c), Some(AudioType::Dialogue));
    m.set_clip_type(&[c], Some(AudioType::Music)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_type(c), Some(AudioType::Music), "types are exclusive: the last one wins");
    let v: serde_json::Value = serde_json::from_str(&m.state_json()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["tracks"][0]["clips"][0]["type"].as_str(), Some("music"));
    m.set_clip_type(&[c], None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_type(c), None);
    assert!(m.set_clip_type(&[ClipId(9999)], Some(AudioType::Sfx)).is_err());
    assert!(m.set_clip_type(&[], Some(AudioType::Sfx)).is_err());
    assert_eq!(AudioType::parse("SFX"), Ok(Some(AudioType::Sfx)));
    assert_eq!(AudioType::parse("none"), Ok(None));
    assert!(AudioType::parse("foley").is_err());
}

#[test]
fn several_clips_are_assigned_at_once_and_a_bad_id_changes_nothing() {
    let (mut m, a, b) = two_tracks();
    let c1 = m.add_clip_buffer(a, "1", "1.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let c2 = m.add_clip_buffer(a, "2", "2.wav", tone(48_000, 0.1, 1), 1.0).unwrap_or_else(|e| panic!("{e}"));
    let c3 = m.add_clip_buffer(b, "3", "3.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_at(a, 2), Ok(c2));
    assert!(m.clip_at(a, 0).is_err() && m.clip_at(a, 3).is_err());
    assert!(m.set_clip_type(&[c1, ClipId(9999)], Some(AudioType::Sfx)).is_err());
    assert_eq!(m.clip_type(c1), None, "all or nothing");
    m.set_clip_type(&[c1, c3], Some(AudioType::Ambience)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.clip_type(c1), m.clip_type(c2), m.clip_type(c3)), (Some(AudioType::Ambience), None, Some(AudioType::Ambience)));
    assert_eq!(m.clips_of_type(AudioType::Ambience), vec![(a, c1), (b, c3)]);
}

#[test]
fn the_type_filter_shows_only_that_type_and_removed_tracks_forget_types() {
    let (mut m, a, b) = two_tracks();
    let c1 = m.add_clip_buffer(a, "1", "1.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    let c2 = m.add_clip_buffer(b, "2", "2.wav", tone(48_000, 0.1, 1), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.set_clip_type(&[c1], Some(AudioType::Dialogue)).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.clip_visible(c1) && m.clip_visible(c2), "no filter shows everything");
    m.type_filter = Some(AudioType::Dialogue);
    assert!(m.clip_visible(c1) && !m.clip_visible(c2));
    m.type_filter = Some(AudioType::Music);
    assert!(!m.clip_visible(c1));
    assert!(m.state_json().contains(r#""filter":"music""#));
    m.remove_track(a).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_type(c1), None);
}

#[test]
fn markers_and_ranges_are_added_renamed_deleted_in_time_order() {
    let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap();
    assert_eq!(mt.add_marker(None, 5.0, None).unwrap(), 1);
    assert_eq!(mt.add_marker(Some("Intro"), 1.0, Some(3.0)).unwrap(), 1, "sorted by start");
    let j = mt.markers_json();
    assert_eq!(j[0]["name"], "Intro");
    assert_eq!(j[0]["range"], true);
    assert_eq!(j[1]["name"], "Marker 1");
    assert_eq!(j[1]["range"], false);
    mt.rename_marker(2, "Chorus").unwrap();
    assert_eq!(mt.markers_json()[1]["name"], "Chorus");
    assert!(mt.rename_marker(3, "x").is_err());
    assert!(mt.rename_marker(1, "  ").is_err());
    mt.delete_marker(1).unwrap();
    assert_eq!(mt.marker_count(), 1);
    assert!(mt.delete_marker(2).is_err());
    assert!(mt.add_marker(None, -1.0, None).is_err());
    assert!(mt.add_marker(None, 4.0, Some(2.0)).is_err());
    assert!(mt.add_marker(None, f64::NAN, None).is_err());
}

#[test]
fn markers_come_from_the_playhead_and_the_selection() {
    let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap();
    mt.set_playhead(2.5).unwrap();
    mt.add_marker_at_playhead().unwrap();
    assert_eq!(mt.markers_json()[0]["start"], 2.5);
    mt.set_selection(9.0, 6.0).unwrap();
    let i = mt.add_marker_from_selection().unwrap();
    let m = &mt.markers_json()[i - 1];
    assert_eq!((m["start"].as_f64(), m["end"].as_f64(), m["range"].as_bool()), (Some(6.0), Some(9.0), Some(true)));
    mt.set_selection(1.0, 1.0).unwrap();
    assert_eq!(mt.selection_seconds(), None);
    mt.add_marker_from_selection().unwrap();
    assert_eq!(mt.marker_count(), 3, "a point selection makes a marker at the playhead");
}

#[test]
fn next_and_previous_move_the_playhead_between_marker_starts() {
    let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap();
    for t in [1.0, 4.0, 8.0] {
        mt.add_marker(None, t, None).unwrap();
    }
    assert!(mt.prev_marker().is_err());
    assert_eq!(mt.next_marker().unwrap(), 1);
    assert_eq!(mt.playhead_seconds(), 1.0);
    assert_eq!(mt.next_marker().unwrap(), 2);
    assert_eq!(mt.next_marker().unwrap(), 3);
    assert!(mt.next_marker().is_err());
    assert_eq!(mt.playhead_seconds(), 8.0);
    assert_eq!(mt.prev_marker().unwrap(), 2);
    mt.set_playhead(4.5).unwrap();
    assert_eq!(mt.prev_marker().unwrap(), 2);
    assert_eq!(mt.playhead_seconds(), 4.0);
}

#[test]
fn markers_survive_the_model_json_round_trip() {
    let mut mt = Multitrack::new("s", 48_000, BitDepthSetting::Int24).unwrap();
    mt.add_marker(Some("A"), 1.0, Some(2.0)).unwrap();
    let back = Session::from_json(&mt.to_json().unwrap()).unwrap();
    assert_eq!(back.markers.len(), 1);
    assert_eq!(back.markers[0].name, "A");
}
