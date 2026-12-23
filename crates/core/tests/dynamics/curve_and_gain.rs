//! Static curve, steady-state levels, and attack/release time-constant tests for Dynamics.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use super::{RATE, amp, db, params, peak, run, sine};
use wavcraft_core::effects::dynamics::static_curve;

#[test]
fn static_curve_follows_the_settings() {
    let p = params("knee_db=0");
    assert!((static_curve(&p, -40.0) - -40.0).abs() < 1e-9, "unity between the gate and the compressor");
    assert!((static_curve(&p, -20.0) - -20.0).abs() < 1e-9);
    let out = static_curve(&p, -10.0);
    assert!((out - -16.666_666).abs() < 1e-4, "3:1 above -20 dB: -10 in gives {out}");
    assert!((static_curve(&p, 0.0) - -13.333_333).abs() < 1e-4);
    let lim = params("knee_db=0 comp_ratio=1 limit_db=-1");
    assert!((static_curve(&lim, 6.0) - -1.0).abs() < 1e-9, "the limiter caps at -1 dB");
    let exp = params("expand_ratio=2");
    assert!((static_curve(&exp, -70.0) - -80.0).abs() < 1e-9, "2:1 expander below -60: -70 in gives -80");
    assert!((static_curve(&exp, -60.0) - -60.0).abs() < 1e-9);
    let mk = params("makeup_db=6");
    assert!((static_curve(&mk, -40.0) - -34.0).abs() < 1e-9);
    // the soft knee is continuous and between the straight lines
    let soft = params("knee_db=6");
    let a = static_curve(&soft, -20.0);
    assert!(a < -20.0 && a > -21.0, "{a}");
}

#[test]
fn steady_sines_reach_the_static_curve_level() {
    let frames = RATE as usize * 4;
    let p = params("");
    for level in [-40.0, -10.0, 0.0] {
        let out = run("sines", "", &[sine(level, 1000.0, frames)], 0..0);
        let tail = &out[0][frames - RATE as usize / 2..];
        let got = db(peak(tail));
        let want = static_curve(&p, level);
        assert!((got - want).abs() < 0.5, "sine at {level} dBFS: got {got:.2} dB, curve says {want:.2} dB");
    }
}

/// A constant input makes the detector's rise and fall easy to read: with the threshold at the
/// floor and a ratio of 20, the gain in dB is a straight line of the smoothed level.
fn gain_trace(args: &str, steps: &[(f64, usize)]) -> Vec<f64> {
    let mut input = Vec::new();
    for (level, n) in steps {
        input.extend(std::iter::repeat_n(amp(*level), *n));
    }
    let out = run("trace", args, &[input.clone()], 0..0);
    out[0].iter().zip(&input).map(|(o, i)| db((*o / *i) as f64)).collect()
}

/// Frames until `trace` has covered 63.2 % of the way from `from` to `to`.
fn time_constant_ms(trace: &[f64], start: usize, from: f64, to: f64) -> f64 {
    let target = from + (to - from) * 0.632_120_6;
    let hit = trace[start..].iter().position(|g| if to < from { *g <= target } else { *g >= target }).unwrap();
    hit as f64 * 1000.0 / RATE as f64
}

#[test]
fn attack_and_release_follow_their_time_constants() {
    let base = "comp_db=-60 comp_ratio=20 knee_db=0 limit_db=0 attack_ms=20 release_ms=200";
    let n1 = RATE as usize / 2;
    let n2 = RATE as usize * 3;
    let trace = gain_trace(base, &[(-30.0, n1), (-10.0, n2), (-30.0, n2)]);
    let settled = |at: usize| trace[at];
    let g_lo = settled(n1 - 1);
    let g_hi = settled(n1 + n2 - 1);
    assert!(g_hi < g_lo - 5.0, "more reduction at the louder level: {g_lo} -> {g_hi}");
    let attack = time_constant_ms(&trace, n1, g_lo, g_hi);
    assert!((attack - 20.0).abs() < 6.0, "attack time constant {attack} ms, wanted 20 ms within 30 %");
    let release = time_constant_ms(&trace, n1 + n2, g_hi, trace[n1 + 2 * n2 - 1]);
    assert!((release - 200.0).abs() < 60.0, "release time constant {release} ms, wanted 200 ms within 30 %");
}
