use super::super::common::FLOOR_DB;
use super::params::DYNPROC_PARAMS;
use super::{Curve, dynproc};

fn dp(points: usize, t: &[f64], segs: &[(f64, f64)]) -> Vec<f64> {
    let mut p: Vec<f64> = DYNPROC_PARAMS.iter().map(|d| d.default).collect();
    p[dynproc::POINTS] = points as f64;
    for (k, v) in t.iter().enumerate() {
        p[dynproc::THRESHOLD + k] = *v;
    }
    for (s, (kind, r)) in segs.iter().enumerate() {
        p[dynproc::SEGMENT + 2 * s] = *kind;
        p[dynproc::SEGMENT + 2 * s + 1] = *r;
    }
    p
}

#[test]
fn dynamics_processing_curves_match_audition_graphs() {
    use dynproc::{COMPRESSOR as C, EXPANDER as E, INFINITE, NEUTRAL as N};
    // "3:1, Expander < 10dB": Audition's graph puts its points at (-38.8, -96.4) and
    // (-93.9, -100).
    let c = Curve::from_params(&dp(3, &[-10.0, -38.8, -93.9], &[(N, 1.0), (E, 3.0), (C, 15.31), (E, INFINITE)]));
    assert!((c.out_db(-10.0) + 10.0).abs() < 1e-9);
    assert!((c.out_db(-38.8) + 96.4).abs() < 1e-6);
    assert!((c.out_db(-93.9) + 100.0).abs() < 0.01);
    assert_eq!(c.out_db(-95.0), FLOOR_DB);
    // "Voice Over": 2.5:1 above -15, 2:1 below: 0 dB in gives -9, -100 gives -57.5.
    let c = Curve::from_params(&dp(1, &[-15.0], &[(C, 2.5), (C, 2.0)]));
    assert!((c.out_db(0.0) + 9.0).abs() < 1e-9);
    assert!((c.out_db(-100.0) + 57.5).abs() < 1e-9);
}

#[test]
fn dynamics_processing_infinite_expander_stays_closed_on_silence() {
    use dynproc::{COMPRESSOR as C, EXPANDER as E, INFINITE, NEUTRAL as N};
    let c = Curve::from_params(&dp(3, &[-10.0, -38.8, -93.9], &[(N, 1.0), (E, 3.0), (C, 15.31), (E, INFINITE)]));
    assert_eq!(c.gain_db(FLOOR_DB), FLOOR_DB);
    assert_eq!(c.gain_db(-95.0), FLOOR_DB);
    // Neutral default remains unity on silence.
    let flat = Curve::from_params(&dp(1, &[-20.0], &[(N, 1.0), (N, 1.0)]));
    assert_eq!(flat.gain_db(FLOOR_DB), 0.0);
}
