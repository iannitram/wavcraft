use super::runner::SciRun;
use super::*;

fn params(kind: f64, mode: f64, f1: f64, f2: f64, order: f64) -> Vec<f64> {
    vec![kind, mode, f1, f2, 0.0, order, 7.37, 10.0, 1.0, 0.0, 7.625]
}

#[test]
fn butterworth_lowpass_is_3db_down_at_cutoff_and_falls_at_6db_per_order() {
    let d = Design::new(&params(1.0, 0.0, 1000.0, 2000.0, 4.0), 48_000.0);
    assert!((d.response_db(1000.0, 48_000.0) + 3.01).abs() < 0.05);
    assert!(d.response_db(100.0, 48_000.0).abs() < 0.01);
    assert!(d.response_db(8000.0, 48_000.0) < -70.0);
}

#[test]
fn bessel_is_3db_down_at_cutoff() {
    let d = Design::new(&params(0.0, 0.0, 1000.0, 2000.0, 3.0), 48_000.0);
    assert!((d.response_db(1000.0, 48_000.0) + 3.01).abs() < 0.2, "{}", d.response_db(1000.0, 48_000.0));
    let d = Design::new(&params(0.0, 1.0, 1000.0, 2000.0, 5.0), 48_000.0);
    assert!((d.response_db(1000.0, 48_000.0) + 3.01).abs() < 0.3);
}

#[test]
fn band_modes_pass_and_stop_where_they_should() {
    let bp = Design::new(&params(1.0, 2.0, 500.0, 1500.0, 8.0), 48_000.0);
    assert!(bp.response_db(866.0, 48_000.0).abs() < 0.1);
    assert!(bp.response_db(100.0, 48_000.0) < -40.0);
    let bs = Design::new(&params(2.0, 3.0, 950.0, 1050.0, 12.0), 48_000.0);
    assert!(bs.response_db(999.0, 48_000.0) < -20.0);
    assert!(bs.response_db(100.0, 48_000.0).abs() < 1.1);
}

#[test]
fn transition_bandwidth_picks_the_order_audition_shows() {
    // "Notch around 1kHz by 6dB": Chebychev BandStop 950-1050 Hz, 10 Hz transition, 6 dB
    // stop, 0.01 dB ripple: Audition's greyed Order reads 12 (six per skirt).
    let mut p = params(2.0, 3.0, 950.0, 1050.0, 3.0);
    p[BY_TRANSITION] = 1.0;
    p[TRANSITION] = 10.0;
    p[HIGH_WIDTH] = 80.0;
    p[STOP_ATTN] = 6.0;
    p[PASS_RIPPLE] = 0.01;
    let d = Design::new(&p, 48_000.0);
    assert_eq!(2 * d.order(), 12);
    // Tightening High width below Transition Bandwidth makes the upper skirt decide instead.
    p[HIGH_WIDTH] = 2.0;
    let steeper = Design::new(&p, 48_000.0);
    assert!(steeper.order() > d.order());
}

#[test]
fn high_order_designs_stay_stable_and_finite() {
    let x: Vec<f32> = (0..4096).map(|n| (0.25 * (n as f64 * 0.13).sin()) as f32).collect();
    let mut y = vec![0.0f32; x.len()];
    for (kind, order) in [(0.0, 25.0), (1.0, 40.0), (2.0, 40.0), (3.0, 40.0)] {
        for mode in [0.0, 1.0, 2.0, 3.0] {
            let p = params(kind, mode, 400.0, 2000.0, order);
            let mut run = SciRun::new(&p, 1, 48_000);
            run.run(&[&x], &mut [&mut y]);
            assert!(y.iter().all(|v| v.is_finite()), "kind={kind} mode={mode} order={order}");
        }
    }
}
