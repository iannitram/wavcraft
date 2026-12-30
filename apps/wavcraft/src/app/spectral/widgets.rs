//! Spectral pane divider, frequency-ruler drag state, axis setter, and ruler drawing.

use crate::theme;
use egui::{CursorIcon, Pos2, Rect, Sense, Stroke, pos2, vec2};
use wavcraft_core::freq_axis::FreqAxis;
use wavcraft_core::settings::{MAX_SPEC_SPLIT_PCT, MIN_SPEC_SPLIT_PCT};
use wavcraft_core::spectrogram::SpectrogramParams;

use super::super::SpectrumCache;

/// Where the divider is and how to draw it (after the lanes, so it shows over their edges).
pub struct Divider {
    pub y: f32,
    lit: bool,
    /// The person moved the divider or toggled the display: the options want saving.
    pub changed: bool,
}

impl Divider {
    #[allow(dead_code)]
    /// Paint the spectral divider bar across `body`.
    pub fn draw(&self, painter: &egui::Painter, body: Rect, show_waveform: bool) {
        if show_waveform {
            let (width, color) = if self.lit { (3.0, theme::pal().text_dim) } else { (1.0, theme::pal().divider) };
            painter.line_segment([pos2(body.left(), self.y), pos2(body.right(), self.y)], Stroke::new(width, color));
        }
    }
}

/// The divider between the waveform and the spectral display, over `body`: drag it to move it,
/// double-click it to hide or show the spectral display. With the spectral display hidden there
/// is a thin handle along the bottom edge to bring it back. `y` is the top of `body` when the
/// waveform is hidden (nothing to divide).
pub fn divider(ui: &mut egui::Ui, body: Rect, show_waveform: bool, show_spectrum: &mut bool, split_pct: &mut u32) -> Divider {
    let mut out = Divider { y: body.top(), lit: false, changed: false };
    if !show_waveform {
        return out;
    }
    let handle_h = theme::metrics().spectral_divider_height;
    out.y = if *show_spectrum { body.top() + body.height() * *split_pct as f32 / 100.0 } else { body.bottom() - handle_h * 0.5 };
    let handle = Rect::from_center_size(pos2(body.center().x, out.y), vec2(body.width(), handle_h));
    let response = ui.interact(handle, ui.id().with("spectral-divider"), Sense::click_and_drag());
    let response =
        response.on_hover_cursor(CursorIcon::ResizeVertical).on_hover_text("Drag to resize. Double-click to hide or show the spectral display.");
    out.lit = response.hovered() || response.dragged();
    if response.double_clicked() {
        *show_spectrum = !*show_spectrum;
        out.changed = true;
    } else if *show_spectrum
        && response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
        && body.height() > 1.0
    {
        let pct = ((pos.y - body.top()) / body.height() * 100.0).round().clamp(MIN_SPEC_SPLIT_PCT as f32, MAX_SPEC_SPLIT_PCT as f32) as u32;
        out.changed = pct != *split_pct;
        *split_pct = pct;
    }
    out
}

/// A drag that started on the frequency ruler: left button scrolls the band, right button zooms it.
#[derive(Clone, Copy)]
pub(in crate::app) struct FreqDrag {
    pub origin: Pos2,
    /// The band when the drag started; the drag is applied to it, so it never drifts.
    pub axis: FreqAxis,
    pub zoom: bool,
    /// Where in the lane (0 bottom, 1 top) the drag began: the frequency kept in place when zooming.
    pub anchor_t: f32,
    /// Height of the lane it began in.
    pub lane_height: f32,
}

/// Show `axis` (made usable for `rate`) in `params`; a picture drawn on the other scale is dropped.
pub(in crate::app) fn set_axis(params: &mut SpectrogramParams, spectrum: &mut Option<SpectrumCache>, axis: FreqAxis, rate: u32) {
    let axis = axis.clamped(rate);
    if axis.log != params.log_freq || axis.partial != params.partial_log {
        *spectrum = None;
    }
    axis.apply_to(params);
}

/// The frequency ruler for one lane: a darkened strip with a tick and a Hz or kHz label at each mark.
pub(in crate::app) fn draw_freq_ruler(painter: &egui::Painter, lane: Rect, axis: &FreqAxis) {
    let painter = painter.with_clip_rect(lane);
    painter.rect_filled(lane, 0.0, theme::with_alpha(theme::pal().black, 170));
    // The ruler sits right of the spectral display (as in Audition), so the ticks face left.
    painter.line_segment([pos2(lane.left(), lane.top()), pos2(lane.left(), lane.bottom())], Stroke::new(1.0, theme::pal().divider));
    // A lane under 12 px has no room for a label (and clamping into it would panic: min > max).
    if lane.height() < 12.0 {
        return;
    }
    for tick in axis.ticks(lane.height(), 26.0) {
        let y = lane.bottom() - tick.t * lane.height();
        painter.line_segment([pos2(lane.left(), y), pos2(lane.left() + 5.0, y)], Stroke::new(1.0, theme::pal().text_dim));
        // Keep the label inside the lane at the very top and bottom. The strip is black in both sets, so the label is white in both.
        let label_y = y.clamp(lane.top() + 6.0, lane.bottom() - 6.0);
        painter.text(
            pos2(lane.right() - 3.0, label_y),
            egui::Align2::RIGHT_CENTER,
            tick.label,
            egui::FontId::monospace(theme::metrics().text_10),
            theme::pal().white,
        );
    }
}
