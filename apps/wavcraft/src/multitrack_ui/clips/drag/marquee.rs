//! 2D Marquee drag box painting and time/clip selection commit on release.

use egui::{Rect, Stroke, StrokeKind};
use wavcraft_core::multitrack::Multitrack;

use crate::multitrack_ui::state::{FrameMetrics, MtView};
use crate::theme;

impl MtView {
    /// Paint the 2D Marquee drag box over the viewport while active, and commit selection on release.
    pub(in crate::multitrack_ui) fn handle_marquee_drag(&mut self, ui: &egui::Ui, mt: &mut Multitrack, ruler_lane: Rect, fm: &FrameMetrics) {
        let Some(mut md) = self.marquee_drag.clone() else { return };
        let (down, pos) = ui.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        if let Some(pt) = pos {
            md.cur = pt;
        }
        let box_rect = Rect::from_two_pos(md.origin, md.cur);
        ui.painter().rect_filled(box_rect, 0.0, theme::pal().accent_fill);
        ui.painter().rect_stroke(box_rect, 0.0, Stroke::new(1.5, theme::pal().accent), StrokeKind::Inside);
        if down {
            self.marquee_drag = Some(md);
        } else {
            // Commit 2D marquee selection: set time selection + pick all intersecting clips.
            let t0 = f64::from(((box_rect.left() - ruler_lane.left() + self.scroll_x) / fm.pps).max(0.0));
            let t1 = f64::from(((box_rect.right() - ruler_lane.left() + self.scroll_x) / fm.pps).max(0.0));
            let (s0, s1) = ((t0.min(t1) * fm.rate_hz).round() as i64, (t0.max(t1) * fm.rate_hz).round() as i64);
            let _ = mt.set_selection(t0.min(t1), t0.max(t1));
            let mut picked = Vec::new();
            for &(tid, row, _) in &self.last_rows {
                if row.bottom() < box_rect.top() || row.top() > box_rect.bottom() {
                    continue;
                }
                if let Some(tr) = mt.session.track(tid) {
                    for c in tr.clips() {
                        if mt.clip_visible(c.id) && c.start < s1 && c.end() > s0 {
                            picked.push(c.id);
                        }
                    }
                }
            }
            self.sel_clip = picked.first().and_then(|cid| Some((mt.clip_track(*cid)?, *cid)));
            self.sel_clips = picked;
            self.marquee_drag = None;
        }
    }
}
