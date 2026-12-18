use super::super::compressors::Latent;
use super::params::PARAMS;
use super::shifter::Shifter;
use super::*;

fn params(scale: f64, fft: f64, pts: &[(f64, f64)]) -> Vec<f64> {
    let mut p: Vec<f64> = PARAMS.iter().map(|d| d.default).collect();
    p[SCALE] = scale;
    p[FFT_SIZE] = fft;
    p[COUNT] = pts.len() as f64;
    for (k, (f, d)) in pts.iter().enumerate() {
        p[POINTS + 2 * k] = *f;
        p[POINTS + 2 * k + 1] = *d;
    }
    p
}

/// Audition's "+90 Degrees" (FFT 16384): 4096 Hann-windowed taps, a 1/(pi n) Hilbert kernel
/// on odd taps, and 1/2048 on even ones from the untouched DC and Nyquist bins.
#[test]
fn plus_ninety_matches_auditions_taps() {
    let h = taps(&params(1.0, 2.0, &[(20.0, 90.0), (24_000.0, 90.0)]), 48_000.0);
    assert_eq!(h.len(), 4096);
    assert!((h[2048 + 1] + std::f64::consts::FRAC_2_PI).abs() < 1e-5, "{}", h[2049]);
    assert!((h[2048 + 3] + std::f64::consts::FRAC_2_PI / 3.0).abs() < 1e-5, "{}", h[2051]);
    assert!((h[2048] - 1.0 / 2048.0).abs() < 1e-6, "{}", h[2048]);
}

/// "Mess with the Phase": straight lines over log frequency between the points.
#[test]
fn log_scale_interpolates_over_log_frequency() {
    let p = params(1.0, 3.0, &[(23.414, 360.0), (100.737, -360.0), (810.586, 360.0)]);
    let ph = phase_at(&p, &[10.0, 23.414, (23.414f64 * 100.737).sqrt(), 100.737, 20_000.0]);
    assert_eq!((ph[0], ph[1]), (360.0, 360.0));
    assert!(ph[2].abs() < 1e-9 && (ph[3] + 360.0).abs() < 1e-9 && (ph[4] - 360.0).abs() < 1e-9, "{ph:?}");
}

/// The B-spline approximates its inner points: a lone peak does not reach them.
#[test]
fn spline_curves_round_off_the_points() {
    let mut p = params(1.0, 0.0, &[(20.0, 0.0), (1000.0, 180.0), (24_000.0, 0.0)]);
    p[SPLINE] = 1.0;
    let ph = phase_at(&p, &[20.0, 1000.0, 24_000.0]);
    // The doubled end point pulls the start a sixth of the way toward its neighbour, as in
    // Audition (its first sample is (5 P0 + P1) / 6).
    assert!((ph[0] - 30.0).abs() < 1e-9 && ph[1] > 60.0 && ph[1] < 180.0 && ph[2].abs() < 1e-9, "{ph:?}");
}

/// An impulse comes out as the taps, centred on it, once the latency is taken off.
#[test]
fn the_stream_applies_the_taps_with_its_latency() {
    let p = params(1.0, 0.0, &[(20.0, 90.0), (24_000.0, 90.0)]);
    let h = taps(&p, 48_000.0);
    let mut s = Shifter::new(&p, vec![true, false], 48_000);
    let lat = s.latency();
    let n = 6000;
    let mut x = vec![0.0f32; n];
    x[1000] = 1.0;
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    s.run(&[&x, &x], &mut [&mut l, &mut r]);
    for k in 0..h.len() {
        let at = 1000 + lat - h.len() / 2 + k;
        assert!((f64::from(l[at]) - h[k]).abs() < 1e-6, "tap {k}");
    }
    assert_eq!(r[1000 + lat], 1.0);
}
