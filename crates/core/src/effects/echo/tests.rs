//! Unit tests for Echo parameters, feedback EQ response, delay lines, bounce, and soft limiting.

use super::processor::{EchoRun, limit_loop};
use super::{BOUNCE, EQ, Echo, LEFT_MS, echo_eq, echo_eq_db};
use crate::effects::{Effect, EffectStream};

#[test]
fn flat_eq_produces_no_sections_and_zero_db() {
    let params = vec![0.0; 16];
    assert!(echo_eq(&params, 48_000.0).is_empty());
    assert_eq!(echo_eq_db(&params, 1_000.0, 48_000.0), 0.0);
    let mut boosted = params;
    boosted[EQ + 2] = 6.0;
    assert_eq!(echo_eq(&boosted, 48_000.0).len(), 1);
    assert!(echo_eq_db(&boosted, 344.0, 48_000.0) > 5.0);
}

#[test]
fn stream_rejects_wrong_parameter_count() {
    let short = vec![0.0; 4];
    assert!(matches!(Echo.stream(&short, 2, 48_000), Ok(None)));
    assert!(Echo.process(&[], 0, &[], &mut []).is_err());
}

#[test]
fn limit_loop_is_identity_below_knee_and_bounded_above() {
    assert_eq!(limit_loop(0.0), 0.0);
    assert_eq!(limit_loop(2.0), 2.0);
    assert_eq!(limit_loop(-2.0), -2.0);
    assert_eq!(limit_loop(f32::NAN), 0.0);
    assert_eq!(limit_loop(f32::INFINITY), 0.0);
    let high = limit_loop(100.0);
    assert!(high > 2.0 && high < 4.0001);
}

#[test]
fn echo_run_delays_impulse_and_resets_cleanly() {
    let mut params = vec![0.0; 16];
    params[LEFT_MS] = 5.0;
    params[LEFT_MS + 1] = 50.0;
    params[LEFT_MS + 2] = 100.0;
    params[BOUNCE] = 0.0;
    let mut run = EchoRun::new(&params, &[0], 1_000);
    let mut input = vec![0.0f32; 16];
    input[0] = 1.0;
    let mut output = vec![0.0f32; 16];
    run.process_block(&[&input], &mut [&mut output]);
    assert_eq!(output[0], 1.0);
    assert!((output[5] - 0.5).abs() < 1e-6);
    assert!((output[10] - 0.25).abs() < 1e-6);
    run.reset();
    let zeros = vec![0.0f32; 16];
    let mut after_reset = vec![0.0f32; 16];
    run.process_block(&[&zeros], &mut [&mut after_reset]);
    assert!(after_reset.iter().all(|&s| s == 0.0));
}
