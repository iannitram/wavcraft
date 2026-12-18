use super::sliders::{frac, unfrac};
use super::tick_text;

#[test]
fn slider_positions_round_trip_on_both_scales() {
    let r = -80.0..=40.0;
    for v in [-80.0, -12.5, 0.0, 40.0] {
        assert!((unfrac(frac(v, &r, false), &r, false) - v).abs() < 1e-3, "{v}");
    }
    let hz = 20.0..=20_000.0;
    for v in [20.0, 440.0, 5000.0, 20_000.0] {
        assert!((unfrac(frac(v, &hz, true), &hz, true) - v).abs() / v < 1e-3, "{v}");
    }
    assert_eq!((frac(-100.0, &r, false), frac(100.0, &r, false)), (0.0, 1.0), "outside the range sits at an end");
}

#[test]
fn ticks_read_like_auditions() {
    assert_eq!([tick_text(1000.0), tick_text(16000.0), tick_text(-20.0), tick_text(0.5), tick_text(125.0)], ["1k", "16k", "-20", "0.5", "125"]);
}
