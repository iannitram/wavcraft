//! Frequency Analysis spectrum plot canvas, coordinate axes, grid, and curve rendering.

mod axis;
mod curve;

use egui::{Align2, FontId, Rect, Sense, Stroke, pos2};
use wavcraft_core::analysis::freq::{FftWindow, Spectrum};

use crate::theme;

pub(super) use axis::Axis;
#[cfg(test)]
pub(super) use axis::nice_step;
#[cfg(test)]
pub(super) use curve::column_levels;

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
    axis::draw_grid(&painter, &axis);
    for h in holds {
        for row in &h.channels {
            // A mid grey that shows on both grounds (white at low alpha vanished on the light one).
            curve::draw_curve(&painter, &axis, row, h.bin_hz(), Style::Lines, theme::pal().divider);
        }
    }
    for (i, row) in sp.channels.iter().enumerate() {
        curve::draw_curve(&painter, &axis, row, sp.bin_hz(), view.style, theme::CHANNEL[sp.channel_ids[i] % theme::CHANNEL.len()]);
    }
    if sp.channels.len() > 1 {
        curve::draw_curve(&painter, &axis, &sp.mean, sp.bin_hz(), Style::Lines, theme::pal().text);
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
