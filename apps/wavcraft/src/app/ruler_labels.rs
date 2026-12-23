//! Which ruler labels are left out: a tick's time that a marker's name would print over, and
//! the mirrored amplitude marks that would print over each other at the centre line.

use egui::{Painter, Rangef, Rect};
use wavcraft_core::Markers;
use wavcraft_core::view::Viewport;

use crate::theme;

/// How far right of its flag a marker's name starts.
pub(super) const MARKER_NAME_DX: f32 = 10.0;

/// The stretches of the ruler that marker flags and names take, for the markers in view.
pub(super) fn marker_name_spans(painter: &Painter, rect: Rect, view: &Viewport, markers: &Markers) -> Vec<Rangef> {
    let font = egui::FontId::proportional(theme::metrics().text_10);
    markers
        .iter()
        .filter(|m| !m.name.is_empty())
        .filter_map(|m| {
            let x = rect.left() + view.x_of(m.start as f64);
            if x > rect.right() || x < rect.left() - rect.width() {
                return None;
            }
            let width = painter.layout_no_wrap(m.name.clone(), font.clone(), theme::pal().marker).size().x;
            Some(Rangef::new(x, x + MARKER_NAME_DX + width))
        })
        .collect()
}

/// Whether text running over `label` would meet any of `spans`.
pub(super) fn meets(spans: &[Rangef], label: Rangef) -> bool {
    spans.iter().any(|s| s.min < label.max && label.min < s.max)
}

/// Whether the amplitude mark `offset` points from the centre line has room for its number. The
/// marks above and below are `2 * offset` apart; the centre's own number, when there is one,
/// needs a whole `height`.
pub(super) fn amp_label_fits(amp: f32, offset: f32, height: f32, centre_labelled: bool) -> bool {
    amp == 0.0 || offset >= if centre_labelled { height } else { height * 0.5 }
}
