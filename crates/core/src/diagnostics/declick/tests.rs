use super::detect::window_scale;
use super::params::{AutoParams, ORDER, Params, SCALE_FLOOR};
use super::repair::{levinson, solve};

#[test]
fn params_parse_and_validate() {
    let v = Params::parse("sensitivity=75% max_width_ms=2.5ms").unwrap();
    assert_eq!(v, vec![75.0, 2.5]);
    assert_eq!(Params::from_list(&v), Params { sensitivity: 75.0, max_width_ms: 2.5 });
    assert_eq!(Params::from_list(&[]), Params::default());
    assert!(Params::parse("sensitivity=0").is_err());
    assert!(Params::parse("max_width_ms=10").is_err());
    assert!(Params::parse("unknown=1").is_err());
    assert!(Params::parse("badtoken").is_err());
}

#[test]
fn auto_params_parse_and_map() {
    let v = AutoParams::parse("threshold=40% complexity=60").unwrap();
    assert_eq!(v, vec![40.0, 60.0]);
    let auto = AutoParams::from_list(&v);
    assert_eq!(auto.to_params(), Params { sensitivity: 40.0, max_width_ms: 3.0 });
    assert!(AutoParams::parse("complexity=1").is_err());
    assert!(AutoParams::parse("threshold=101").is_err());
}

#[test]
fn window_scale_respects_floor_and_median() {
    let mut scratch = Vec::new();
    let silent = [0.0f32; 16];
    assert_eq!(window_scale(&silent, &mut scratch), SCALE_FLOOR);

    let vals = [0.01f32, -0.02, 0.03, 0.04, 10.0];
    let scale = window_scale(&vals, &mut scratch);
    let expected = 0.03_f64 / 0.6745;
    assert!((scale - expected).abs() < 1e-6, "got {scale}, expected {expected}");
}

#[test]
fn levinson_recovers_first_order_ar() {
    let mut ac = [0.0f64; ORDER + 1];
    let phi = 0.5_f64;
    for (lag, slot) in ac.iter_mut().enumerate() {
        *slot = phi.powi(lag as i32);
    }
    let coef = levinson(&ac).unwrap();
    assert!((coef[0] - phi).abs() < 1e-9);
    for &c in &coef[1..] {
        assert!(c.abs() < 1e-9);
    }
}

#[test]
fn solve_linear_system_and_singular_matrix() {
    let m = vec![2.0, 1.0, 1.0, 3.0];
    let b = vec![5.0, 5.0];
    let x = solve(m, b, 2).unwrap();
    assert!((x[0] - 2.0).abs() < 1e-12);
    assert!((x[1] - 1.0).abs() < 1e-12);

    let singular = vec![1.0, 2.0, 2.0, 4.0];
    assert!(solve(singular, vec![3.0, 6.0], 2).is_none());
}
