//! Unit tests for the Single-band and Tube-modeled compressor DSP core.

use std::f64::consts::PI;

use super::super::common::{Latent, compress_db, from_db, to_db};
use super::dsp::CompCore;

#[test]
fn single_band_compressor_reduces_by_the_ratio() {
    assert!((compress_db(-10.0, -20.0, 2.0, 0.0) + 5.0).abs() < 1e-9);
    assert_eq!(compress_db(-30.0, -20.0, 4.0, 0.0), 0.0);
    // A square at 0.5 (-6.02 dB) is 13.98 dB over: Audition turns it down by 13.98 x 3/4.
    let mut core = CompCore::new(&[-20.0, 4.0, 1.0, 50.0, 0.0], 1, 48_000);
    let x: Vec<f32> = (0..9600).map(|n| if (n / 24) % 2 == 0 { 0.5 } else { -0.5 }).collect();
    let mut y = vec![0.0f32; x.len()];
    core.run(&[&x], &mut [&mut y]);
    let want = 0.5 * from_db(-13.979_4 * 0.75);
    assert!((f64::from(y[9599].abs()) - want).abs() < 1e-3, "{}", y[9599]);
    // The output lags by the 1 ms look-ahead.
    assert_eq!(core.latency(), 48);
}

/// Audition's measured gain on a 1 kHz sine at -6 dBFS (threshold -20, 4:1, attack 10 ms,
/// release 200 ms): -10.31 dB once settled, against -10.5 for the sine's peak.
#[test]
fn single_band_compressor_settles_where_audition_does_on_a_sine() {
    let mut core = CompCore::new(&[-20.0, 4.0, 10.0, 200.0, 0.0], 1, 48_000);
    let x: Vec<f32> = (0..48_000).map(|n| (0.501_187 * (2.0 * PI * f64::from(n) / 48.0).sin()) as f32).collect();
    let mut y = vec![0.0f32; x.len()];
    core.run(&[&x], &mut [&mut y]);
    let peak = y[40_000..].iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let g = to_db(f64::from(peak) / 0.501_187);
    assert!((g + 10.31).abs() < 0.05, "{g}");
}

/// Observed Attack 0 / Release 0 behaviour (intentionally matched): a square over the
/// threshold is compressed on odd frames only (0 and -6.0 dB alternating).
#[test]
fn compressor_at_zero_times_matches_alternate_frame_behaviour() {
    let mut core = CompCore::new(&[-20.0, 4.0, 0.0, 0.0, 0.0], 1, 48_000);
    let x: Vec<f32> = (0..4800).map(|n| if (n / 24) % 2 == 0 { 0.251_189 } else { -0.251_189 }).collect();
    let mut y = vec![0.0f32; x.len()];
    core.run(&[&x], &mut [&mut y]);
    let look = core.latency();
    assert_eq!(look, 47);
    for out in 1000..1100 {
        let g = to_db(f64::from(y[out + look] / x[out]));
        let want = if out % 2 == 1 { -6.0 } else { 0.0 };
        assert!((g - want).abs() < 0.01, "frame {out}: {g}");
    }
}
