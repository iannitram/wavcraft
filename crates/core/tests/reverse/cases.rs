//! Additional reverse and invert integration test cases.

use super::*;

#[test]
fn reverse_twice_restores_every_bit() {
    let tmp = TempDir::new("twice");
    let frames = 2 * BLOCK_FRAMES + 17;
    let mut left: Vec<f32> = (0..frames).map(|k| (k as f32 + 1.0) * 0.25).collect();
    left[100] = -0.0_f32;
    left[90_000] = 0.0_f32;
    let right: Vec<f32> = (0..frames).map(|k| -(k as f32 + 1.0) * 0.5).collect();
    let mut e = editor(&tmp.0, &[left.clone(), right.clone()]);
    let sel = 10..frames as u64 - 10;
    e.run(reverse_id(), sel.clone()).unwrap();
    e.run(reverse_id(), sel).unwrap();
    assert_eq!(bits(&channel(&e, 0)), bits(&left));
    assert_eq!(bits(&channel(&e, 1)), bits(&right));
}

#[test]
fn reverse_respects_the_active_channel_mask() {
    let tmp = TempDir::new("mask");
    let frames = BLOCK_FRAMES + 50;
    let left: Vec<f32> = (0..frames).map(|k| (k + 1) as f32).collect();
    let right: Vec<f32> = (0..frames).map(|k| -((k + 1) as f32)).collect();
    let mut e = editor(&tmp.0, &[left.clone(), right.clone()]);
    e.channels = ChannelMask::only(1);
    e.run(reverse_id(), 0..0).unwrap();
    let want_r: Vec<f32> = right.iter().copied().rev().collect();
    assert_eq!(bits(&channel(&e, 0)), bits(&left), "disabled left channel untouched");
    assert_eq!(bits(&channel(&e, 1)), bits(&want_r), "active right channel reversed");
}

#[test]
fn reverse_odd_and_single_frame_selections() {
    let tmp = TempDir::new("odd-single");
    let input = vec![10.0_f32, 20.0_f32, 30.0_f32, 40.0_f32, 50.0_f32, 60.0_f32, 70.0_f32];
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    e.run(reverse_id(), 1..6).unwrap();
    let after_odd = [10.0_f32, 60.0_f32, 50.0_f32, 40.0_f32, 30.0_f32, 20.0_f32, 70.0_f32];
    assert_eq!(bits(&channel(&e, 0)), bits(&after_odd));

    e.run(reverse_id(), 2..3).unwrap();
    assert_eq!(bits(&channel(&e, 0)), bits(&after_odd), "reversing one frame changes no sample");
}

#[test]
fn reverse_is_repeatable_with_repeat_last_command() {
    let tmp = TempDir::new("repeat");
    let input = vec![1.0_f32, 2.0_f32, 3.0_f32, 4.0_f32, 5.0_f32, 6.0_f32];
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    e.run(reverse_id(), 0..4).unwrap();
    assert_eq!(bits(&channel(&e, 0)), bits(&[4.0_f32, 3.0_f32, 2.0_f32, 1.0_f32, 5.0_f32, 6.0_f32]));
    assert_eq!(e.label(ActionId::RepeatLast), "Repeat Reverse");
    e.run(ActionId::RepeatLast, 2..6).unwrap();
    assert_eq!(bits(&channel(&e, 0)), bits(&[4.0_f32, 3.0_f32, 6.0_f32, 5.0_f32, 1.0_f32, 2.0_f32]));
}

#[test]
fn reverse_and_invert_are_bit_exact_and_commute() {
    let input = vec![0.25_f32, -0.5_f32, 0.0_f32, -0.0_f32, 1.25_f32];
    let want = [-1.25_f32, 0.0_f32, -0.0_f32, 0.5_f32, -0.25_f32];

    let tmp1 = TempDir::new("inv-then-rev");
    let mut e1 = editor(&tmp1.0, std::slice::from_ref(&input));
    e1.run(invert_id(), 0..0).unwrap();
    e1.run(reverse_id(), 0..0).unwrap();
    assert_eq!(bits(&channel(&e1, 0)), bits(&want));

    let tmp2 = TempDir::new("rev-then-inv");
    let mut e2 = editor(&tmp2.0, std::slice::from_ref(&input));
    e2.run(reverse_id(), 0..0).unwrap();
    e2.run(invert_id(), 0..0).unwrap();
    assert_eq!(bits(&channel(&e2, 0)), bits(&want));
}
