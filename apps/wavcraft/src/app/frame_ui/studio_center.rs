//! Per-frame session dialogs, clip-edit bar, dock zones, and central editor dispatch.

use crate::app::*;

impl WaveApp {
    /// Draws session dialogs, clip-edit banner, docked zones, and the central editor panel.
    pub(in crate::app) fn frame_ui_studio_center(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, studio: bool) {
        self.new_session_dialog(ctx);
        self.mtv.props_ui(ctx);
        self.mtv.rack_windows(ctx);
        self.take_mt_request(ctx);
        if let Some((track, i)) = self.mtv.edit_request.take() {
            let r = self.edit_clip_source(track, i, ctx);
            self.report(r);
        }
        if self.clip_edit.is_some() && !self.mtv.show {
            egui::Panel::top("clip_edit_bar").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let name = self.clip_edit.as_ref().map(|c| c.name.clone()).unwrap_or_default();
                    ui.label(format!("Editing the source of clip \u{201c}{name}\u{201d}: its clips change when you return."));
                    if ui.button("Return to session").clicked() {
                        let r = self.return_to_session(ctx).map(|_| ());
                        self.report(r);
                    }
                });
            });
        }
        self.tab_rects.clear();
        self.zone_rects.clear();
        self.hover_next = None;
        let maximized = self.layout.maximized(&self.panels).filter(|id| studio && panels::is_movable(id)).map(String::from);
        if let Some(id) = maximized {
            // One docked panel fills the window; the tab strips are not drawn.
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(panels::by_id(&id).map_or("", |p| p.title));
                    if ui.small_button("Restore (`)").clicked() {
                        self.layout.restore();
                    }
                });
                ui.separator();
                self.panel_body(&id, ui);
                if ui.rect_contains_pointer(ui.max_rect()) {
                    self.hover_next = panels::by_id(&id).map(|p| p.id);
                }
            });
        } else {
            if !studio {
                self.step_panel(ui);
            } else if self.layout.maximized(&self.panels).is_none() {
                self.dock_zone(ui, DockSide::Left);
                self.dock_zone(ui, DockSide::Right);
                self.dock_zone(ui, DockSide::Bottom);
            }
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                if self.cdv.show {
                    let current = self.editor.as_ref().map(|e| e.history.current().clone());
                    let (name, sessions) = (self.doc.as_ref().map(|d| d.name()).unwrap_or_default(), self.sessions.path.clone());
                    self.cdv.ui(ui, current, &name, &sessions);
                } else if self.mtv.show {
                    let open_files = self.mt_open_file_entries();
                    self.mtv.ui(ui, self.doc.as_ref(), &open_files, self.settings.snap.enabled);
                } else {
                    // M2: the Episode Map is across the top in both faces.
                    if self.editor_shows("waveform") || self.editor_shows("spectral") {
                        egui::Panel::top("wave-nav").show(ui, |ui| self.navigator(ui));
                    }
                    self.editor(ui);
                    // The divider or the display options changed: save once the pointer is up.
                    if self.spectral_dirty && !ui.ctx().input(|i| i.pointer.any_down()) {
                        self.save_spectral_now();
                    }
                }
            });
            if self.layout.maximized(&self.panels).is_none() {
                self.dividers(ui);
            }
        }
    }
}
