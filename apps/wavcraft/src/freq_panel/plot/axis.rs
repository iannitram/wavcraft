//! Frequency/dB axis coordinate mapping and gridline rendering for the spectrum plot.

use egui::{Align2, FontId, Rect, Stroke, pos2};

use crate::theme;

const TOP_DB: f32 = 0.0;
const BOTTOM_DB: f32 = -120.0;
/// The lowest frequency on the log axis.
const LOG_LOW_HZ: f32 = 20.0;

/// Frequency and level to screen position.
pub(in crate::freq_panel) struct Axis {
    pub(in crate::freq_panel) plot: Rect,
    pub(in crate::freq_panel) log: bool,
    pub(in crate::freq_panel) nyquist: f32,
}

impl Axis {
    /// Returns the lower frequency bound of the plot (20 Hz on the log axis to avoid ln(0), 0 Hz on the linear axis).
    fn low(&self) -> f32 {
        if self.log { LOG_LOW_HZ } else { 0.0 }
    }

    /// Maps a frequency in Hz to a horizontal pixel coordinate using either the logarithmic or linear axis scale.
    pub(in crate::freq_panel) fn x_of(&self, hz: f32) -> f32 {
        let (lo, hi) = (self.low(), self.nyquist.max(lo_plus(self.low())));
        let t = if self.log { (hz.max(lo) / lo).ln() / (hi / lo).ln() } else { (hz - lo) / (hi - lo) };
        self.plot.left() + t.clamp(0.0, 1.0) * self.plot.width()
    }

    /// Inverse of `x_of`: maps a horizontal pixel coordinate back to its frequency in Hz.
    pub(in crate::freq_panel) fn hz_at(&self, x: f32) -> f32 {
        let (lo, hi) = (self.low(), self.nyquist.max(lo_plus(self.low())));
        let t = ((x - self.plot.left()) / self.plot.width()).clamp(0.0, 1.0);
        if self.log { lo * (hi / lo).powf(t) } else { lo + t * (hi - lo) }
    }

    /// Maps a level in dB (clamped to `BOTTOM_DB..=TOP_DB`) to a vertical pixel coordinate from top to bottom.
    pub(in crate::freq_panel) fn y_of(&self, db: f32) -> f32 {
        let t = (db.clamp(BOTTOM_DB, TOP_DB) - TOP_DB) / (BOTTOM_DB - TOP_DB);
        self.plot.top() + t * self.plot.height()
    }
}

/// Guarantees a strictly positive upper bound (`lo + 1.0`) so axis normalization never divides by zero.
fn lo_plus(lo: f32) -> f32 {
    lo + 1.0
}

/// Draws horizontal dB gridlines, vertical frequency gridlines, and their axis tick labels.
pub(super) fn draw_grid(painter: &egui::Painter, axis: &Axis) {
    let font = FontId::monospace(theme::metrics().text_10);
    let mut db = TOP_DB;
    while db >= BOTTOM_DB {
        let y = axis.y_of(db);
        painter.line_segment([pos2(axis.plot.left(), y), pos2(axis.plot.right(), y)], Stroke::new(1.0, theme::pal().grid));
        painter.text(pos2(axis.plot.left() - 3.0, y), Align2::RIGHT_CENTER, format!("{db:.0}"), font.clone(), theme::pal().canvas_text);
        db -= 20.0;
    }
    let ticks: Vec<f32> = if axis.log {
        [20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0].to_vec()
    } else {
        let step = nice_step(axis.nyquist / 8.0);
        (0..).map(|i| i as f32 * step).take_while(|&f| f <= axis.nyquist).collect()
    };
    for hz in ticks.into_iter().filter(|&f| f <= axis.nyquist) {
        let x = axis.x_of(hz);
        painter.line_segment([pos2(x, axis.plot.top()), pos2(x, axis.plot.bottom())], Stroke::new(1.0, theme::pal().grid));
        painter.text(pos2(x, axis.plot.bottom() + 2.0), Align2::CENTER_TOP, hz_label(hz), font.clone(), theme::pal().text_dim);
    }
}

/// Formats a frequency tick label in Hz or compact `k` kilohertz notation.
fn hz_label(hz: f32) -> String {
    if hz >= 1000.0 { format!("{}k", hz / 1000.0) } else { format!("{hz}") }
}

/// 1, 2 or 5 times a power of ten, at least `min`.
pub(in crate::freq_panel) fn nice_step(min: f32) -> f32 {
    let p = 10f32.powf(min.max(1.0).log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p).find(|&s| s >= min).unwrap_or(10.0 * p)
}
