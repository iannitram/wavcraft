//! Fade handle and marker painters.

use crate::app::*;

/// The Fade In and Fade Out handles: small squares at the waveform's top corners of `range`, the
/// one being dragged lit, and while dragging a line along the top edge for the fade's length.
pub(in crate::app) fn draw_fade_handles(
    painter: &egui::Painter,
    area: Rect,
    view: &Viewport,
    range: Range<usize>,
    active: Option<wavcraft_core::fade_handles::FadeHandle>,
    preview: Option<&wavcraft_core::fade_handles::FadeGesture>,
) {
    use wavcraft_core::fade_handles::{FadeHandle, HANDLE_HIT_PX};
    let painter = painter.with_clip_rect(area);
    let x_in = view.x_of(range.start as f64);
    let x_out = view.x_of(range.end as f64);
    if !x_in.is_finite() || !x_out.is_finite() {
        return;
    }
    for (handle, x) in [(FadeHandle::In, area.left() + x_in), (FadeHandle::Out, area.left() + x_out)] {
        let colour = if active == Some(handle) { theme::pal().white } else { theme::pal().marker };
        // The square sits inside the area: its left edge at the In corner, its right edge at the Out corner.
        let rect = match handle {
            FadeHandle::In => Rect::from_min_size(pos2(x, area.top()), vec2(HANDLE_HIT_PX, HANDLE_HIT_PX)),
            FadeHandle::Out => Rect::from_min_size(pos2(x - HANDLE_HIT_PX, area.top()), vec2(HANDLE_HIT_PX, HANDLE_HIT_PX)),
        };
        painter.rect_filled(rect, 0.0, colour);
    }
    if let Some(g) = preview {
        let (from, to) = match g.handle {
            FadeHandle::In => (x_in, view.x_of(g.range.end as f64)),
            FadeHandle::Out => (x_out, view.x_of(g.range.start as f64)),
        };
        if from.is_finite() && to.is_finite() {
            let y = area.top() + 0.5;
            painter.line_segment([pos2(area.left() + from, y), pos2(area.left() + to, y)], Stroke::new(1.0, theme::pal().white));
        }
    }
}

/// The colour a marker is drawn in: its own entry of [`wavcraft_core::PALETTE`], or the theme's
/// marker colour when it has none (`color` 0). The ruler and the Episode Map both pick it this way.
pub(in crate::app) fn marker_colour(m: &wavcraft_core::Marker) -> Color32 {
    m.color.checked_sub(1).and_then(|n| wavcraft_core::PALETTE.get(usize::from(n))).map_or(theme::pal().marker, |(_, c)| theme::rgb(c[0], c[1], c[2]))
}

/// Markers on the ruler: a point is a small flag with its name, a range a band with a flag at
/// each end of the name.
pub(in crate::app) fn draw_markers(painter: &egui::Painter, rect: Rect, view: &Viewport, markers: &wavcraft_core::Markers, picked: &[u64]) {
    let painter = painter.with_clip_rect(rect);
    for m in markers.iter() {
        let own = marker_colour(m);
        let color = if picked.contains(&m.id) { theme::pal().white } else { own };
        let x0 = rect.left() + view.x_of(m.start as f64);
        let x1 = rect.left() + view.x_of(m.end.max(m.start) as f64);
        if x1 < rect.left() - 200.0 || x0 > rect.right() {
            continue;
        }
        if !m.is_point() {
            painter.rect_filled(
                Rect::from_min_max(pos2(x0, rect.bottom() - 5.0), pos2(x1.max(x0 + 1.0), rect.bottom())),
                0.0,
                color.gamma_multiply(0.6),
            );
        }
        painter.line_segment([pos2(x0, rect.top()), pos2(x0, rect.bottom())], Stroke::new(1.0, color));
        painter.add(egui::Shape::convex_polygon(
            vec![pos2(x0, rect.top()), pos2(x0 + 8.0, rect.top()), pos2(x0, rect.top() + 8.0)],
            color,
            Stroke::NONE,
        ));
        painter.text(
            pos2(x0 + ruler_labels::MARKER_NAME_DX, rect.bottom() - 3.0),
            egui::Align2::LEFT_BOTTOM,
            &m.name,
            egui::FontId::proportional(theme::metrics().text_10),
            color,
        );
    }
}
