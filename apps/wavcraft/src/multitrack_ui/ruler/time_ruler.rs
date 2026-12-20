//! Pinned time ruler above the Multitrack lanes: ticks, markers, punch range, selection, and playhead cap.

use egui::{Rect, Sense, Stroke, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;

use crate::theme;

use super::super::state::{FrameMetrics, MtTool, MtView, header_w, ruler_h};
use super::super::transport::format_mt_time;
use super::ruler_step;

impl MtView {
    /// Pinned Time Ruler above the tracks (header column pinned left; time ticks scroll by `-scroll_x`).
    /// Returns `(ruler_lane, tick_xs)` for downstream lane gridlines and coordinate mapping.
    pub(in super::super) fn draw_time_ruler(&mut self, ui: &mut egui::Ui, mt: &mut Multitrack, fm: &FrameMetrics) -> (Rect, Vec<f32>) {
        let (rr, ruler_resp) = ui.allocate_exact_size(vec2(fm.avail_w, ruler_h()), Sense::click_and_drag());
        self.last_ruler_rect = Some(rr);
        let ruler_hdr = Rect::from_min_size(rr.min, vec2(header_w() - theme::metrics().space_xs, ruler_h()));
        let ruler_lane = Rect::from_min_size(pos2(rr.left() + header_w(), rr.top()), vec2(fm.avail_lane_w, ruler_h()));
        let ruler_p = ui.painter_at(rr);
        ruler_p.rect_filled(rr, 0.0, theme::pal().ruler);
        ruler_p.line_segment([pos2(rr.left(), rr.bottom()), pos2(rr.right(), rr.bottom())], Stroke::new(1.0, theme::pal().divider));
        ruler_p.line_segment([pos2(ruler_hdr.right(), rr.top()), pos2(ruler_hdr.right(), rr.bottom())], Stroke::new(2.0, theme::pal().well));
        ruler_p.text(
            pos2(ruler_hdr.left() + 8.0, ruler_hdr.center().y),
            egui::Align2::LEFT_CENTER,
            "Tracks",
            egui::FontId::proportional(theme::metrics().text_small),
            theme::pal().text_dim,
        );

        let time_at_ruler = |x: f32| f64::from(((x - ruler_lane.left() + fm.scroll_x) / fm.pps).max(0.0));
        if let Some(p) = ruler_resp.interact_pointer_pos().filter(|p| p.x >= ruler_lane.left()) {
            if ruler_resp.drag_started() {
                self.ruler_drag = Some(time_at_ruler(p.x));
            }
            if let (true, Some(a)) = (ruler_resp.dragged(), self.ruler_drag) {
                if self.tool == MtTool::TimeSelection || self.tool == MtTool::Marquee {
                    let _ = mt.set_selection(a, time_at_ruler(p.x));
                } else {
                    let t = time_at_ruler(p.x);
                    let _ = (mt.set_playhead(t), mt.set_selection(t, t));
                }
            }
            if ruler_resp.clicked() {
                let t = time_at_ruler(p.x);
                let _ = (mt.set_playhead(t), mt.set_selection(t, t));
            }
        }
        if ruler_resp.drag_stopped() {
            self.ruler_drag = None;
        }

        let rlp = ui.painter_at(ruler_lane);
        let step = ruler_step(80.0 / fm.pps);
        let vis_start_s = f64::from((fm.scroll_x / fm.pps).max(0.0));
        let vis_end_s = vis_start_s + f64::from(fm.avail_lane_w / fm.pps) + step;
        let mut tick_xs: Vec<f32> = Vec::new();
        let mut s = (vis_start_s / step).floor() * step;
        while s <= vis_end_s {
            let x = ruler_lane.left() + s as f32 * fm.pps - fm.scroll_x;
            if x >= ruler_lane.left() - 2.0 && x <= ruler_lane.right() + 2.0 {
                tick_xs.push(x);
                rlp.line_segment([pos2(x, ruler_lane.bottom() - 6.0), pos2(x, ruler_lane.bottom())], Stroke::new(1.0, theme::pal().divider));
                rlp.text(
                    pos2(x + 4.0, ruler_lane.top() + 3.0),
                    egui::Align2::LEFT_TOP,
                    format_mt_time(s),
                    egui::FontId::monospace(theme::metrics().text_10),
                    theme::pal().text_dim,
                );
            }
            s += step;
        }
        let xs = |samples: i64| ruler_lane.left() + (samples as f64 / fm.rate_hz) as f32 * fm.pps - fm.scroll_x;
        for m in &mt.session.markers {
            let (x0, x1) = (xs(m.start), xs(m.end));
            if x1 < ruler_lane.left() - 80.0 || x0 > ruler_lane.right() + 80.0 {
                continue;
            }
            let mcol = if m.comments.contains("type=subclip") {
                theme::pal().accent
            } else if m.comments.contains("type=cd_track") {
                theme::pal().ok
            } else if m.comments.contains("type=cart_timer") {
                theme::pal().alert
            } else {
                theme::pal().marker
            };
            if m.end > m.start {
                rlp.rect_filled(
                    Rect::from_min_max(pos2(x0, ruler_lane.bottom() - 8.0), pos2(x1.max(x0 + 2.0), ruler_lane.bottom())),
                    0.0,
                    mcol.gamma_multiply(0.45),
                );
            }
            rlp.line_segment([pos2(x0, ruler_lane.top()), pos2(x0, ruler_lane.bottom())], Stroke::new(1.5, mcol));
            rlp.text(
                pos2(x0 + 3.0, ruler_lane.top() + 10.0),
                egui::Align2::LEFT_TOP,
                &m.name,
                egui::FontId::proportional(theme::metrics().text_10),
                mcol,
            );
        }
        if let Some(r) = mt.punch.range {
            let band = Rect::from_min_max(pos2(xs(r.start), ruler_lane.top() + 12.0), pos2(xs(r.end), ruler_lane.bottom()));
            let c = if mt.punch.on { theme::pal().alert } else { theme::pal().text_faint };
            rlp.rect_filled(band, 0.0, c.gamma_multiply(0.45));
        }
        if let Some((a, b)) = mt.selection_seconds() {
            let r = Rect::from_min_max(
                pos2(ruler_lane.left() + a as f32 * fm.pps - fm.scroll_x, ruler_lane.top()),
                pos2(ruler_lane.left() + b as f32 * fm.pps - fm.scroll_x, ruler_lane.bottom()),
            );
            rlp.rect_filled(r, 0.0, theme::pal().selection);
        }
        let ph_x = xs(fm.ph_samples);
        if ph_x >= ruler_lane.left() - 6.0 && ph_x <= ruler_lane.right() + 6.0 {
            let cap = Rect::from_center_size(
                pos2(ph_x, ruler_lane.bottom() - 5.0),
                vec2(theme::metrics().multitrack_playhead_cap, theme::metrics().multitrack_playhead_cap),
            );
            rlp.rect_filled(cap, 2.0, theme::pal().accent);
        }
        if let Some(sg) = self.snap_guide {
            let sg_x = xs(sg);
            rlp.line_segment([pos2(sg_x, ruler_lane.top()), pos2(sg_x, ruler_lane.bottom())], Stroke::new(1.5, theme::pal().accent));
        }

        (ruler_lane, tick_xs)
    }
}
