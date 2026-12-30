//! Navigator finding pins, pointer drags, and tooltips.

use crate::app::*;

impl WaveApp {
    /// Draw Episode Check finding pins across the navigator strip and return hit spans.
    pub(in crate::app) fn draw_navigator_pins(&mut self, painter: &egui::Painter, rect: Rect, frames: usize, nav_px: f32) -> Vec<(usize, f32, f32)> {
        // Findings (M2.7): each finding of the finished Episode Check as a span at `span_x`, errors in
        // the alert colour and warnings in the caution colour. `EPISODEMAP` reports the count and spans.
        let mut pins = 0;
        let mut pin_spans = Vec::new();
        let mut pin_hits = Vec::new();
        if let Some(report) = self.check_run.report_for(self.doc_id) {
            pins = report.findings.len();
            for (index, finding) in report.findings.iter().enumerate() {
                let colour = match finding.severity {
                    wavcraft_core::check::Severity::Error => theme::pal().alert,
                    wavcraft_core::check::Severity::Warning => theme::pal().caution,
                };
                let (a, b) = episode_map::span_x(finding.start, finding.end, frames as u64, nav_px);
                let left = rect.left() + a;
                let right = (rect.left() + b).max(left + 1.0);
                let span = Rect::from_min_max(pos2(left, rect.top()), pos2(right, rect.bottom()));
                painter.rect_filled(span, 0.0, colour.gamma_multiply(0.55));
                for x in [span.left(), span.right()] {
                    painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, colour));
                }
                pin_spans.push((((a / nav_px) * 1000.0).round() as u64, ((b / nav_px) * 1000.0).round() as u64));
                pin_hits.push((index, left, right));
            }
        }
        self.map_pins = pins;
        self.map_pin_spans = pin_spans;

        pin_hits
    }

    /// Handle pointer presses, drags, handle painting, and tooltips for the navigator strip.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn navigator_input(
        &mut self,
        ui: &mut egui::Ui,
        resp: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
        frames: usize,
        view_px: f32,
        nav_px: f32,
        pin_hits: &[(usize, f32, f32)],
    ) {
        // Presses and drags.
        let frame_at = |x: f32| f64::from((x / nav_px).clamp(0.0, 1.0)) * frames as f64;
        let handle = self.view.nav_handle(view_px, nav_px, frames);
        let local_x = |p: Pos2| p.x - rect.left();
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let x = local_x(ui.input(|i| i.pointer.press_origin()).unwrap_or(pos));
            self.nav_drag = Some(match nav_hit(handle, x, theme::metrics().handle_grab) {
                Some(part) => (part, frame_at(x) - self.view.start),
                None => {
                    // A press outside the handle jumps there and carries on as a drag of it.
                    self.view.nav_jump(x, view_px, nav_px, frames);
                    (NavPart::Body, self.view.frames_per_px * f64::from(view_px) * 0.5)
                }
            });
        }
        if let (Some((part, grab)), Some(pos)) = (self.nav_drag, resp.interact_pointer_pos()) {
            self.view.nav_drag(part, local_x(pos), grab, view_px, nav_px, frames);
        }
        if resp.drag_stopped() {
            self.nav_drag = None;
        }
        let clicked_pin = if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            const PIN_HIT_SLACK: f32 = 4.0;
            let x = pos.x;
            pin_hits
                .iter()
                .filter(|&&(_, left, right)| x >= left - PIN_HIT_SLACK && x <= right + PIN_HIT_SLACK)
                .min_by(|&&(_, l1, r1), &&(_, l2, r2)| {
                    let d1 = (x - (l1 + r1) * 0.5).abs();
                    let d2 = (x - (l2 + r2) * 0.5).abs();
                    d1.total_cmp(&d2)
                })
                .map(|&(i, _, _)| i)
        } else {
            None
        };
        if let Some(index) = clicked_pin {
            let _ = self.select_and_play_finding("pin", Some(index));
        } else if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
            && nav_hit(handle, local_x(pos), theme::metrics().handle_grab).is_none()
        {
            self.view.nav_jump(local_x(pos), view_px, nav_px, frames);
        }
        if let Some(pos) = resp.hover_pos().or(resp.interact_pointer_pos()) {
            let part = self.nav_drag.map(|(p, _)| p).or_else(|| nav_hit(handle, local_x(pos), theme::metrics().handle_grab));
            match part {
                Some(NavPart::Left | NavPart::Right) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal),
                Some(NavPart::Body) => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
                None => {}
            }
        }
        self.view.clamp(view_px, frames);

        // The handle, drawn from the view as it is now.
        let (l, r) = self.view.nav_handle(view_px, nav_px, frames);
        let r = r.max(l + 3.0);
        let handle_rect = Rect::from_min_max(pos2(rect.left() + l, rect.top()), pos2((rect.left() + r).min(rect.right()), rect.bottom()));
        painter.rect_filled(handle_rect, 2.0, theme::pal().accent_fill);
        painter.rect_stroke(handle_rect, 2.0, Stroke::new(1.5, theme::pal().accent), egui::StrokeKind::Inside);
        if !self.selection.is_empty() {
            let (a, b) = (self.selection.start() as f32 / frames.max(1) as f32, self.selection.end() as f32 / frames.max(1) as f32);
            let strip = Rect::from_min_max(
                pos2(rect.left() + a * nav_px, rect.bottom() - 3.0),
                pos2(rect.left() + (b * nav_px).max(a * nav_px + 1.0), rect.bottom()),
            );
            painter.rect_filled(strip, 0.0, theme::pal().accent);
        }
    }
}
