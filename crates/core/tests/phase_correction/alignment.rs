//! Global lag measurement, polarity inversion, delay direction, and mono pass-through tests.

use super::*;

#[test]
fn global_mode_measures_the_lag_and_lines_the_channels_up() {
    let tmp = TempDir::new("global");
    let l = noise(FRAMES, 1);
    let r = delayed(&l, 37);
    let d = doc(&tmp.0, &[l, r]);
    let m = wavcraft_core::effects::measure_lag(&d, 0..FRAMES as u64, [0, 1], 220).unwrap();
    assert_eq!(m, (37, false));
    let out = run(&d, "mode=global polarity=auto");
    let c = corr(&out[0][200..FRAMES - 200], &out[1][200..FRAMES - 200]);
    assert!(c >= 0.99, "correlation {c}");
}

#[test]
fn a_negative_correlation_is_flipped_and_aligned() {
    let tmp = TempDir::new("polarity");
    let l = noise(FRAMES, 2);
    let r: Vec<f32> = delayed(&l, 12).iter().map(|v| -v).collect();
    let d = doc(&tmp.0, &[l, r]);
    let m = wavcraft_core::effects::measure_lag(&d, 0..FRAMES as u64, [0, 1], 220).unwrap();
    assert_eq!(m, (12, true));
    let out = run(&d, "polarity=auto");
    let c = corr(&out[0][200..FRAMES - 200], &out[1][200..FRAMES - 200]);
    assert!(c >= 0.99, "correlation {c}");
    // With polarity off the channels are aligned but stay opposed.
    let out = run(&d, "polarity=off");
    let c = corr(&out[0][200..FRAMES - 200], &out[1][200..FRAMES - 200]);
    assert!(c <= -0.99, "correlation {c}");
}

#[test]
fn the_earlier_channel_is_the_one_delayed() {
    let tmp = TempDir::new("earlier");
    let r = noise(FRAMES, 3);
    let l = delayed(&r, 20);
    let d = doc(&tmp.0, &[l.clone(), r.clone()]);
    let out = run(&d, "");
    assert_eq!(out[0], l, "the later channel is untouched");
    assert_eq!(&out[1][20..], &r[..FRAMES - 20]);
    assert!(out[1][..20].iter().all(|v| *v == 0.0));
}

#[test]
fn mono_passes_unchanged() {
    let tmp = TempDir::new("mono");
    let x = noise(10_000, 4);
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    assert_eq!(run(&d, ""), vec![x]);
}
