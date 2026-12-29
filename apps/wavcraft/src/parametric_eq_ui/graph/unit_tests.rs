//! Unit tests for Parametric EQ graph coordinate transforms.

use egui::{Rect, pos2, vec2};

use super::coords::{db_to_y, hz_to_x, x_to_hz, y_to_db};
use crate::parametric_eq_ui::{MAX_HZ, MIN_HZ};

/// Verify `hz_to_x` and `x_to_hz` round-trip accurately and clamp out-of-range inputs.
#[test]
fn freq_coord_round_trip_and_clamp() {
    let plot = Rect::from_min_size(pos2(10.0, 20.0), vec2(500.0, 200.0));
    assert!((hz_to_x(1.0, plot) - plot.left()).abs() < 1e-4);
    assert!((hz_to_x(50_000.0, plot) - plot.right()).abs() < 1e-4);
    for hz in [MIN_HZ, 100.0, 1_000.0, 6_324.5, MAX_HZ] {
        let round_trip = x_to_hz(hz_to_x(hz, plot), plot);
        assert!((round_trip - hz).abs() / hz < 1e-4, "expected {hz}, got {round_trip}");
    }
    assert!((x_to_hz(plot.left() - 50.0, plot) - MIN_HZ).abs() < 1e-4);
    assert!((x_to_hz(plot.right() + 50.0, plot) - MAX_HZ).abs() < 1e-4);
}

/// Verify `db_to_y` and `y_to_db` map positive dB upward, round-trip, and clamp to -48..+48 dB.
#[test]
fn db_coord_round_trip_and_clamp() {
    let plot = Rect::from_min_size(pos2(0.0, 0.0), vec2(500.0, 200.0));
    assert!((db_to_y(15.0, 15.0, plot) - plot.top()).abs() < 1e-4);
    assert!((db_to_y(-15.0, 15.0, plot) - plot.bottom()).abs() < 1e-4);
    assert!((db_to_y(0.0, 15.0, plot) - plot.center().y).abs() < 1e-4);
    for db in [-15.0, -6.5, 0.0, 7.25, 15.0] {
        let round_trip = y_to_db(db_to_y(db, 15.0, plot), 15.0, plot);
        assert!((round_trip - db).abs() < 1e-4, "expected {db}, got {round_trip}");
    }
    assert!((y_to_db(plot.top() - 10.0, 48.0, plot) - 48.0).abs() < 1e-4);
    assert!((y_to_db(plot.bottom() + 10.0, 48.0, plot) + 48.0).abs() < 1e-4);
}

/// The axis units are whole: "Hz" starts at the plot's edge and "dB" is clear of the top tick.
#[test]
fn the_axis_units_are_not_cut_off_or_printed_over() {
    let ctx = egui::Context::default();
    let plot = Rect::from_min_size(pos2(40.0, 40.0), vec2(500.0, 200.0));
    let mut shapes = Vec::new();
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| super::grid::draw_grid_and_axes(ui.painter(), plot, 15.0));
        out.textures_delta.clear();
        shapes = out.shapes;
    }
    let find = |text: &str| {
        shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.galley.rect.translate(t.pos.to_vec2())),
            _ => None,
        })
    };
    let (hz, db, top) = (find("Hz").unwrap_or(Rect::NOTHING), find("dB").unwrap_or(Rect::NOTHING), find("15").unwrap_or(Rect::NOTHING));
    assert!(hz.left() >= plot.left() - 0.5, "{hz:?}");
    assert!(top.top() >= plot.top() - 0.5, "the top number is not cut off: {top:?}");
    assert!(db.is_positive() && top.is_positive() && !db.intersects(top), "{db:?} over {top:?}");
    let (bottom, last) = (find("-15").unwrap_or(Rect::NOTHING), find("20k").unwrap_or(Rect::NOTHING));
    assert!(bottom.is_positive() && !db.intersects(bottom) && !db.intersects(last), "{db:?} over {bottom:?} or {last:?}");
}

#[test]
fn max_hz_fader_span_and_constant_width_invariants() {
    assert_eq!(MAX_HZ, 24_000.0);
    let plot = Rect::from_min_size(pos2(0.0, 0.0), vec2(576.0, 236.0));
    assert!((x_to_hz(hz_to_x(21_781.0, plot), plot) - 21_781.0).abs() < 1.0);
    for &(freq, q) in &[(20.0_f64, 0.05_f64), (1_000.0, 10_000.0), (24_000.0, 0.05), (24_000.0, 10_000.0)] {
        let width_hz = (freq / q.max(0.05)).clamp(0.01, 480_000.0);
        let q_back = (freq / width_hz.max(0.01)).clamp(0.05, 10_000.0);
        assert!((q_back - q).abs() / q < 1e-6, "freq={freq} q={q} -> width={width_hz} -> q_back={q_back}");
    }
}
