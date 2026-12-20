//! Logarithmic frequency axis and coordinate mapping (20 Hz to 20 kHz) for EQ plots.

use egui::{Align2, FontId, Rect, Stroke, StrokeKind, pos2};

use super::sliders::tick_text;
use crate::theme;

/// A frequency axis on a log scale from 20 Hz to 20 kHz across `plot`, as Audition draws under
/// its EQ graphs, with grid lines in the plot.
pub fn freq_grid(painter: &egui::Painter, plot: Rect) {
    let pal = theme::pal();
    let font = FontId::proportional(theme::metrics().text_9);
    let x_at = |hz: f64| plot.left() + plot.width() * ((hz / 20.0).log10() / 3.0) as f32;
    for decade in [10.0_f64, 100.0, 1000.0, 10_000.0] {
        for m in 1..10 {
            let hz = decade * f64::from(m);
            if !(20.0..=20_000.0).contains(&hz) {
                continue;
            }
            let x = x_at(hz);
            let strong = m == 1;
            painter.line_segment([pos2(x, plot.top()), pos2(x, plot.bottom())], Stroke::new(1.0, if strong { pal.divider } else { pal.grid }));
            if strong || matches!(m, 2 | 5) {
                painter.text(pos2(x, plot.bottom() + 2.0), Align2::CENTER_TOP, tick_text(hz), font.clone(), pal.text_dim);
            }
        }
    }
    painter.rect_stroke(plot, 0.0, Stroke::new(1.0, pal.hairline), StrokeKind::Inside);
}

/// The x of `hz` across `plot` (log, 20 Hz to 20 kHz), and back.
pub fn hz_x(hz: f64, plot: Rect) -> f32 {
    plot.left() + plot.width() * ((hz.max(20.0) / 20.0).log10() / 3.0).clamp(0.0, 1.0) as f32
}

pub fn x_hz(x: f32, plot: Rect) -> f64 {
    20.0 * 10f64.powf(3.0 * f64::from(((x - plot.left()) / plot.width().max(1.0)).clamp(0.0, 1.0)))
}
