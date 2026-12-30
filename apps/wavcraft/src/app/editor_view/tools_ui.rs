//! Editor tools bar and panel visibility query.

use crate::app::*;

impl WaveApp {
    /// The tools bar above the editor: the pointer's tools with the current one marked, and the
    /// current tool's options (the Marquee/Lasso feather; the Select tool's right-click setting).
    pub(in crate::app) fn tools_bar(&mut self, ui: &mut egui::Ui) {
        let labels = tool_labels(&self.keymap, cfg!(target_os = "macos"));
        ui.horizontal(|ui| {
            if self.mtv.show {
                if ui.selectable_label(self.mtv.tool == MtTool::Move, "Move (V)").clicked() {
                    self.mtv.tool = MtTool::Move;
                }
                if ui.selectable_label(self.mtv.tool == MtTool::Razor, "Razor (R)").clicked() {
                    self.mtv.tool = MtTool::Razor;
                }
                if ui.selectable_label(self.mtv.tool == MtTool::Slip, "Slip (Y)").clicked() {
                    self.mtv.tool = MtTool::Slip;
                }
                if ui.selectable_label(self.mtv.tool == MtTool::TimeSelection, "Time Selection (T)").clicked() {
                    self.mtv.tool = MtTool::TimeSelection;
                }
                if ui.selectable_label(self.mtv.tool == MtTool::Marquee, "Marquee").clicked() {
                    self.mtv.tool = MtTool::Marquee;
                }
                return;
            }
            for (tool, label) in labels {
                if self.tool_fits_face(tool) && ui.selectable_label(self.tool == tool, label).clicked() {
                    self.tool = tool;
                }
            }
            ui.separator();
            if matches!(self.tool, Tool::Marquee | Tool::Lasso) {
                let (mut hz, mut ms) = (self.feather_hz, self.feather_ms);
                let a = ui
                    .add(egui::DragValue::new(&mut hz).range(0.0..=12_000.0).suffix(" Hz"))
                    .on_hover_text("Feather: soft edge above and below the band");
                let b = ui
                    .add(egui::DragValue::new(&mut ms).range(0.0..=5_000.0).suffix(" ms"))
                    .on_hover_text("Feather: soft edge before and after the time range");
                if a.changed() || b.changed() {
                    (self.feather_hz, self.feather_ms) = (hz, ms);
                    if let Some((band, _)) = self.band.as_mut() {
                        (band.feather_hz, band.feather_ms) = (hz, ms);
                    }
                    if let Some((lasso, _)) = self.lasso.as_mut() {
                        (lasso.feather_hz, lasso.feather_ms) = (hz, ms);
                    }
                }
            }
            if self.tool == Tool::Select {
                let mut menu = self.settings.right_click_menu;
                if ui
                    .checkbox(&mut menu, "Right-click opens a menu")
                    .on_hover_text("Off: right-click moves the nearest selection edge to the click")
                    .changed()
                {
                    self.settings.right_click_menu = menu;
                    match self.save_settings() {
                        Ok(()) => self.notice = None,
                        Err(e) => self.notice = Some(e),
                    }
                }
            }
        });
    }

    /// Whether an editor display (waveform, spectral) is drawn: shown, and not hidden by another
    /// panel being maximised.
    pub(in crate::app) fn editor_shows(&self, id: &str) -> bool {
        // The Podcast face draws the waveform only, whatever Studio has maximised, closed or shown.
        if self.face == settings::Face::Podcast {
            return id == "waveform";
        }
        match self.layout.maximized(&self.panels) {
            Some(m) if !panels::is_movable(m) => m == id || m == panels::EDITOR,
            Some(_) => false,
            None => self.panels.is_shown(id),
        }
    }
}
