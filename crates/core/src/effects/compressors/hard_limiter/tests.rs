use super::engine::LimiterCore;
use crate::effects::compressors::common::{Latent, from_db};

#[test]
fn hard_limiter_holds_the_ceiling_with_lookahead() {
    let p = [0.0, -6.0, 10.0, 7.0, 100.0, 1.0];
    let mut core = LimiterCore::new(&p, 1, 48_000);
    let x: Vec<f32> = (0..9600).map(|n| (0.8 * (n as f64 * 0.05).sin()) as f32).collect();
    let mut y = vec![0.0f32; x.len()];
    core.run(&[&x], &mut [&mut y]);
    let ceiling = from_db(-6.0) as f32;
    assert!(y.iter().all(|v| v.abs() <= ceiling + 1e-6));
    assert!(y.iter().fold(0.0f32, |m, v| m.max(v.abs())) > 0.9 * ceiling);
}
