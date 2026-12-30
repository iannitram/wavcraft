//! Workbench toolbar view switcher, tool selector, and transport/edit buttons.

use crate::app::*;

impl WaveApp {
    /// Render the left-aligned view switcher, tool toggles, snap/spectral/metronome, and undo/save buttons.
    pub(in crate::app) fn workbench_toolbar_left(
        &mut self,
        ui: &mut egui::Ui,
        labels: Vec<(Tool, String)>,
        chosen_action: &mut Option<ActionId>,
        run_save: &mut bool,
        toggle_spectral: &mut bool,
    ) {
        let wave_on = !self.mtv.show && !self.cdv.show;
        if view_toggle(ui, wave_on, ViewIcon::Waveform, "Waveform", "Waveform Editor").clicked() {
            self.mtv.show = false;
            self.cdv.show = false;
            self.workbench_center_tab = WorkbenchCenterTab::Editor;
        }
        if v1::offered(Feature::Multitrack) && view_toggle(ui, self.mtv.show, ViewIcon::Multitrack, "Multitrack", "Multitrack Editor").clicked() {
            // As in Audition: with no session open, Multitrack asks for a new one first.
            if self.mtv.mt.is_none() {
                self.mtv.open_dialog();
            } else {
                self.mtv.show = true;
                self.cdv.show = false;
                self.workbench_center_tab = WorkbenchCenterTab::Editor;
            }
        }
        ui.separator();
        if self.mtv.show {
            // The Multitrack Editor's tools: Move (V), Razor (R), Slip (Y), Time Selection (T), Marquee.
            if workbench_toggle(ui, self.mtv.tool == MtTool::Move, "Move (V)", "Move Tool: drag clips in time and between tracks").clicked() {
                self.mtv.tool = MtTool::Move;
            }
            if workbench_toggle(ui, self.mtv.tool == MtTool::Razor, "Razor (R)", "Razor Tool: click a clip to split (Shift+click splits all tracks)")
                .clicked()
            {
                self.mtv.tool = MtTool::Razor;
            }
            if workbench_toggle(ui, self.mtv.tool == MtTool::Slip, "Slip (Y)", "Slip Tool: drag inside a clip to shift its audio offset").clicked() {
                self.mtv.tool = MtTool::Slip;
            }
            if workbench_toggle(ui, self.mtv.tool == MtTool::TimeSelection, "Time Selection (T)", "Time Selection Tool: drag to select time")
                .clicked()
            {
                self.mtv.tool = MtTool::TimeSelection;
            }
            if workbench_toggle(ui, self.mtv.tool == MtTool::Marquee, "Marquee", "Marquee Tool: drag a box across tracks to select clips and time")
                .clicked()
            {
                self.mtv.tool = MtTool::Marquee;
            }
        } else {
            for (tool, label) in labels {
                if self.tool_fits_face(tool) && workbench_toggle(ui, self.tool == tool, &label, "Select editor tool").clicked() {
                    self.tool = tool;
                }
            }
        }
        if self.tool == Tool::Marquee {
            let (mut hz, mut ms) = (self.feather_hz, self.feather_ms);
            let a = ui.add(egui::DragValue::new(&mut hz).range(0.0..=12_000.0).suffix(" Hz"));
            let b = ui.add(egui::DragValue::new(&mut ms).range(0.0..=5_000.0).suffix(" ms"));
            if a.changed() || b.changed() {
                (self.feather_hz, self.feather_ms) = (hz, ms);
                if let Some((band, _)) = self.band.as_mut() {
                    (band.feather_hz, band.feather_ms) = (hz, ms);
                }
            }
        }
        ui.separator();
        let snap_on = self.settings.snap.enabled;
        if workbench_toggle(ui, snap_on, "Snap", "Toggle snapping (S)").clicked() {
            self.settings.snap.enabled = !snap_on;
            let _ = self.save_settings();
        }
        let spec_on = self.panels.is_shown("spectral");
        if self.face == settings::Face::Studio && workbench_toggle(ui, spec_on, "Spectral", "Toggle Spectral Frequency Display (Shift+D)").clicked() {
            *toggle_spectral = true;
        }
        let mut metro = self.player.metronome();
        if workbench_toggle(ui, metro.on, "Metronome", "Toggle metronome click during playback").clicked() {
            metro.on = !metro.on;
            self.set_metronome(metro);
        }
        ui.separator();
        let can_undo = self.editor.is_some() || (self.mtv.show && self.mtv.mt.is_some());
        if ui.add_enabled(can_undo, egui::Button::new("Undo").small()).on_hover_text("Undo (Ctrl+Z)").clicked() {
            *chosen_action = Some(ActionId::Undo);
        }
        if ui.add_enabled(can_undo, egui::Button::new("Redo").small()).on_hover_text("Redo (Ctrl+Shift+Z)").clicked() {
            *chosen_action = Some(ActionId::Redo);
        }
        let can_save = self.editor.is_some() || (self.mtv.show && self.mtv.mt.is_some());
        if ui.add_enabled(can_save, egui::Button::new("Save").small()).on_hover_text("Save (Ctrl+S)").clicked() {
            *run_save = true;
        }
    }
}
