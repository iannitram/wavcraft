//! Workbench left sidebar panes, favorites list, and selection/view readout.

use crate::app::*;

impl WaveApp {
    /// Render the stacked two-pane left workbench sidebar.
    pub(in crate::app) fn workbench_left_panel(&mut self, ui: &mut egui::Ui) {
        let total_h = ui.available_height();
        let top_h = (total_h * 0.42).max(theme::metrics().float_min_height);
        // Top-left pane: Files | History | Favorites. Its bottom edge drags to share the column with
        // the pane below, as every frame in Audition resizes.
        let min_h = theme::metrics().float_min_height;
        egui::Panel::top("workbench-left-top")
            .frame(egui::Frame::NONE)
            .resizable(true)
            .default_size(top_h)
            .size_range(min_h..=(total_h - min_h).max(min_h))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if workbench_tab(ui, self.workbench_left_top == WorkbenchLeftTop::Files, "Files").clicked() {
                        self.workbench_left_top = WorkbenchLeftTop::Files;
                    }
                    if workbench_tab(ui, self.workbench_left_top == WorkbenchLeftTop::History, "History").clicked() {
                        self.workbench_left_top = WorkbenchLeftTop::History;
                    }
                    if workbench_tab(ui, self.workbench_left_top == WorkbenchLeftTop::Favorites, "Favorites").clicked() {
                        self.workbench_left_top = WorkbenchLeftTop::Favorites;
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt("workbench-left-top-scroll").auto_shrink([false, false]).show(ui, |ui| {
                    match self.workbench_left_top {
                        WorkbenchLeftTop::Files => self.files_panel(ui),
                        WorkbenchLeftTop::History => self.history_panel(ui),
                        WorkbenchLeftTop::Favorites => self.workbench_favorites_panel(ui),
                    }
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.workbench_left_bottom_pane(ui));
    }

    /// The bottom-left pane of the workbench layout: Effects Rack (first/default) | Markers | Properties | Match | Check.
    pub(in crate::app) fn workbench_left_bottom_pane(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (WorkbenchLeftBottom::Rack, "Effects Rack"),
                (WorkbenchLeftBottom::Markers, "Markers"),
                (WorkbenchLeftBottom::Properties, "Properties"),
                (WorkbenchLeftBottom::Match, "Match Loudness"),
                (WorkbenchLeftBottom::Findings, "Episode Check"),
            ] {
                if workbench_tab(ui, self.workbench_left_bottom == tab, label).clicked() {
                    self.workbench_left_bottom = tab;
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().id_salt("workbench-left-bottom-scroll").auto_shrink([false, false]).show(ui, |ui| {
            match self.workbench_left_bottom {
                WorkbenchLeftBottom::Rack => {
                    if self.mtv.show {
                        self.mtv.rack_ui(ui);
                    } else {
                        let can_apply = self.editor.is_some() && self.saving.is_none() && self.running.is_none();
                        let playing = self.player.is_playing();
                        self.rack.show(ui, playing, playing || self.doc.is_some(), can_apply);
                    }
                }
                WorkbenchLeftBottom::Markers => self.markers_panel(ui),
                WorkbenchLeftBottom::Properties => self.properties_panel(ui),
                WorkbenchLeftBottom::Match => self.match_panel(ui),
                WorkbenchLeftBottom::Findings => self.panel_body("findings", ui),
            }
        });
    }

    /// Render the Favorites list inside the left workbench sidebar.
    pub(in crate::app) fn workbench_favorites_panel(&mut self, ui: &mut egui::Ui) {
        let sel = self.selection_range();
        let mut chosen = None;
        for f in menus::FAVORITES {
            let Some(a) = menus::favorite_action(f) else { continue };
            let enabled = self.editor.as_ref().is_some_and(|e| e.enabled(a.id, &sel)) && self.saving.is_none() && self.running.is_none();
            if ui.add_enabled(enabled, egui::Button::new(f.label).min_size(vec2(ui.available_width(), 0.0))).clicked() {
                chosen = Some(a.id);
            }
        }
        if let Some(id) = chosen {
            if let ActionId::Effect(i) = id {
                self.open_effect_dialog(i);
            } else {
                let _ = self.run_action(id, ui.ctx());
            }
        }
    }

    /// Render the Selection/View readout pane in the bottom workbench strip.
    pub(in crate::app) fn workbench_selection_view(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Selection/View").strong().color(theme::pal().text));
        if self.mtv.show {
            let (sel, (v0, v1)) = self.mtv.selection_and_view_secs();
            let (s0, s1) = sel.unwrap_or((self.mtv.playhead_secs(), self.mtv.playhead_secs()));
            let fmt = |secs: f64| {
                let s = secs.max(0.0);
                let mins = (s / 60.0).floor() as u64;
                format!("{mins}:{:06.3}", s - (mins as f64) * 60.0)
            };
            let accent = theme::pal().accent;
            egui::Grid::new("workbench-mt-selview").num_columns(4).show(ui, |ui| {
                ui.label("");
                ui.weak("Start");
                ui.weak("End");
                ui.weak("Duration");
                ui.end_row();
                ui.weak("Selection");
                ui.label(egui::RichText::new(fmt(s0)).monospace().color(accent));
                ui.label(egui::RichText::new(fmt(s1)).monospace().color(accent));
                ui.label(egui::RichText::new(fmt((s1 - s0).max(0.0))).monospace().color(accent));
                ui.end_row();
                ui.weak("View");
                ui.label(egui::RichText::new(fmt(v0)).monospace().color(accent));
                ui.label(egui::RichText::new(fmt(v1)).monospace().color(accent));
                ui.label(egui::RichText::new(fmt((v1 - v0).max(0.0))).monospace().color(accent));
                ui.end_row();
            });
        } else {
            self.selection_view_panel(ui);
        }
    }
}
