//! Unit tests for take stacking overlap retention and punch-in recording ranges.

use soundcraft_model::ClipContent;
use soundcraft_model::time::Range;

use super::super::*;
use super::{scratch, session, write_take};

#[test]
fn stacking_keeps_the_clips_the_new_take_does_not_cover() {
    let (mut m, a, _) = session();
    let dir = scratch("keep");
    let (p1, p2, p3) = (dir.join("a.wav"), dir.join("b.wav"), dir.join("c.wav"));
    write_take(&p1, 1_000, 1);
    write_take(&p2, 1_000, 1);
    write_take(&p3, 1_000, 1);
    m.place_take(a, 0, &p1).unwrap_or_else(|e| panic!("{e}"));
    m.place_take(a, 10_000, &p2).unwrap_or_else(|e| panic!("{e}"));
    m.place_take(a, 500, &p3).unwrap_or_else(|e| panic!("{e}"));
    let t = m.session.track(a).unwrap_or_else(|| panic!("t"));
    assert_eq!(t.active_playlist, 1);
    // The first clip (0..1000) is covered from 500 on: its first half stays.
    assert_eq!(t.clips().iter().map(|c| (c.start, c.length)).collect::<Vec<_>>(), vec![(0, 500), (500, 1_000), (10_000, 1_000)]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn punch_range_is_validated_and_gives_the_preroll_start() {
    let mut p = Punch::new(96_000);
    assert!(p.set(10, 10).is_err() && p.set(-1, 5).is_err() && p.set(20, 10).is_err());
    assert_eq!((p.active(), p.record_start()), (None, None), "off until switched on");
    p.set(480_000, 960_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.active(), None);
    p.on = true;
    assert_eq!(p.active(), Some(Range::new(480_000, 960_000)));
    assert_eq!(p.record_start(), Some(384_000), "2 s of pre-roll");
    p.set(48_000, 96_000).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(p.record_start(), Some(0), "pre-roll does not go before 0");
}

#[test]
fn a_take_is_clipped_to_the_punch_range() {
    let r = Some(Range::new(1_000, 2_000));
    assert_eq!(clip_in_punch(0, 5_000, None), Some((0, 0, 5_000)));
    assert_eq!(clip_in_punch(0, 5_000, r), Some((1_000, 1_000, 1_000)), "pre-roll and tail cut");
    assert_eq!(clip_in_punch(1_500, 200, r), Some((1_500, 0, 200)), "stopped inside the range");
    assert_eq!(clip_in_punch(1_500, 5_000, r), Some((1_500, 0, 500)), "started inside the range");
    assert_eq!(clip_in_punch(0, 1_000, r), None, "stopped before the range");
    assert_eq!(clip_in_punch(2_000, 100, r), None, "started after it");
}

#[test]
fn a_punched_take_replaces_only_the_range_and_keeps_the_old_take_underneath() {
    let (mut m, a, _) = session();
    let dir = scratch("punch");
    let (p1, p2) = (dir.join("Vox_take01.wav"), dir.join("Vox_take02.wav"));
    write_take(&p1, 48_000, 1); // 1 s at 0
    write_take(&p2, 48_000, 1); // a take recorded from 0 s (pre-roll), punch 0.25..0.5 s
    m.place_take(a, 0, &p1).unwrap_or_else(|e| panic!("{e}"));
    let info = m.place_take_in(a, 0, &p2, Some(Range::new(12_000, 24_000))).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((info.start, info.length, info.number, info.playlist), (12_000, 12_000, 2, 1));
    let t = m.session.track(a).unwrap_or_else(|| panic!("t"));
    let c = t.clips();
    assert_eq!(c.len(), 3, "the old take's head and tail stay, the punch is the new take");
    assert_eq!(c.iter().map(|k| (k.start, k.length)).collect::<Vec<_>>(), vec![(0, 12_000), (12_000, 12_000), (24_000, 24_000)]);
    assert_eq!(c[1].name, "Vox take 02");
    assert_eq!(t.playlists[0].clips[0].length, 48_000, "the old take is intact underneath");
    // A take that misses the range places nothing.
    let p3 = dir.join("Vox_take03.wav");
    write_take(&p3, 100, 1);
    assert!(m.place_take_in(a, 0, &p3, Some(Range::new(12_000, 24_000))).is_err());
    assert_eq!(m.takes.len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_take_over_part_of_a_clip_keeps_the_rest_of_that_clip() {
    let (mut m, a, _) = session();
    let dir = scratch("partial");
    let (back, t1, t2) = (dir.join("back.wav"), dir.join("t1.wav"), dir.join("t2.wav"));
    write_take(&back, 10_000, 1);
    write_take(&t1, 1_000, 1);
    write_take(&t2, 1_000, 1);
    m.place_take(a, 0, &back).unwrap_or_else(|e| panic!("{e}"));
    // Over the start of the backing: the rest of it stays, from where the take ends.
    m.place_take(a, 0, &t1).unwrap_or_else(|e| panic!("{e}"));
    let clips = m.session.track(a).unwrap_or_else(|| panic!("t")).clips().to_vec();
    assert_eq!(clips.iter().map(|c| (c.start, c.length)).collect::<Vec<_>>(), vec![(0, 1_000), (1_000, 9_000)]);
    match &clips[1].content {
        ClipContent::Audio { offset, .. } => assert_eq!(*offset, 1_000, "the remainder plays the same audio it did"),
        other => panic!("{other:?}"),
    }
    // Inside the remainder: it is split in two around the take.
    m.place_take(a, 4_000, &t2).unwrap_or_else(|e| panic!("{e}"));
    let clips = m.session.track(a).unwrap_or_else(|| panic!("t")).clips().to_vec();
    assert_eq!(clips.iter().map(|c| (c.start, c.length)).collect::<Vec<_>>(), vec![(0, 1_000), (1_000, 3_000), (4_000, 1_000), (5_000, 5_000)]);
    match &clips[3].content {
        ClipContent::Audio { offset, .. } => assert_eq!(*offset, 5_000),
        other => panic!("{other:?}"),
    }
    let ids: std::collections::HashSet<_> = clips.iter().map(|c| c.id).collect();
    assert_eq!(ids.len(), clips.len(), "every clip has its own id");
    let _ = std::fs::remove_dir_all(&dir);
}
