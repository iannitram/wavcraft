//! Floating panel window rendering and drag-back handling.

use crate::app::*;

impl WaveApp {
    /// Every floating panel in a window of its own: an operating-system window where the backend
    /// has more than one (the viewport), else egui's in-window floating window (the same call
    /// falls back by itself). Closing the window docks the panel back where it came from.
    pub(in crate::app) fn floating_windows(&mut self, ctx: &egui::Context) {
        let mut floats: Vec<panels::Float> = self.layout.floats(&self.panels).into_iter().cloned().collect();
        // The Podcast face draws no floating panel (M1.6); each keeps its place for Studio.
        if self.face == settings::Face::Podcast {
            floats.clear();
        }
        let mut dock_back: Vec<String> = Vec::new();
        self.float_typing = false;
        self.float_other_focus = false;
        let mut commands = Vec::new();
        for f in floats {
            let title = panels::by_id(&f.id).map_or("Panel", |p| p.title);
            let vid = egui::ViewportId::from_hash_of(("float", f.id.as_str()));
            let builder = egui::ViewportBuilder::default()
                .with_title(format!("WavCraft: {title}"))
                .with_position(egui::pos2(f.pos[0], f.pos[1]))
                .with_inner_size(vec2(f.size[0], f.size[1]))
                .with_min_inner_size(vec2(theme::metrics().float_min_width, theme::metrics().float_min_height));
            let mut dock = false;
            let mut kind = "os";
            let mut rect: Option<([f32; 2], [f32; 2])> = None;
            let mut typing = false;
            let mut other_focus = false;
            ctx.show_viewport_immediate(vid, builder, |ui, class| {
                // OS floats receive their own input. Consume Space before even the Dock button
                // reads it. Embedded floats already went through the root key pass.
                if class != egui::ViewportClass::EmbeddedWindow {
                    commands.extend(float_space_commands(ui.ctx(), &self.keymap));
                }
                let mut body = |ui: &mut egui::Ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Dock").on_hover_text("Put the panel back in a zone").clicked() {
                            dock = true;
                        }
                    });
                    ui.separator();
                    // A body taller than its window scrolls, so no control is out of reach.
                    egui::ScrollArea::vertical()
                        .id_salt(("float-body", f.id.as_str()))
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.panel_body(&f.id, ui));
                };
                if class == egui::ViewportClass::EmbeddedWindow {
                    kind = "embedded";
                    body(ui);
                    // Embedded: the window is an egui area; its rect is in the main window.
                    let area = ui.ctx().memory(|m| m.area_rect(egui::Id::new(vid)));
                    rect = area.map(|r| ([r.min.x, r.min.y], [r.width(), r.height()]));
                } else {
                    egui::CentralPanel::default().show(ui, |ui| body(ui));
                    let (outer, inner, close) =
                        ui.ctx().input(|i| (i.viewport().outer_rect, i.viewport().inner_rect, i.viewport().close_requested()));
                    if close {
                        dock = true;
                    }
                    if let (Some(o), Some(i)) = (outer, inner) {
                        rect = Some(([o.min.x, o.min.y], [i.width(), i.height()]));
                    }
                }
                // This viewport's own focus: a text field in this float has the keyboard.
                typing = ui.ctx().text_edit_focused();
                other_focus = !typing && ui.ctx().egui_wants_keyboard_input();
            });
            self.float_typing |= typing;
            self.float_other_focus |= other_focus;
            self.float_kind = Some(kind);
            if dock {
                dock_back.push(f.id.clone());
            } else if let Some((pos, size)) = rect
                && self.monitors.is_none()
                && self.layout.set_float_rect(&f.id, pos, size)
            {
                self.layout_dirty = true;
            }
        }
        // Run commands against the root after leaving the viewport frames. The root key pass
        // has already run and cannot consume these viewport-local events a second time.
        for command in commands {
            let _ = self.run_command(command, ctx);
        }
        if self.layout.floats(&self.panels).is_empty() {
            self.float_kind = None;
        }
        for id in dock_back {
            self.layout.dock(&id, None).ok();
            self.save_panels();
        }
    }
}
