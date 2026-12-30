//! Workbench left sidebar host and central editor/mixer/bottom-strip zone.

use crate::app::*;

impl WaveApp {
    /// Render the left stacked workbench sidebar or the Podcast face step panel.
    pub(in crate::app) fn workbench_left_zone(&mut self, ui: &mut egui::Ui, studio: bool, m: &theme::Metrics) {
        // Left column: stacked two-pane sidebar (no right dock) separated by dark panel gutter.
        // Strictly bounded by size_range so content (e.g. Effects Rack slots or wide file paths)
        // can never expand the sidebar over the editor.
        let total_w = ui.available_width();
        let min_left_w = m.float_min_width;
        let max_left_w = (total_w * 0.45).max(m.workbench_left_width).min((total_w - m.float_min_width).max(m.float_min_width));
        let gutter_stroke = Stroke::new(m.space_xs, theme::pal().well);
        let left_frame = egui::Frame::NONE.fill(ui.visuals().panel_fill).stroke(gutter_stroke).inner_margin(egui::Margin::symmetric(6, 4));
        if studio {
            egui::Panel::left("workbench-left")
                .frame(left_frame)
                .resizable(true)
                .default_size(m.workbench_left_width)
                .size_range(min_left_w..=max_left_w)
                .show(ui, |ui| {
                    self.workbench_left_panel(ui);
                });
        } else {
            self.step_panel(ui);
        }
    }

    /// Render the center workbench area with editor tabs, bottom strip, transport, and active view.
    pub(in crate::app) fn workbench_center_zone(&mut self, ui: &mut egui::Ui, studio: bool, m: &theme::Metrics) {
        // Main center-right area: Editor/Mixer tabs at top, Transport + Levels/Selection at bottom.
        let panel_bg = egui::Frame::NONE.fill(theme::pal().well).inner_margin(egui::Margin::same(1));
        egui::CentralPanel::default().frame(panel_bg).show(ui, |ui| {
            let tab_frame = egui::Frame::NONE.fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(8, 3));
            egui::Panel::top("workbench-editor-tabs").frame(tab_frame).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let editor_title = if self.mtv.show {
                        self.mtv.session_summary().map_or_else(|| "Editor: Multitrack".to_string(), |(name, _, _)| format!("Editor: {name}"))
                    } else {
                        self.doc.as_ref().map_or_else(|| "Editor".to_string(), |d| format!("Editor: {}", d.name()))
                    };
                    if workbench_tab(ui, !studio || self.workbench_center_tab == WorkbenchCenterTab::Editor, &editor_title).clicked() {
                        self.workbench_center_tab = WorkbenchCenterTab::Editor;
                    }
                    if studio
                        && v1::offered(Feature::Multitrack)
                        && workbench_tab(ui, self.workbench_center_tab == WorkbenchCenterTab::Mixer, "Mixer").clicked()
                    {
                        self.mtv.ensure_session();
                        self.workbench_center_tab = WorkbenchCenterTab::Mixer;
                    }
                    if !self.mtv.show && self.docs.len(self.editor.is_some()) > 1 {
                        ui.separator();
                        self.doc_tabs(ui);
                    }
                });
            });

            if studio && self.meters.show_levels {
                let outer_bottom = egui::Frame::NONE.fill(theme::pal().well).inner_margin(egui::Margin::same(0));
                let pane_frame = egui::Frame::NONE
                    .fill(ui.visuals().panel_fill)
                    .stroke(Stroke::new(m.line_width, theme::pal().well))
                    .inner_margin(egui::Margin::symmetric(8, 4));
                // Every frame resizes by dragging its edge, as in Audition.
                egui::Panel::bottom("workbench-bottom")
                    .frame(outer_bottom)
                    .resizable(true)
                    .default_size(m.workbench_bottom_height)
                    .size_range(m.workbench_bottom_height * 0.5..=m.workbench_bottom_height * 4.0)
                    .show(ui, |ui| {
                        egui::Panel::right("workbench-selview")
                            .frame(pane_frame)
                            .resizable(true)
                            .default_size(m.workbench_selection_width)
                            .size_range(m.workbench_selection_width * 0.6..=m.workbench_selection_width * 3.0)
                            .show(ui, |ui| {
                                self.workbench_selection_view(ui);
                            });
                        egui::CentralPanel::default().frame(pane_frame).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Levels").strong().color(theme::pal().text));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    self.input_strip(ui);
                                });
                            });
                            self.meters.panel(ui);
                        });
                    });
            }

            let transport_frame = egui::Frame::NONE
                .fill(ui.visuals().panel_fill)
                .stroke(Stroke::new(m.line_width, theme::pal().well))
                .inner_margin(egui::Margin::symmetric(8, 2));
            egui::Panel::bottom("workbench-transport").frame(transport_frame).exact_size(m.workbench_transport_height).show(ui, |ui| {
                self.workbench_transport_bar(ui);
            });

            egui::CentralPanel::default().frame(egui::Frame::NONE.fill(ui.visuals().panel_fill)).show(ui, |ui| {
                if studio && self.workbench_center_tab == WorkbenchCenterTab::Mixer && v1::offered(Feature::Multitrack) {
                    self.mixer.show(ui, self.mtv.mt.as_mut().map(|mt| &mut mt.session));
                    self.mtv.sync_live_playback();
                } else if self.cdv.show {
                    let current = self.editor.as_ref().map(|e| e.history.current().clone());
                    let (name, sessions) = (self.doc.as_ref().map(|d| d.name()).unwrap_or_default(), self.sessions.path.clone());
                    self.cdv.ui(ui, current, &name, &sessions);
                } else if self.mtv.show {
                    let open_files = self.mt_open_file_entries();
                    self.mtv.ui(ui, self.doc.as_ref(), &open_files, self.settings.snap.enabled);
                } else {
                    egui::Panel::top("workbench-wave-nav").show(ui, |ui| self.navigator(ui));
                    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
                        self.editor(ui);
                    });
                    if self.spectral_dirty && !ui.ctx().input(|i| i.pointer.any_down()) {
                        self.save_spectral_now();
                    }
                }
            });
        });
    }
}
