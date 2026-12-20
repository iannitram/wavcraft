use super::panel::{bar_x, rms_bar_rect};
use egui::{Rect, pos2, vec2};

#[test]
fn the_bar_uses_the_core_scale() {
    let lane = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 20.0));
    let close = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(close(bar_x(lane, -30.0), 300.0));
    assert!(close(bar_x(lane, -18.0), 420.0));
    assert!(close(bar_x(lane, -6.0), 540.0));
    assert!(close(bar_x(lane, -60.0), 0.0));
    assert!(close(bar_x(lane, 0.0), 600.0));
}

#[test]
fn the_rms_bar_sits_inside_the_peak_bar() {
    let lane = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 20.0));
    let bar = rms_bar_rect(lane, -30.0).expect("rms -30 dB gives a bar");
    assert!((bar.left() - 0.0).abs() < 0.01, "{bar:?}");
    assert!((bar.right() - 300.0).abs() < 0.01, "{bar:?}");
    assert!(bar.height() > 0.0 && bar.height() < 20.0, "inner bar height must be under 20: {bar:?}");
    assert!(bar.top() > lane.top() && bar.bottom() < lane.bottom(), "inner bar must sit inside lane: {bar:?}");
    assert!(rms_bar_rect(lane, -60.0).is_none(), "rms at floor gives no bar");
    assert!(rms_bar_rect(lane, f32::NEG_INFINITY).is_none());
    assert!(rms_bar_rect(lane, f32::NAN).is_none());
}
