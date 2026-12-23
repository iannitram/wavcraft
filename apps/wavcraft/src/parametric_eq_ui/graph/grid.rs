//! Gridlines, axis labels, and combined biquad frequency-response curve rendering.

use egui::{Align2, FontId, Painter, Rect, Shape, Stroke, StrokeKind, pos2};
use wavcraft_core::effects::{parametric_eq_response_db, peq};

use super::coords::{db_to_y, hz_to_x};
use crate::parametric_eq_ui::{MAX_HZ, MIN_HZ};
use crate::theme;

/// Paint the plot background, border, horizontal dB gridlines, and vertical log-frequency gridlines.
pub(super) fn draw_grid_and_axes(p: &Painter, plot: Rect, max_db: f64) {
    let pal = theme::pal();
    p.rect_filled(plot, 0.0, pal.background);
    p.rect_stroke(plot, 0.0, Stroke::new(1.0, pal.divider), StrokeKind::Inside);

    // Horizontal dB gridlines and right-hand dB ruler labels.
    let db_ticks: &[f64] = if max_db > 20.0 { &[48.0, 32.0, 16.0, 0.0, -16.0, -32.0, -48.0] } else { &[15.0, 10.0, 5.0, 0.0, -5.0, -10.0, -15.0] };
    let minor_step = if max_db > 20.0 { 8.0 } else { 2.5 };
    let mut g = -max_db;
    while g <= max_db + 0.01 {
        let y = db_to_y(g, max_db, plot);
        let major = db_ticks.iter().any(|t| (*t - g).abs() < 0.01);
        let col = if g.abs() < 0.01 {
            pal.divider
        } else if major {
            pal.hairline
        } else {
            theme::with_alpha(pal.hairline, 90)
        };
        p.line_segment([pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.0, col));
        g += minor_step;
    }
    // Under the ruler, beside the frequency labels: at the top it lay over the top tick's number.
    let unit_at = pos2(plot.right() + 12.0, plot.bottom() + theme::metrics().space_6);
    p.text(unit_at, Align2::LEFT_TOP, "dB", FontId::proportional(theme::metrics().text_9_5), pal.text_dim);
    for &t in db_ticks {
        let y = db_to_y(t, max_db, plot);
        p.line_segment([pos2(plot.right(), y), pos2(plot.right() + 4.0, y)], Stroke::new(1.0, pal.divider));
        // The plot's top is the drawing's top too: a number centred there would lose its upper half.
        let align = if y - plot.top() < 1.0 { Align2::LEFT_TOP } else { Align2::LEFT_CENTER };
        p.text(pos2(plot.right() + 7.0, y), align, format!("{t:.0}"), FontId::monospace(theme::metrics().text_9_5), pal.text_dim);
    }

    // Vertical log-frequency gridlines and bottom Hz axis labels.
    let freq_lines: &[(f64, Option<&str>)] = &[
        (20.0, Some("Hz")),
        (30.0, Some("30")),
        (40.0, Some("40")),
        (50.0, Some("50")),
        (60.0, Some("60")),
        (70.0, Some("70")),
        (80.0, Some("80")),
        (90.0, None),
        (100.0, Some("100")),
        (200.0, Some("200")),
        (300.0, Some("300")),
        (400.0, Some("400")),
        (500.0, Some("500")),
        (600.0, None),
        (700.0, Some("700")),
        (800.0, None),
        (900.0, None),
        (1000.0, Some("1k")),
        (2000.0, Some("2k")),
        (3000.0, Some("3k")),
        (4000.0, Some("4k")),
        (5000.0, Some("5k")),
        (6000.0, Some("6k")),
        (7000.0, Some("7k")),
        (8000.0, Some("8k")),
        (9000.0, None),
        (10000.0, Some("10k")),
        (20000.0, Some("20k")),
    ];
    for &(hz, label) in freq_lines {
        let x = hz_to_x(hz, plot);
        let decade = matches!(hz as u32, 100 | 1000 | 10000);
        let col = if decade { pal.divider } else { pal.hairline };
        p.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, col));
        if let Some(txt) = label {
            p.line_segment([pos2(x, plot.bottom()), pos2(x, plot.bottom() + 4.0)], Stroke::new(1.0, pal.divider));
            let text_col = if decade { pal.text } else { pal.text_dim };
            // The first label starts at the plot's edge, so it is not cut off.
            let align = if hz <= MIN_HZ { Align2::LEFT_TOP } else { Align2::CENTER_TOP };
            p.text(pos2(x, plot.bottom() + 6.0), align, txt, FontId::monospace(theme::metrics().text_9), text_col);
        }
    }
}

/// Paint the combined exact biquad frequency-response curve and translucent fill under the curve.
pub(super) fn draw_response_curve(plot_p: &Painter, plot: Rect, values: &[f64], max_db: f64) {
    let pal = theme::pal();
    let power_on = values[peq::POWER] >= 0.5;
    let curve_col = if power_on { pal.accent } else { pal.text_faint };
    let samples = 240usize;
    let mut curve_pts = Vec::with_capacity(samples + 1);
    let zero_y = db_to_y(0.0, max_db, plot);
    for i in 0..=samples {
        let t = i as f64 / samples as f64;
        let hz = MIN_HZ * (MAX_HZ / MIN_HZ).powf(t);
        let db = parametric_eq_response_db(values, hz, 48_000.0);
        let x = plot.left() + t as f32 * plot.width();
        let y = db_to_y(db, max_db, plot);
        curve_pts.push(pos2(x, y));
    }
    if power_on {
        let fill_col = theme::with_alpha(pal.accent, 36);
        for w in curve_pts.windows(2) {
            let quad = vec![pos2(w[0].x, zero_y), w[0], w[1], pos2(w[1].x, zero_y)];
            plot_p.add(Shape::convex_polygon(quad, fill_col, Stroke::NONE));
        }
    }
    plot_p.add(Shape::line(curve_pts, Stroke::new(2.0, curve_col)));
}
