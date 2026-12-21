//! Core action table uniqueness, whole-file cut/copy, rough-cut editing, and left-channel actions.

use std::collections::HashSet;

use wavcraft_core::actions::{ActionId, TABLE, action, by_name};

use super::{TempDir, editor, now, stereo};

#[test]
fn t1_every_action_has_a_unique_name() {
    let mut names = HashSet::new();
    for a in TABLE {
        assert!(names.insert(a.name), "name {} twice", a.name);
        assert_eq!(by_name(a.name).map(|b| b.id), Some(a.id));
        assert_eq!(action(a.id).name, a.name);
    }
    // The keys are in `shortcuts` now, one test each (tests/shortcuts.rs).
}

#[test]
fn t2_cut_and_copy_with_no_selection_take_the_whole_file() {
    let t = TempDir::new("whole");
    let data = stereo(1000);
    let mut e = editor(&t.0, &data);
    let out = e.run(ActionId::Copy, 10..10).unwrap();
    assert!(!out.doc_changed);
    assert_eq!(e.clipboard().map(|c| c.len_frames()), Some(1000));
    // Paste at frame 500 inserts the whole file there.
    let out = e.run(ActionId::Paste, 500..500).unwrap();
    assert!(out.doc_changed);
    assert_eq!(out.selection, 500..1500);
    let c = now(&e);
    assert_eq!(c[0].len(), 2000);
    assert_eq!(&c[0][500..1500], &data[0][..]);
    // Cut with no selection empties it into the clipboard.
    let mut e = editor(&t.0.join("b"), &data);
    let out = e.run(ActionId::Cut, 0..0).unwrap();
    assert!(out.doc_changed);
    assert_eq!(e.history.current().len_frames(), 0);
    assert_eq!(e.clipboard().map(|c| c.len_frames()), Some(1000));
}

#[test]
fn t3_a_rough_cut_through_actions_only_and_undo_to_open() {
    let t = TempDir::new("rough");
    let data = stereo(10_000);
    let mut e = editor(&t.0, &data);
    let mut model = data.clone();
    let cut = |m: &mut Vec<Vec<f32>>, r: std::ops::Range<usize>| -> Vec<Vec<f32>> { m.iter_mut().map(|c| c.drain(r.clone()).collect()).collect() };
    for k in 0..10 {
        let a = 100 + k * 300;
        e.run(ActionId::Delete, a as u64..(a + 50) as u64).unwrap();
        cut(&mut model, a..a + 50);
    }
    for k in 0..3 {
        let a = 200 + k * 1000;
        e.run(ActionId::Cut, a as u64..(a + 100) as u64).unwrap();
        let clip = cut(&mut model, a..a + 100);
        let at = 5000 - k * 700;
        e.run(ActionId::Paste, at as u64..at as u64).unwrap();
        for (c, piece) in model.iter_mut().zip(clip) {
            c.splice(at..at, piece);
        }
    }
    e.run(ActionId::Silence, 1000..1100).unwrap();
    model.iter_mut().for_each(|c| c[1000..1100].fill(0.0));
    e.run(ActionId::Silence, 2000..2010).unwrap();
    model.iter_mut().for_each(|c| c[2000..2010].fill(0.0));
    let out = e.run(ActionId::Crop, 500..9000).unwrap();
    assert_eq!(out.selection, 0..8500);
    model.iter_mut().for_each(|c| {
        c.truncate(9000);
        c.drain(..500);
    });
    assert_eq!(now(&e), model);
    // History: Open plus 10 + 6 + 2 + 1 steps; back to Open is the original, bit for bit.
    assert_eq!(e.history.steps().len(), 20);
    e.history.go_to(0);
    let back: Vec<Vec<u32>> = now(&e).iter().map(|c| c.iter().map(|x| x.to_bits()).collect()).collect();
    let orig: Vec<Vec<u32>> = data.iter().map(|c| c.iter().map(|x| x.to_bits()).collect()).collect();
    assert_eq!(back, orig);
}

#[test]
fn t4_up_selects_the_left_channel_and_silence_leaves_the_right_alone() {
    let t = TempDir::new("left");
    let data = stereo(1000);
    let mut e = editor(&t.0, &data);
    let out = e.run(ActionId::LeftChannel, 100..200).unwrap();
    assert_eq!(out.message.as_deref(), Some("Editing the left channel only"));
    e.run(ActionId::Silence, 100..200).unwrap();
    let c = now(&e);
    assert!(c[0][100..200].iter().all(|x| *x == 0.0));
    assert_eq!(c[1], data[1], "right untouched");
    // Up again: both channels.
    let out = e.run(ActionId::LeftChannel, 100..200).unwrap();
    assert_eq!(out.message.as_deref(), Some("Editing both channels"));
}

#[test]
fn t9b_up_then_delete_silences_the_left_range_and_keeps_the_length() {
    let t = TempDir::new("leftdel");
    let data = stereo(1000);
    let mut e = editor(&t.0, &data);
    e.run(ActionId::LeftChannel, 0..0).unwrap();
    let out = e.run(ActionId::Delete, 300..400).unwrap();
    assert_eq!(out.message.as_deref(), Some("Delete Audio"));
    let c = now(&e);
    assert_eq!(c[0].len(), 1000);
    assert!(c[0][300..400].iter().all(|x| *x == 0.0));
    assert_eq!(c[1], data[1]);
}
