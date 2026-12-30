//! Workbench transport bar and window size helper.

use crate::app::*;

impl WaveApp {
    /// Render the integrated workbench timecode, transport, and zoom bar.
    pub(in crate::app) fn workbench_transport_bar(&mut self, ui: &mut egui::Ui) {
        let m = theme::metrics();
        let total_w = ui.available_width();
        let mut chosen: Option<ActionId> = None;
        ui.horizontal_centered(|ui| {
            // Left: crisp monospace timecode readout in accent color.
            let tc = if self.mtv.show {
                self.mtv.timecode_text()
            } else {
                let frame = if self.playhead_live() { self.player.position() } else { self.selection.start() };
                let rate = self.doc.as_ref().map_or(0, Document::sample_rate);
                self.time_format.format_with(frame, rate, &self.tempo)
            };
            let tc_resp = ui.label(egui::RichText::new(tc).monospace().size(m.workbench_timecode_size).color(theme::pal().timecode));
            let center_w = if self.mtv.show { m.workbench_left_width * 0.72 } else { m.workbench_left_width };
            let left_gap = ((total_w - center_w) * 0.5 - tc_resp.rect.width()).max(m.space_m);
            ui.add_space(left_gap);

            // Center: flat borderless transport controls + solid red circle record button.
            if self.mtv.show {
                if ui.add(egui::Button::new("■").frame(false)).on_hover_text("Stop").clicked() {
                    self.mtv.stop();
                }
                let playing = self.mtv.is_playing();
                if workbench_toggle(ui, playing, if playing { "||" } else { "▶" }, "Play / Pause (Space)").clicked() {
                    self.mtv.toggle_play();
                }
                if ui.add(egui::Button::new("|◀").frame(false)).on_hover_text("Move playhead to start").clicked() {
                    self.mtv.go_start();
                }
                if ui.add(egui::Button::new("▶|").frame(false)).on_hover_text("Move playhead to end").clicked() {
                    self.mtv.go_end();
                }
                if workbench_record_button(ui, self.mtv.is_recording(), "Record armed tracks").clicked() {
                    self.mtv.toggle_record();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(egui::Button::new("Fit").small().frame(false)).on_hover_text("Zoom out full").clicked() {
                        self.mtv.zoom_fit();
                    }
                    if ui.add(egui::Button::new("T+").small().frame(false)).on_hover_text("Zoom in time").clicked() {
                        self.mtv.zoom_in();
                    }
                    if ui.add(egui::Button::new("T-").small().frame(false)).on_hover_text("Zoom out time").clicked() {
                        self.mtv.zoom_out();
                    }
                });
            } else {
                let enabled = self.doc.is_some() && self.saving.is_none();
                let t = self.transport;
                ui.add_enabled_ui(enabled, |ui| {
                    if ui.add(egui::Button::new("■").frame(false)).on_hover_text("Stop").clicked() {
                        chosen = Some(ActionId::Stop);
                    }
                    if workbench_toggle(ui, t.mode == Mode::Playing, "▶", "Play (Space)").clicked() {
                        chosen = Some(ActionId::Play);
                    }
                    if workbench_toggle(ui, t.mode == Mode::Paused, "||", "Pause").clicked() {
                        chosen = Some(ActionId::Pause);
                    }
                    if ui.add(egui::Button::new("|◀").frame(false)).on_hover_text("Go to start (Home)").clicked() {
                        chosen = Some(ActionId::CursorToStart);
                    }
                    if ui.add(egui::Button::new("▶|").frame(false)).on_hover_text("Go to end (End)").clicked() {
                        chosen = Some(ActionId::CursorToEnd);
                    }
                });
                let rec = self.rec.is_active();
                if workbench_record_button(ui, rec, &tr("transport.record_hint")).clicked() {
                    self.record_now(ui.ctx());
                }
                ui.add_enabled_ui(enabled, |ui| {
                    if workbench_toggle(ui, t.looping, "Loop", "Toggle Loop (Ctrl+L)").clicked() {
                        chosen = Some(ActionId::ToggleLoop);
                    }
                    if workbench_toggle(ui, t.skip_selection, "Skip", "Skip Selection").clicked() {
                        chosen = Some(ActionId::ToggleSkipSelection);
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        if ui.add(egui::Button::new("Fit").small().frame(false)).on_hover_text("Zoom Out Full").clicked() {
                            chosen = Some(ActionId::ZoomOutFull);
                        }
                        if ui
                            .add_enabled(!self.selection.is_empty(), egui::Button::new("Sel").small().frame(false))
                            .on_hover_text("Zoom to Selection (Shift+S)")
                            .clicked()
                        {
                            chosen = Some(ActionId::ZoomToSelection);
                        }
                        if ui.add(egui::Button::new("T+").small().frame(false)).on_hover_text("Zoom In Time (=)").clicked() {
                            chosen = Some(ActionId::ZoomIn);
                        }
                        if ui.add(egui::Button::new("T-").small().frame(false)).on_hover_text("Zoom Out Time (-)").clicked() {
                            chosen = Some(ActionId::ZoomOut);
                        }
                        if ui.add(egui::Button::new("A+").small().frame(false)).on_hover_text("Zoom In Amplitude (Alt+=)").clicked() {
                            chosen = Some(ActionId::ZoomAmpIn);
                        }
                        if ui.add(egui::Button::new("A-").small().frame(false)).on_hover_text("Zoom Out Amplitude (Alt+-)").clicked() {
                            chosen = Some(ActionId::ZoomAmpOut);
                        }
                    });
                });
            }
        });
        if let Some(id) = chosen {
            let _ = self.run_action(id, ui.ctx());
        }
    }

    /// The window's (width, height) in points, for holding the zones inside it.
    pub(in crate::app) fn window_size(&self, ctx: &egui::Context) -> (f32, f32) {
        let r = ctx.content_rect();
        (r.width(), r.height())
    }
}
