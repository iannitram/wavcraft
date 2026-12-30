//! Clip move, ripple delete, copy/paste, track duplicate, split, and grouping tests.

use super::*;

#[test]
fn a_clip_moves_in_time_and_to_another_track_and_keeps_its_id() {
    let (mut m, [a, b, c], [x, _]) = session();
    m.move_clip(x, a, 24_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.clip_track(x), start(&m, x)), (Some(a), 24_000));
    m.move_clip(x, b, -5).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.clip_track(x), start(&m, x)), (Some(b), 0), "a start before 0 is taken as 0");
    m.move_clip(x, c, 48_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.clip_track(x), Some(c), "a stereo clip may sit on a mono track, as in Audition");
    let v = m.add_video_track(None).unwrap_or_else(|e| panic!("{e}"));
    assert!(m.move_clip(x, v, 0).is_err(), "audio does not go on a video track");
    if let Some(clip) = m.session.find_clip_mut(x) {
        clip.time_locked = true;
    }
    m.move_clip(x, a, 96_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((m.clip_track(x), start(&m, x)), (Some(a), 48_000), "locked in time: the track changes, the start does not");
}

#[test]
fn ripple_delete_of_a_clip_pulls_the_later_clips_left() {
    let (mut m, _, [x, y]) = session();
    assert_eq!(m.ripple_delete_clips(&[x]), 1);
    assert!(m.clip(x).is_none());
    assert_eq!(start(&m, y), 48_000, "2 s less the 1 s clip");
}

#[test]
fn ripple_delete_of_a_time_selection_splits_cuts_and_closes_the_gap() {
    let (mut m, [a, ..], [x, y]) = session();
    // 0.5 s to 2.5 s: the second half of X, the gap and the first half of Y.
    let n = m.ripple_delete_time(&[a], 24_000, 120_000, None).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(n, 2);
    let clips: Vec<(i64, i64)> = m.session.track(a).map(|t| t.clips().iter().map(|c| (c.start, c.length)).collect()).unwrap_or_default();
    assert_eq!(clips, vec![(0, 24_000), (24_000, 24_000)], "half of X, then the rest of Y right after it");
    assert_eq!(start(&m, x), 0);
    assert!(m.clip(y).is_none() || m.clip(y).is_some_and(|c| c.length == 24_000));
    assert!(m.ripple_delete_time(&[a], 10, 10, None).is_err(), "no selection");
}

#[test]
fn copy_and_paste_keep_the_layout_with_new_ids() {
    let (mut m, [a, b, _], [x, y]) = session();
    let clip = m.copy_clips(&[y, x]);
    assert_eq!(clip.iter().map(|(t, c)| (*t, c.start)).collect::<Vec<_>>(), vec![(0, 0), (0, 96_000)]);
    let made = m.paste_clips(&clip, b, 48_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(made.len(), 2);
    assert!(!made.contains(&x) && !made.contains(&y));
    let on_b: Vec<i64> = m.session.track(b).map(|t| t.clips().iter().map(|c| c.start).collect()).unwrap_or_default();
    assert_eq!(on_b, vec![48_000, 144_000]);
    assert!(m.paste_clips(&[], a, 0).is_err(), "an empty clipboard");
}

#[test]
fn a_duplicated_track_sits_below_with_copies_and_empty_tracks_go() {
    let (mut m, [a, b, c], _) = session();
    m.set_volume_db(a, -6.0).unwrap_or_else(|e| panic!("{e}"));
    let d = m.duplicate_track(a).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.session.track_index(d), m.session.track_index(a).map(|i| i + 1));
    let t = m.session.track(d).unwrap_or_else(|| panic!("the copy"));
    assert_eq!((t.clips().len(), t.mixer.volume_db), (2, -6.0));
    assert!(t.name.ends_with("Copy"), "{}", t.name);
    assert_eq!(m.delete_empty_tracks(), 2);
    assert!(m.session.track(b).is_none() && m.session.track(c).is_none());
    assert!(m.session.track(a).is_some() && m.session.track(d).is_some());
}

#[test]
fn split_all_cuts_every_clip_under_the_playhead() {
    let (mut m, [_, b, _], [x, _]) = session();
    let copied = m.copy_clips(&[x]);
    m.paste_clips(&copied, b, 0).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(m.split_all_at(24_000), 2);
    assert_eq!(m.split_all_at(0), 0, "an edge is not inside a clip");
    assert_eq!(m.clip_count(), 5);
}

#[test]
fn groups_form_dissolve_and_lose_a_member() {
    let (mut m, [_, b, _], [x, y]) = session();
    assert!(m.group_clips(&[x]).is_err(), "one clip is not a group");
    m.group_clips(&[x, y]).unwrap_or_else(|e| panic!("{e}"));
    let mut g = m.group_members(x);
    g.sort();
    let mut want = vec![x, y];
    want.sort();
    assert_eq!(g, want);
    m.remove_from_group(x);
    assert_eq!((m.group_members(x), m.group_members(y)), (vec![x], vec![y]), "a group of one is no group");
    let z = m.add_clip_buffer(b, "Z", "z.wav", tone(0.5, 2), 0.0).unwrap_or_else(|e| panic!("{e}"));
    m.group_clips(&[x, y, z]).unwrap_or_else(|e| panic!("{e}"));
    m.ungroup_clips(&[z]);
    assert_eq!(m.group_members(x), vec![x]);
}
