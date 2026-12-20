//! Full-width overview navigator bar and horizontal timeline scrollbar for the Multitrack Editor.

use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use crate::theme;

use super::super::state::{FrameMetrics, HSCROLL_H, MtView, header_w};

impl MtView {
    /// Full-width overview navigator bar above the Multitrack timeline: draws colored clip mini-bars
    /// for every track, the current visible viewport box, and the playhead; click or drag to pan.
    pub(in super::super) fn draw_navigator(&mut self, ui: &mut egui::Ui, total_secs: f64) {
        let Some(mt) = &self.mt else { return };
        let nav_h = theme::metrics().workbench_mt_nav_height;
        let avail_w = ui.available_width().max(60.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(avail_w, nav_h), Sense::click_and_drag());
        self.last_nav_rect = Some(rect);
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0.0, theme::pal().black);
        let total = total_secs.max(1.0);
        let ids = mt.track_ids();
        let track_n = ids.len().max(1);
        let band_h = ((rect.height() - 4.0) / track_n as f32).max(2.0);
        let rate = f64::from(mt.rate().max(1));
        for (ti, id) in ids.iter().enumerate() {
            let Some(t) = mt.session.track(*id) else { continue };
            let [r, g, b] = t.color;
            let col = theme::rgb(r, g, b);
            let y0 = rect.top() + 2.0 + ti as f32 * band_h;
            for c in t.clips() {
                let s0 = (c.start as f64 / rate) / total;
                let s1 = ((c.start + c.length) as f64 / rate) / total;
                let x0 = rect.left() + (s0.clamp(0.0, 1.0) as f32) * rect.width();
                let x1 = (rect.left() + (s1.clamp(0.0, 1.0) as f32) * rect.width()).max(x0 + 2.0);
                p.rect_filled(Rect::from_min_max(pos2(x0, y0), pos2(x1, (y0 + band_h - 1.0).max(y0 + 1.5))), 0.0, col);
            }
        }
        // Visible viewport handle: sleek translucent frame with subtle border.
        let view_secs = f64::from(self.last_lane_width.max(1.0) / self.px_per_sec.max(1.0));
        let v0_frac = (f64::from(self.scroll_x) / f64::from(self.px_per_sec.max(1.0)) / total).clamp(0.0, 1.0) as f32;
        let v1_frac = ((f64::from(self.scroll_x) / f64::from(self.px_per_sec.max(1.0)) + view_secs) / total).clamp(0.0, 1.0) as f32;
        let vx0 = rect.left() + v0_frac * rect.width();
        let vx1 = (rect.left() + v1_frac * rect.width()).max(vx0 + 14.0).min(rect.right());
        let handle = Rect::from_min_max(pos2(vx0, rect.top() + 2.0), pos2(vx1, rect.bottom() - 2.0));
        p.rect_filled(handle, 3.0, theme::with_alpha(theme::pal().white, 24));
        p.rect_stroke(handle, 3.0, Stroke::new(1.5, theme::pal().text_dim), StrokeKind::Inside);

        // Playhead line in navigator.
        let ph_frac = (self.playhead_secs() / total).clamp(0.0, 1.0) as f32;
        let ph_x = rect.left() + ph_frac * rect.width();
        p.line_segment([pos2(ph_x, rect.top()), pos2(ph_x, rect.bottom())], Stroke::new(1.5, theme::pal().alert));
        p.line_segment([pos2(rect.left(), rect.bottom()), pos2(rect.right(), rect.bottom())], Stroke::new(1.0, theme::pal().divider));

        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let center_frac = f64::from(((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0));
            let target_start = (center_frac * total - view_secs * 0.5).max(0.0);
            let max_scroll = ((total as f32 * self.px_per_sec) - self.last_lane_width).max(0.0);
            self.scroll_x = (target_start as f32 * self.px_per_sec).clamp(0.0, max_scroll);
        }
    }

    /// Sleek horizontal timeline scrollbar pinned beneath the lanes (headers stay fixed).
    pub(in super::super) fn draw_hscroll(&mut self, ui: &mut egui::Ui, fm: &FrameMetrics) {
        let (hrow, hresp) = ui.allocate_exact_size(vec2(fm.avail_w, HSCROLL_H), Sense::click_and_drag());
        let hbar = Rect::from_min_size(pos2(hrow.left() + header_w(), hrow.top()), vec2(fm.avail_lane_w, HSCROLL_H));
        let hp = ui.painter_at(hrow);
        hp.rect_filled(hrow, 0.0, theme::pal().well);
        hp.rect_filled(hbar, 0.0, theme::pal().track_lane);
        if fm.max_scroll_x > 1.0 {
            let thumb_w = ((fm.avail_lane_w / fm.content_w) * hbar.width()).clamp(24.0, hbar.width());
            let frac = (self.scroll_x / fm.max_scroll_x).clamp(0.0, 1.0);
            let thumb_x = hbar.left() + frac * (hbar.width() - thumb_w);
            let thumb =
                Rect::from_min_size(pos2(thumb_x, hbar.top() + theme::metrics().space_xs), vec2(thumb_w, HSCROLL_H - theme::metrics().space_s));
            hp.rect_filled(thumb, 3.0, if hresp.hovered() || hresp.dragged() { theme::pal().accent } else { theme::pal().divider });
            if (hresp.clicked() || hresp.dragged())
                && let Some(pt) = hresp.interact_pointer_pos()
                && pt.x >= hbar.left()
            {
                let travel = (hbar.width() - thumb_w).max(1.0);
                let new_frac = ((pt.x - hbar.left() - thumb_w * 0.5) / travel).clamp(0.0, 1.0);
                self.scroll_x = new_frac * fm.max_scroll_x;
            }
        }
    }
}
