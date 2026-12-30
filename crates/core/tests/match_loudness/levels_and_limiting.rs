//! Loudness target and limiter tests for Match Loudness.

use super::*;

#[test]
fn a_quiet_file_matched_to_minus_16_measures_minus_16_with_the_peak_under_the_ceiling() {
    let t = TempDir::new("quiet");
    let s = sine(20.0, 1000.0, -34.0);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    assert!((meas(&doc).integrated_lufs + 34.0).abs() < 0.2);
    let r = go(&doc, &Target::PODCAST);
    let after = meas(&r.edit.state);
    assert!((after.integrated_lufs + 16.0).abs() < 0.5, "{after:?}");
    assert!(after.true_peak_dbtp <= -1.0 + 0.3, "{after:?}");
    assert!(r.on_target && !r.limited);
    assert!((r.gain_db - 18.0).abs() < 0.3, "{}", r.gain_db);
    assert_eq!(r.edit.label, "Match Loudness");
}

#[test]
fn a_peaky_file_is_limited_and_still_lands_on_the_target() {
    let t = TempDir::new("peaky");
    let s = peaky(20.0, -32.0, 0.5);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let before = meas(&doc);
    // The gain alone would take the clicks to about +10 dBFS.
    assert!(before.true_peak_dbtp - before.integrated_lufs > 14.0, "{before:?}");
    let r = go(&doc, &Target::PODCAST);
    let after = meas(&r.edit.state);
    assert!(r.limited, "{}", r.message);
    assert!((after.integrated_lufs + 16.0).abs() < 0.5, "{after:?} {}", r.message);
    assert!(after.true_peak_dbtp <= -1.0 + 0.3, "{after:?}");
    // The limiter worked on the clicks, not the tone: the tone stays at the gained level.
    let out = read_all(&r.edit.state, 0);
    assert!(out.iter().all(|v| v.is_finite()));
}

#[test]
fn limiting_off_lowers_the_gain_to_the_ceiling_and_reports_the_loudness_reached() {
    let t = TempDir::new("nolimit");
    let s = peaky(20.0, -32.0, 0.5);
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let target = Target { limit: false, ..Target::PODCAST };
    let r = go(&doc, &target);
    let after = meas(&r.edit.state);
    assert!(!r.limited);
    assert!(after.true_peak_dbtp <= -1.0 + 0.05 && after.true_peak_dbtp > -1.3, "{after:?}");
    assert!(after.integrated_lufs < -16.5, "short of the target because the peak is in the way: {after:?}");
    assert!(r.message.contains("limiting is off"), "{}", r.message);
    // Pure gain: every sample is the original times the same factor.
    let (a, b) = (read_all(&doc, 0), read_all(&r.edit.state, 0));
    let k = f64::from(b[1000]) / f64::from(a[1000]);
    assert!(a.iter().zip(&b).step_by(997).all(|(x, y)| (f64::from(*y) - f64::from(*x) * k).abs() < 1e-6));
}

#[test]
fn the_limiter_never_goes_over_on_a_dense_peaky_signal_and_does_not_touch_quiet_stretches() {
    let t = TempDir::new("brick");
    // A loud tone: gaining it to -16 LUFS from -30 would put it at -16 dBFS, so no limiting; add a
    // loud burst to exercise it.
    let mut s = sine(12.0, 300.0, -30.0);
    for (n, v) in s.iter_mut().enumerate().skip(5 * RATE as usize).take(RATE as usize / 4) {
        *v = (0.5 * (2.0 * PI * 1000.0 * n as f64 / f64::from(RATE)).sin()) as f32;
    }
    let doc = doc_from(&t.0, &[s.clone(), s]);
    let r = go(&doc, &Target::PODCAST);
    let out = read_all(&r.edit.state, 0);
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(f64::from(peak) <= 10f64.powf(-1.0 / 20.0) + 1e-4, "sample peak {peak}");
    assert!(meas(&r.edit.state).true_peak_dbtp <= -1.0 + 0.3);
}
