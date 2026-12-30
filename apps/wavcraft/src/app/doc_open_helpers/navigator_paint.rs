//! Whole-file navigator overview strip painting.

use crate::app::*;

impl WaveApp {
    /// The whole file in a thin strip with the visible range as a handle: drag it to scroll,
    /// drag its edges to zoom, click outside it to jump there.
    pub(in crate::app) fn navigator(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(vec2(ui.available_width(), theme::metrics().nav_height), Sense::click_and_drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 2.0, theme::pal().well);
        self.map_classes.clear();
        self.map_markers = 0;
        self.map_ticks.clear();
        self.map_pins = 0;
        self.map_pin_spans.clear();
        let Some(doc) = &self.doc else { return };
        let (frames, channels) = (doc.frames(), doc.channels().max(1));
        let (nav_px, view_px) = (rect.width().max(1.0), self.editor_width.max(1.0));
        // The overview: the loudest of the channels in each column, from the peaks.
        let cols = nav_px.round().max(1.0) as usize;
        let mut merged = vec![(0.0_f32, 0.0_f32); cols];
        for ch in 0..channels {
            for (m, (lo, hi)) in merged.iter_mut().zip(doc.waveform_columns(ch, 0.0, frames as f64, cols)) {
                *m = (m.0.min(lo), m.1.max(hi));
            }
        }
        // Each column in its class colour (silence, speech or loud, from its peak).
        let classes = episode_map::columns(&merged);
        let (mid, half) = (rect.center().y, rect.height() * 0.5 - 2.0);
        for (i, ((lo, hi), class)) in merged.into_iter().zip(classes.iter().copied()).enumerate() {
            let colour = match class {
                Class::Silence => theme::pal().map_silence,
                Class::Speech => theme::pal().map_speech,
                Class::Loud => theme::pal().map_loud,
            };
            let x = rect.left() + i as f32 + 0.5;
            let (top, bottom) = (mid - hi.clamp(-1.0, 1.0) * half, mid - lo.clamp(-1.0, 1.0) * half);
            painter.line_segment([pos2(x, top.min(bottom - 1.0)), pos2(x, bottom)], Stroke::new(1.0, colour));
        }
        self.map_classes = classes;

        // The wheel over the zoom navigator zooms time around the middle of the view (Shift: scrolls), as in Audition.
        if ui.rect_contains_pointer(rect) {
            let input = wheel_input(ui);
            if !input.is_empty() {
                match wheel::action(wheel::WheelZone::Navigator, input.mods, input.notches, input.sideways, self.settings.zoom_factor) {
                    wheel::WheelAction::ZoomTime(f) => self.view.zoom_at(f, view_px * 0.5, view_px, frames),
                    wheel::WheelAction::ScrollTime(share) => self.view.scroll_by(share * view_px, view_px, frames),
                    _ => {}
                }
            }
        }

        // Markers (M2.5): a point as a tick at its frame, a range as a span between its ends, each
        // in the marker's own colour. `EPISODEMAP` reports how many were drawn and where each tick
        // landed, in thousandths of the strip.
        let markers = match self.editor.as_ref() {
            Some(editor) => Arc::clone(editor.history.current().markers()),
            None => Arc::clone(doc.state.markers()),
        };
        self.map_markers = markers.len();
        for m in markers.iter() {
            let colour = marker_colour(m);
            if m.is_point() {
                let x = rect.left() + episode_map::pin_x(m.start, frames as u64, nav_px);
                painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, colour));
                self.map_ticks.push((((x - rect.left()) / nav_px) * 1000.0).round() as u64);
            } else {
                let (a, b) = episode_map::span_x(m.start, m.end, frames as u64, nav_px);
                let left = rect.left() + a;
                let span = Rect::from_min_max(pos2(left, rect.top()), pos2((rect.left() + b).max(left + 1.0), rect.bottom()));
                painter.rect_filled(span, 0.0, colour.gamma_multiply(0.35));
                for x in [span.left(), span.right()] {
                    painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, colour));
                }
            }
        }

        let pin_hits = self.draw_navigator_pins(&painter, rect, frames, nav_px);
        self.navigator_input(ui, &resp, &painter, rect, frames, view_px, nav_px, &pin_hits);
    }
}
