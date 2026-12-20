use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, pos2, vec2};
use wavcraft_core::analysis::freq::{FLOOR_DB, FftWindow, Spectrum};

use crate::theme;

const TOP_DB: f32 = 0.0;
const BOTTOM_DB: f32 = -120.0;
/// The lowest frequency on the log axis.
const LOG_LOW_HZ: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Lines,
    Area,
    Bars,
}

impl Style {
    /// Returns the user-facing label for this spectrum plot style.
    pub(super) fn name(self) -> &'static str {
        match self {
            Style::Lines => "Lines",
            Style::Area => "Area",
            Style::Bars => "Bars",
        }
    }
}

/// View settings needed to paint the spectrum canvas and hover readout.
pub(super) struct PlotView {
    pub(super) log: bool,
    pub(super) style: Style,
    pub(super) window: FftWindow,
    pub(super) is_scan: bool,
}

/// Allocates and paints the spectrum canvas, grid, held overlays, active curves, and pointer readout.
pub(super) fn draw_plot(ui: &mut egui::Ui, shown: Option<&Spectrum>, holds: &[Spectrum], view: PlotView) {
    let hold_count = holds.len();
    let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::hover());
    let rect = response.rect;
    painter.rect_filled(rect, 0.0, theme::pal().background);
    let m = theme::metrics();
    let Some(sp) = shown else {
        painter.text(rect.center(), Align2::CENTER_CENTER, "Select a channel to analyse", FontId::proportional(m.text_14), theme::pal().canvas_text);
        return;
    };
    let plot = Rect::from_min_max(pos2(rect.left() + 38.0, rect.top() + 6.0), pos2(rect.right() - 8.0, rect.bottom() - 18.0));
    if plot.width() < 20.0 || plot.height() < 20.0 {
        return;
    }
    let axis = Axis { plot, log: view.log, nyquist: sp.sample_rate as f32 / 2.0 };
    draw_grid(&painter, &axis);
    for h in holds {
        for row in &h.channels {
            // A mid grey that shows on both grounds (white at low alpha vanished on the light one).
            draw_curve(&painter, &axis, row, h.bin_hz(), Style::Lines, theme::pal().divider);
        }
    }
    for (i, row) in sp.channels.iter().enumerate() {
        draw_curve(&painter, &axis, row, sp.bin_hz(), view.style, theme::CHANNEL[sp.channel_ids[i] % theme::CHANNEL.len()]);
    }
    if sp.channels.len() > 1 {
        draw_curve(&painter, &axis, &sp.mean, sp.bin_hz(), Style::Lines, theme::pal().text);
    }

    // The readout under the pointer.
    let mut readout = if view.is_scan { "Scan".to_string() } else { "Cursor".to_string() };
    readout.push_str(&format!(" · FFT {} · {} · {hold_count} held", sp.fft_size, view.window.name()));
    if let Some(p) = response.hover_pos().filter(|p| plot.contains(*p)) {
        let hz = axis.hz_at(p.x);
        painter.line_segment([pos2(p.x, plot.top()), pos2(p.x, plot.bottom())], Stroke::new(1.0, theme::pal().divider));
        readout = format!("{hz:.1} Hz");
        for (i, row) in sp.channels.iter().enumerate() {
            let db = Spectrum::level_at(row, sp.bin_hz(), hz);
            readout.push_str(&format!("   ch {}: {db:.1} dB", sp.channel_ids[i] + 1));
        }
        if sp.channels.len() > 1 {
            readout.push_str(&format!("   mean: {:.1} dB", Spectrum::level_at(&sp.mean, sp.bin_hz(), hz)));
        }
    }
    painter.text(
        pos2(plot.left() + 4.0, rect.bottom() - 2.0),
        Align2::LEFT_BOTTOM,
        readout,
        FontId::monospace(m.text_small),
        theme::pal().canvas_text,
    );
}

/// Frequency and level to screen position.
pub(super) struct Axis {
    pub(super) plot: Rect,
    pub(super) log: bool,
    pub(super) nyquist: f32,
}

impl Axis {
    /// Returns the lower frequency bound of the plot (20 Hz on the log axis to avoid ln(0), 0 Hz on the linear axis).
    fn low(&self) -> f32 {
        if self.log { LOG_LOW_HZ } else { 0.0 }
    }

    /// Maps a frequency in Hz to a horizontal pixel coordinate using either the logarithmic or linear axis scale.
    pub(super) fn x_of(&self, hz: f32) -> f32 {
        let (lo, hi) = (self.low(), self.nyquist.max(lo_plus(self.low())));
        let t = if self.log { (hz.max(lo) / lo).ln() / (hi / lo).ln() } else { (hz - lo) / (hi - lo) };
        self.plot.left() + t.clamp(0.0, 1.0) * self.plot.width()
    }

    /// Inverse of `x_of`: maps a horizontal pixel coordinate back to its frequency in Hz.
    pub(super) fn hz_at(&self, x: f32) -> f32 {
        let (lo, hi) = (self.low(), self.nyquist.max(lo_plus(self.low())));
        let t = ((x - self.plot.left()) / self.plot.width()).clamp(0.0, 1.0);
        if self.log { lo * (hi / lo).powf(t) } else { lo + t * (hi - lo) }
    }

    /// Maps a level in dB (clamped to `BOTTOM_DB..=TOP_DB`) to a vertical pixel coordinate from top to bottom.
    pub(super) fn y_of(&self, db: f32) -> f32 {
        let t = (db.clamp(BOTTOM_DB, TOP_DB) - TOP_DB) / (BOTTOM_DB - TOP_DB);
        self.plot.top() + t * self.plot.height()
    }
}

/// Guarantees a strictly positive upper bound (`lo + 1.0`) so axis normalization never divides by zero.
fn lo_plus(lo: f32) -> f32 {
    lo + 1.0
}

/// Draws horizontal dB gridlines, vertical frequency gridlines, and their axis tick labels.
fn draw_grid(painter: &egui::Painter, axis: &Axis) {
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
pub(super) fn nice_step(min: f32) -> f32 {
    let p = 10f32.powf(min.max(1.0).log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * p).find(|&s| s >= min).unwrap_or(10.0 * p)
}

/// The level at each pixel column of the plot: the loudest bin that column covers, or, where a
/// bin covers several columns, the line between its neighbours.
pub(super) fn column_levels(row: &[f32], bin_hz: f32, axis: &Axis) -> Vec<f32> {
    let cols = axis.plot.width().floor().max(1.0) as usize;
    (0..cols)
        .map(|c| {
            let (a, b) = (axis.hz_at(axis.plot.left() + c as f32), axis.hz_at(axis.plot.left() + c as f32 + 1.0));
            let (fa, fb) = (a / bin_hz, b / bin_hz);
            let (i0, i1) = (fa.ceil() as usize, (fb.floor() as usize).min(row.len().saturating_sub(1)));
            // Take the peak bin when multiple FFT bins fall inside one pixel column; interpolate otherwise.
            if i0 <= i1 && i0 < row.len() {
                row[i0..=i1].iter().cloned().fold(FLOOR_DB, f32::max)
            } else {
                Spectrum::level_at(row, bin_hz, (a + b) * 0.5)
            }
        })
        .collect()
}

/// Renders a single channel spectrum across the clipped plot rect in Lines, Area, or 3-pixel-wide Bars style.
fn draw_curve(painter: &egui::Painter, axis: &Axis, row: &[f32], bin_hz: f32, style: Style, color: Color32) {
    let levels = column_levels(row, bin_hz, axis);
    let x = |c: usize| axis.plot.left() + c as f32 + 0.5;
    let painter = painter.with_clip_rect(axis.plot);
    match style {
        Style::Lines => {
            let pts: Vec<Pos2> = levels.iter().enumerate().map(|(c, &db)| pos2(x(c), axis.y_of(db))).collect();
            painter.add(Shape::line(pts, Stroke::new(1.2, color)));
        }
        Style::Area => {
            let fill = color.gamma_multiply(0.35);
            for (c, &db) in levels.iter().enumerate() {
                painter.line_segment([pos2(x(c), axis.y_of(db)), pos2(x(c), axis.plot.bottom())], Stroke::new(1.0, fill));
            }
            let pts: Vec<Pos2> = levels.iter().enumerate().map(|(c, &db)| pos2(x(c), axis.y_of(db))).collect();
            painter.add(Shape::line(pts, Stroke::new(1.0, color)));
        }
        Style::Bars => {
            let mut c = 0;
            while c < levels.len() {
                let end = (c + 3).min(levels.len());
                let db = levels[c..end].iter().cloned().fold(FLOOR_DB, f32::max);
                let r = Rect::from_min_max(
                    pos2(axis.plot.left() + c as f32, axis.y_of(db)),
                    pos2(axis.plot.left() + end as f32 - 1.0, axis.plot.bottom()),
                );
                painter.rect_filled(r.expand2(vec2(0.0, 0.0)), 0.0, color.gamma_multiply(0.8));
                c += 4;
            }
        }
    }
}
