use egui::{Rect, pos2};

use super::plot::{Axis, column_levels, nice_step};

#[test]
fn the_axis_maps_both_ways() {
    let plot = Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 200.0));
    for log in [true, false] {
        let a = Axis { plot, log, nyquist: 24_000.0 };
        for hz in [100.0, 1000.0, 12_000.0] {
            assert!((a.hz_at(a.x_of(hz)) - hz).abs() < hz * 1e-3, "{hz} on {log}");
        }
        assert!(a.y_of(0.0) < a.y_of(-60.0) && a.y_of(-60.0) < a.y_of(-120.0));
    }
}

#[test]
fn nice_steps_are_round() {
    assert_eq!(nice_step(3000.0), 5000.0);
    assert_eq!(nice_step(2000.0), 2000.0);
    assert_eq!(nice_step(1.0), 1.0);
}

#[test]
fn a_column_takes_the_loudest_bin_it_covers() {
    let plot = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 100.0));
    let a = Axis { plot, log: false, nyquist: 100.0 };
    let mut row = vec![-100.0f32; 101];
    row[55] = -3.0;
    let levels = column_levels(&row, 1.0, &a);
    assert_eq!(levels.len(), 10);
    assert_eq!(levels.iter().cloned().fold(f32::MIN, f32::max), -3.0);
    assert_eq!(levels[5], -3.0);
}
