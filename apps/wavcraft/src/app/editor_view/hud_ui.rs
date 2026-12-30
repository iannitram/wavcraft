//! Editor Heads-Up Display (HUD) rendering.

use crate::app::*;

impl WaveApp {
    /// Helper method `draw_hud` on `WaveApp`.
    pub(in crate::app) fn draw_hud(&mut self, ctx: &egui::Context) {
        if self.doc.is_none()
            || self.mtv.show
            || self.cdv.show
            || (self.face == settings::Face::Studio
                && self.settings.layout_style == settings::LayoutStyle::Workbench
                && self.workbench_center_tab == WorkbenchCenterTab::Mixer)
        {
            return;
        }
        // Nothing to sit over while another panel is maximised.
        if !self.editor_shows("waveform") && !self.editor_shows("spectral") {
            return;
        }
        if !actions::hud_visible(!self.settings.show_hud, self.settings.hud_only_selection, !self.selection.is_empty()) {
            return;
        }
        let default_pos = self.editor_screen_rect.map_or_else(
            || ctx.content_rect().min + vec2(theme::metrics().amplitude_hud_inset, theme::metrics().amplitude_hud_inset),
            |editor| hud_place::amplitude_hud_default_rect(editor, self.toolbar_rect, amplitude_hud_size()).min,
        );
        let drawn = ctx.memory(|m| m.area_rect("amplitude-hud"));
        let follow = self.editor_screen_rect.and_then(|editor| self.hud.place.follow((self.face, editor), self.hud.pinned, default_pos, drawn));
        let mut only = self.settings.hud_only_selection;
        let mut apply_hud_gain: Option<f64> = None;
        // Just above the panels and under every window, so dialogs cover it (dialogs-03).
        let id = egui::Id::new("amplitude-hud");
        let order = egui::Order::Background;
        ctx.set_sublayer(egui::LayerId::background(), egui::LayerId::new(order, id));
        let mut area = egui::Area::new(id).default_pos(default_pos).movable(!self.hud.pinned && self.hud.drag_start_db.is_none()).order(order);
        if let Some(pos) = follow {
            area = area.current_pos(pos);
        }
        let shown = area.show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                if self.settings.layout_style == settings::LayoutStyle::Workbench {
                    ui.horizontal(|ui| {
                        let drag = ui
                            .add(
                                egui::Label::new(egui::RichText::new(format!("{:+.1} dB", self.hud.gain_db)).monospace().color(theme::pal().accent))
                                    .selectable(false)
                                    .sense(Sense::click_and_drag()),
                            )
                            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
                            .on_hover_text("Drag left or right to adjust amplitude (double-click to reset)");
                        self.hud.last_drag_rect = Some(drag.rect);
                        if drag.drag_started() {
                            self.hud.drag_start_db = Some(self.hud.gain_db);
                        }
                        if drag.dragged() {
                            let delta_px = f64::from(drag.drag_delta().x) - f64::from(drag.drag_delta().y);
                            self.hud.gain_db = actions::hud_drag_gain_db(self.hud.gain_db, delta_px);
                        }
                        if drag.drag_stopped() {
                            self.hud.drag_start_db = None;
                            if self.hud.gain_db.abs() >= 0.05 {
                                apply_hud_gain = Some(self.hud.gain_db);
                            }
                            self.hud.gain_db = 0.0;
                        }
                        if drag.double_clicked() {
                            self.hud.gain_db = 0.0;
                        }
                        if ui.small_button(if self.hud.pinned { "Unpin" } else { "Pin" }).clicked() {
                            self.hud.pinned = !self.hud.pinned;
                        }
                        if ui.small_button("x").on_hover_text("Hide gain pill").clicked() {
                            self.set_show_hud(false);
                        }
                    });
                    ui.checkbox(&mut only, "Show only for selections");
                } else {
                    ui.horizontal(|ui| {
                        // Not selectable, so a drag on it moves the HUD.
                        ui.add(egui::Label::new(format!("Gain {:.1} dB", self.hud.gain_db)).selectable(false));
                        if ui.button(if self.hud.pinned { "Unpin" } else { "Pin" }).clicked() {
                            self.hud.pinned = !self.hud.pinned;
                        }
                        if ui.button("Hide").clicked() {
                            self.set_show_hud(false);
                        }
                    });
                    let drag = ui
                        .add(egui::Label::new("Drag left/right or up/down to change").selectable(false).sense(Sense::click_and_drag()))
                        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                    if drag.drag_started() {
                        self.hud.drag_start_db = Some(self.hud.gain_db);
                    }
                    if drag.dragged() {
                        let delta_px = f64::from(drag.drag_delta().x) - f64::from(drag.drag_delta().y);
                        self.hud.gain_db = actions::hud_drag_gain_db(self.hud.gain_db, delta_px);
                    }
                    if drag.drag_stopped() {
                        self.hud.drag_start_db = None;
                        if self.hud.gain_db.abs() >= 0.05 {
                            apply_hud_gain = Some(self.hud.gain_db);
                        }
                        self.hud.gain_db = 0.0;
                    }
                    if drag.double_clicked() {
                        self.hud.gain_db = 0.0;
                    }
                    ui.checkbox(&mut only, "Show only for selections");
                }
            });
        });
        if shown.response.dragged() {
            self.hud.place.user_moved();
        }
        if only != self.settings.hud_only_selection {
            self.settings.hud_only_selection = only;
            self.persist_settings();
        }
        if let Some(db) = apply_hud_gain
            && let Some(idx) = wavcraft_core::effects::all().iter().position(|e| e.id() == "gain")
            && let Ok(idx) = u16::try_from(idx)
        {
            let _ = self.run_effect(idx, vec![db], ctx);
        }
    }
}
