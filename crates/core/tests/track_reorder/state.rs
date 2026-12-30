//! Tests verifying track identity, clips, mixer state, selection, and non-audio slots.

use super::*;

#[test]
fn ids_names_and_the_other_tracks_are_untouched() {
    let (mut m, ids) = four();
    let before = m.session.tracks.clone();
    mv(&mut m, 0, 2);
    assert_eq!(m.track_count(), 4);
    for (i, id) in ids.iter().enumerate() {
        let now = m.session.track(*id).unwrap_or_else(|| panic!("track kept"));
        let was = before.iter().find(|t| t.id == *id).unwrap_or_else(|| panic!("track was there"));
        assert_eq!(now, was, "track {i} is the same track");
        assert_eq!(now.name, format!("T{}", i + 1));
    }
    assert_eq!(m.find_track("t3"), Ok(ids[2]));
}

#[test]
fn positions_in_find_track_follow_the_new_order() {
    let (mut m, ids) = four();
    mv(&mut m, 0, 1);
    assert_eq!(m.find_track("#1"), Ok(ids[1]));
    assert_eq!(m.find_track("#2"), Ok(ids[0]));
}

#[test]
fn clips_stay_with_their_track() {
    let (mut m, ids) = four();
    m.add_clip_buffer(ids[0], "A", "a.wav", tone(0.5), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(ids[0], "A2", "a2.wav", tone(0.25), 1.0).unwrap_or_else(|e| panic!("{e}"));
    m.add_clip_buffer(ids[2], "C", "c.wav", tone(0.5), 2.0).unwrap_or_else(|e| panic!("{e}"));
    let sources = m.session.sources.len();
    mv(&mut m, 0, 3);
    assert_eq!((m.clip_count(), m.session.sources.len()), (3, sources));
    let names = |id: TrackId| m.session.track(id).map(|t| t.clips().iter().map(|c| c.name.clone()).collect::<Vec<_>>());
    assert_eq!(names(ids[0]), Some(vec!["A".to_string(), "A2".to_string()]));
    assert_eq!(names(ids[2]), Some(vec!["C".to_string()]));
    assert_eq!(names(ids[1]), Some(vec![]));
}

#[test]
fn mute_solo_arm_and_volume_travel_with_the_track() {
    let (mut m, ids) = four();
    m.set_mute(ids[0], true).unwrap_or_else(|e| panic!("{e}"));
    m.set_solo(ids[1], true).unwrap_or_else(|e| panic!("{e}"));
    m.set_volume_db(ids[3], -6.0).unwrap_or_else(|e| panic!("{e}"));
    if let Some(t) = m.session.track_mut(ids[2]) {
        t.mixer.record_arm = true;
    }
    mv(&mut m, 0, 2);
    let state: Vec<(bool, bool, bool, f32)> = order(&m)
        .iter()
        .map(|id| {
            let t = m.session.track(*id).unwrap_or_else(|| panic!("track"));
            (t.mixer.mute, t.mixer.solo, t.mixer.record_arm, t.mixer.volume_db)
        })
        .collect();
    assert_eq!(state, vec![(false, true, false, 0.0), (false, false, true, 0.0), (true, false, false, 0.0), (false, false, false, -6.0)]);
}

#[test]
fn the_selection_is_kept_by_id() {
    let (mut m, ids) = four();
    m.session.edit.selected_tracks = vec![ids[2], ids[0]];
    mv(&mut m, 0, 3);
    assert_eq!(m.session.edit.selected_tracks, vec![ids[2], ids[0]]);
    mv(&mut m, 2, 0);
    assert_eq!(m.session.edit.selected_tracks, vec![ids[2], ids[0]]);
}

#[test]
fn tracks_that_are_not_audio_keep_their_slots() {
    let (mut m, ids) = four();
    let aux = m.session.add_track(TrackKind::Aux, ChannelFormat::Stereo, None);
    let master = m.session.master().expect("a new session has its master").id;
    m.session.tracks.swap(1, 4);
    let all = |m: &Multitrack| m.session.tracks.iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(all(&m), vec![ids[0], aux, ids[2], ids[3], ids[1], master]);
    mv(&mut m, 0, 2);
    assert_eq!(all(&m), vec![ids[2], aux, ids[3], ids[0], ids[1], master]);
    assert_eq!(order(&m), vec![ids[2], ids[3], ids[0], ids[1]]);
    assert!(m.move_track(4, 0).is_err(), "only the four audio tracks count");
    mv(&mut m, 3, 0);
    assert_eq!(all(&m), vec![ids[1], aux, ids[2], ids[3], ids[0], master]);
}
