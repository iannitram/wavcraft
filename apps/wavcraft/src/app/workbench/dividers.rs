//! Draggable divider lines between docked workbench zones.

use crate::app::*;

impl WaveApp {
    /// The dividers between the docked zones and the editor (f89, A005): drag one to resize its
    /// zone, drag where a side divider meets the bottom one to resize both, double-click to
    /// reset. Drawn after the editor so they are on top of the panel edges.
    pub(in crate::app) fn dividers(&mut self, ui: &mut egui::Ui) {
        const GRAB: f32 = 5.0;
        let win = self.window_size(ui.ctx());
        let rect_of = |zone: DockSide, rects: &[(DockSide, Rect)]| rects.iter().find(|(z, _)| *z == zone).map(|(_, r)| *r);
        let rects = self.zone_rects.clone();
        let mut changed = false;
        for (zone, rect) in &rects {
            let (strip, icon) = match zone {
                // The strip stays inside the dock so it does not cover the fade handles (E1.2, #1809).
                DockSide::Left => (Rect::from_x_y_ranges(rect.right() - GRAB..=rect.right(), rect.y_range()), egui::CursorIcon::ResizeHorizontal),
                DockSide::Right => (Rect::from_x_y_ranges(rect.left()..=rect.left() + GRAB, rect.y_range()), egui::CursorIcon::ResizeHorizontal),
                _ => (Rect::from_x_y_ranges(rect.x_range(), rect.top() - GRAB..=rect.top() + GRAB), egui::CursorIcon::ResizeVertical),
            };
            let r = ui.interact(strip, egui::Id::new(("divider", zone.name())), Sense::click_and_drag());
            if r.hovered() || r.dragged() {
                ui.ctx().set_cursor_icon(icon);
            }
            if r.double_clicked() {
                changed |= self.layout.reset_divider(*zone);
            } else if r.dragged() {
                let d = r.drag_delta();
                changed |= self.layout.drag_divider(*zone, d.x, d.y, &self.panels, win);
            }
        }
        if let Some(bottom) = rect_of(DockSide::Bottom, &rects) {
            for side in [DockSide::Left, DockSide::Right] {
                let Some(sr) = rect_of(side, &rects) else { continue };
                let x = if side == DockSide::Left { sr.right() } else { sr.left() };
                let spot = Rect::from_center_size(
                    pos2(x, bottom.top()),
                    egui::vec2(theme::metrics().divider_corner_hit_size, theme::metrics().divider_corner_hit_size),
                );
                let r = ui.interact(spot, egui::Id::new(("divider-corner", side.name())), Sense::click_and_drag());
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
                }
                if r.double_clicked() {
                    changed |= self.layout.reset_divider(side) | self.layout.reset_divider(DockSide::Bottom);
                } else if r.dragged() {
                    let d = r.drag_delta();
                    changed |= self.layout.drag_corner(side, d.x, d.y, &self.panels, win);
                }
            }
        }
        if changed {
            self.layout_dirty = true;
        }
    }
}
