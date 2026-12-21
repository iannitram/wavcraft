//! Zero-crossing selection adjustment actions across mono and stereo active-channel masks.

use wavcraft_core::actions::{ActionId, Toward, zero_crossing};

use super::{RATE, TempDir, editor};

/// A 1 kHz sine at 48 kHz (48 frames a cycle), phase-shifted so no sample is exactly 0.
fn tone(frames: usize, phase: f64) -> Vec<f32> {
    (0..frames).map(|k| (std::f64::consts::TAU * 1000.0 * k as f64 / f64::from(RATE) + phase).sin() as f32).collect()
}

/// Whether the signal changes sign between frames `i - 1` and `i`, or frame `i` is 0.
fn is_crossing(x: &[f32], i: u64) -> bool {
    let i = i as usize;
    i > 0 && (x[i] == 0.0 || (x[i - 1] < 0.0) != (x[i] < 0.0))
}

#[test]
fn t6_zero_crossing_adjusts_land_on_sign_changes_of_the_1khz_tone() {
    let t = TempDir::new("zero");
    let left = tone(48_000, 0.3);
    let mut e = editor(&t.0, std::slice::from_ref(&left));
    let sel = 1000..5000;
    let crossings_between = |a: u64, b: u64| (a.min(b) + 1..a.max(b)).filter(|&i| is_crossing(&left, i)).count();
    let check = |id, out: std::ops::Range<u64>, moved_start: Option<bool>, moved_end: Option<bool>| {
        for (edge, was, side) in [(out.start, sel.start, moved_start), (out.end, sel.end, moved_end)] {
            match side {
                None => assert_eq!(edge, was, "{id:?}: this edge stays"),
                Some(right) => {
                    assert!(is_crossing(&left, edge), "{id:?}: {edge} is a sign change");
                    assert!(if right { edge >= was } else { edge <= was }, "{id:?}: {was} -> {edge} moves the right way");
                    assert!(edge.abs_diff(was) <= 480, "{id:?}: within 10 ms");
                    assert_eq!(crossings_between(was, edge), 0, "{id:?}: the nearest one");
                }
            }
        }
    };
    for (id, s, en) in [
        (ActionId::ZeroInward, Some(true), Some(false)),
        (ActionId::ZeroOutward, Some(false), Some(true)),
        (ActionId::ZeroLeftToLeft, Some(false), None),
        (ActionId::ZeroLeftToRight, Some(true), None),
        (ActionId::ZeroRightToLeft, None, Some(false)),
        (ActionId::ZeroRightToRight, None, Some(true)),
    ] {
        let out = e.run(id, sel.clone()).unwrap();
        assert!(!out.doc_changed, "{id:?} only moves the selection");
        assert_ne!(out.selection, sel, "{id:?} moved something");
        check(id, out.selection, s, en);
    }
    assert_eq!(e.history.steps().len(), 1, "no history step for a selection change");
    // On a crossing already: the edge steps to the next one (Hyperion's check of #7: Shift+J and
    // Shift+L did nothing there), so pressing the key again walks along the crossings.
    let on = (1001..2000).find(|&i| is_crossing(&left, i)).unwrap();
    let next = (on + 1..on + 480).find(|&i| is_crossing(&left, i)).unwrap();
    assert_eq!(e.run(ActionId::ZeroLeftToRight, on..5000).unwrap().selection.start, next);
    let end_on = (4000..5000).rev().find(|&i| is_crossing(&left, i)).unwrap();
    let end_next = (end_on + 1..end_on + 480).find(|&i| is_crossing(&left, i)).unwrap();
    assert_eq!(e.run(ActionId::ZeroRightToRight, 1000..end_on).unwrap().selection.end, end_next);
    let prev = (end_on - 480..end_on).rev().find(|&i| is_crossing(&left, i)).unwrap();
    assert_eq!(e.run(ActionId::ZeroRightToLeft, 1000..end_on).unwrap().selection.end, prev);
}

#[test]
fn zero_crossing_finds_none_beyond_10_ms_and_never_turns_the_selection_inside_out() {
    let t = TempDir::new("zero-none");
    // DC for 2,000 frames, then a step down: the only crossing is at 2000.
    let x: Vec<f32> = (0..4000).map(|k| if k < 2000 { 0.5 } else { -0.5 }).collect();
    let mut e = editor(&t.0, &[x]);
    // 900 frames away (more than 480): the edge stays.
    assert_eq!(e.run(ActionId::ZeroRightToRight, 100..1100).unwrap().selection, 100..1100);
    // 300 frames away: it moves there.
    assert_eq!(e.run(ActionId::ZeroRightToRight, 100..1700).unwrap().selection, 100..2000);
    // Inward with both edges finding the same crossing would leave nothing: unchanged.
    let out = e.run(ActionId::ZeroInward, 1900..2100).unwrap();
    assert_eq!(out.selection, 1900..2100);
    assert!(out.message.unwrap().contains("No zero crossings"));
    // It needs a selection.
    assert!(!e.enabled(ActionId::ZeroInward, &(50..50)));
}

#[test]
fn zero_crossing_on_stereo_uses_the_active_channels() {
    let t = TempDir::new("zero-stereo");
    // Left crosses at 1000, right at 1200 (both 0.5 -> -0.5).
    let step = |at: usize| (0..3000).map(move |k| if k < at { 0.5f32 } else { -0.5 }).collect::<Vec<f32>>();
    let mut e = editor(&t.0, &[step(1000), step(1200)]);
    let doc = e.history.current().clone();
    use wavcraft_core::doc::edit::ChannelMask;
    assert_eq!(zero_crossing(&doc, ChannelMask::only(0), 900, Toward::Right, 480).unwrap(), Some(1000));
    assert_eq!(zero_crossing(&doc, ChannelMask::only(1), 900, Toward::Right, 480).unwrap(), Some(1200));
    // Both: the mix is 0 from 1000 to 1199, and 0 counts as a crossing.
    assert_eq!(zero_crossing(&doc, ChannelMask::ALL, 900, Toward::Right, 480).unwrap(), Some(1000));
    e.run(ActionId::RightChannel, 0..0).unwrap();
    assert_eq!(e.run(ActionId::ZeroRightToRight, 0..900).unwrap().selection, 0..1200, "Down: the right channel only");
    // Ends of the file are safe.
    assert_eq!(zero_crossing(&doc, ChannelMask::ALL, 0, Toward::Left, 480).unwrap(), None);
    assert_eq!(zero_crossing(&doc, ChannelMask::ALL, 3000, Toward::Right, 480).unwrap(), None);
}
