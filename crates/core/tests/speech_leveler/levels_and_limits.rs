//! Tests for target leveling, amount zero, gap gating, and gain bounds.

use super::*;

#[test]
fn quiet_and_loud_talkers_both_land_near_the_target() {
    let tmp = TempDir::new("levels");
    let mut x = speechlike(3, -30.0);
    x.extend(speechlike(3, -10.0));
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let out = read(&level(&d, &params(-18.0, 100.0, 30.0, 30.0, -45.0), 0..0), 0);
    let n = RATE as usize;
    let before = (rms_db(&x[n..3 * n]), rms_db(&x[4 * n..]));
    let (a, b) = (rms_db(&out[n..3 * n]), rms_db(&out[4 * n..]));
    assert!((before.0 + 30.0).abs() < 0.1 && (before.1 + 10.0).abs() < 0.1, "test signal levels {before:?}");
    assert!((a + 18.0).abs() <= 3.0, "quiet half ends at {a:.2} dB");
    assert!((b + 18.0).abs() <= 3.0, "loud half ends at {b:.2} dB");
}

#[test]
fn amount_zero_is_bit_identical() {
    let tmp = TempDir::new("zero");
    let mut x = speechlike(2, -30.0);
    x.extend(speechlike(2, -10.0));
    let d = doc(&tmp.0, &[x.clone(), x.iter().map(|v| v * 0.5).collect()]);
    let out = level(&d, &params(-18.0, 0.0, 12.0, 12.0, -45.0), 0..0);
    for (c, src) in [(0, x.clone()), (1, x.iter().map(|v| v * 0.5).collect::<Vec<f32>>())] {
        let got = read(&out, c);
        assert!(got.iter().zip(&src).all(|(a, b)| a.to_bits() == b.to_bits()), "channel {c} changed");
    }
}

#[test]
fn a_gap_of_noise_is_not_raised() {
    let tmp = TempDir::new("gate");
    let mut x = speechlike(3, -30.0);
    x.extend(noise(3, -60.0));
    x.extend(speechlike(3, -10.0));
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let out = read(&level(&d, &params(-18.0, 100.0, 12.0, 12.0, -45.0), 0..0), 0);
    let n = RATE as usize;
    let (from, to) = (5 * n, 6 * n); // the gap's last second
    let raised = rms_db(&out[from..to]) - rms_db(&x[from..to]);
    assert!(raised <= 1.0, "the gap was raised by {raised:.2} dB");
}

#[test]
fn gain_never_exceeds_the_ceiling_or_the_cut_floor() {
    let tmp = TempDir::new("limits");
    let mut x = speechlike(2, -50.0);
    x.extend(speechlike(2, 0.0));
    let d = doc(&tmp.0, std::slice::from_ref(&x));
    let out = read(&level(&d, &params(-18.0, 100.0, 6.0, 4.0, -80.0), 0..0), 0);
    let (up, down) = (10f64.powf(6.0 / 20.0), 10f64.powf(-4.0 / 20.0));
    let mut seen_up = 0.0f64;
    let mut seen_down = f64::MAX;
    for (a, b) in out.iter().zip(&x) {
        if b.abs() > 1e-4 {
            let g = (*a as f64 / *b as f64).abs();
            assert!(g <= up * 1.0001 && g >= down * 0.9999, "gain {g} outside {down}..{up}");
            seen_up = seen_up.max(g);
            seen_down = seen_down.min(g);
        }
    }
    assert!(seen_up > up * 0.9, "the quiet part should reach the ceiling, got {seen_up}");
    assert!(seen_down < down * 1.1, "the loud part should reach the floor, got {seen_down}");
}
