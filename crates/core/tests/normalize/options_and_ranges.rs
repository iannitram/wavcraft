//! Independent channel, DC bias, selection, channel mask, and silence Normalize tests.

use super::*;

#[test]
fn normalize_channels_separately_when_equally_is_off() {
    let tmp = TempDir::new("separately");
    let n = 2 * BLOCK_FRAMES + 5;
    let l = tone_with_spike(0.4, n, 300, 0.5);
    let r = tone_with_spike(0.2, n, 90_000, 0.25);
    let mut e = editor(&tmp.0, &[l.clone(), r.clone()]);
    run(&mut e, "equally=off", 0..0);
    assert_eq!(channel(&e, 0), scaled(&l, 2.0), "left: 0.5 to 1.0");
    assert_eq!(channel(&e, 1), scaled(&r, 4.0), "right: 0.25 to 1.0");
}

#[test]
fn normalize_dc_bias_adjust_removes_the_mean_first() {
    // 0.5, 0.0, 0.5, 0.0, ...: mean 0.25, so centred it swings +/-0.25.
    let n = 2 * BLOCK_FRAMES + 2;
    let input: Vec<f32> = (0..n).map(|k| if k % 2 == 0 { 0.5 } else { 0.0 }).collect();

    let tmp = TempDir::new("dc-on");
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    run(&mut e, "dc_bias=on", 0..0);
    let want: Vec<f32> = (0..n).map(|k| if k % 2 == 0 { 1.0 } else { -1.0 }).collect();
    assert_eq!(channel(&e, 0), want, "centred, then +/-0.25 brought to +/-1.0");

    let tmp2 = TempDir::new("dc-off");
    let mut e = editor(&tmp2.0, std::slice::from_ref(&input));
    run(&mut e, "", 0..0);
    let want: Vec<f32> = (0..n).map(|k| if k % 2 == 0 { 1.0 } else { 0.0 }).collect();
    assert_eq!(channel(&e, 0), want, "off by default: the offset is scaled with the rest");
}

#[test]
fn normalize_a_selection_by_its_own_peak_and_leave_the_rest() {
    let tmp = TempDir::new("range");
    let n = 3 * BLOCK_FRAMES;
    let mut input = tone_with_spike(0.2, n, 100_000, 0.25);
    input[5] = 0.9; // louder, but outside the selection
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    let sel = 50_000..150_000u64;
    run(&mut e, "", sel.clone());
    let out = channel(&e, 0);
    assert_eq!(&out[..50_000], &input[..50_000], "before the selection: untouched");
    assert_eq!(&out[150_000..], &input[150_000..], "after the selection: untouched");
    assert_eq!(&out[50_000..150_000], &scaled(&input[50_000..150_000], 4.0)[..], "the selection's own peak 0.25 to 1.0");
}

#[test]
fn normalize_measures_only_the_active_channels() {
    let tmp = TempDir::new("mask");
    let n = BLOCK_FRAMES + 40;
    let l = tone_with_spike(0.2, n, 700, 0.25);
    let r = tone_with_spike(0.4, n, 800, 1.0);
    let mut e = editor(&tmp.0, &[l.clone(), r.clone()]);
    e.channels = ChannelMask::only(0);
    run(&mut e, "", 0..0);
    assert_eq!(channel(&e, 0), scaled(&l, 4.0), "the right channel's peak is not counted");
    assert_eq!(channel(&e, 1), r, "the disabled channel is untouched");
}

#[test]
fn normalize_leaves_a_silent_file_silent() {
    let tmp = TempDir::new("silent");
    let n = BLOCK_FRAMES + 3;
    let input = vec![0.0f32; n];
    let mut e = editor(&tmp.0, &[input.clone(), input.clone()]);
    run(&mut e, "equally=off dc_bias=on", 0..0);
    assert_eq!(channel(&e, 0), input);
    assert_eq!(channel(&e, 1), input);
}
