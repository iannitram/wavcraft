//! Selection/View panel grid, box confirmation handler, and scrubbable time box widget.

use crate::app::*;

impl WaveApp {
    /// Window › Selection/View panel: begin, end and duration of the selection and of the visible
    /// view, in the chosen format. Type a value and press Enter (or leave the box) to apply it.
    pub(in crate::app) fn selection_view_panel(&mut self, ui: &mut egui::Ui) {
        let (frames, rate) = self.doc.as_ref().map_or((0, 0), |d| (d.frames(), d.sample_rate()));
        let width = self.editor_width.max(1.0);
        let (vs, ve) = (self.view.start.round() as usize, (self.view.end(width).round() as usize).min(frames));
        let (ss, se) = (self.selection.start(), self.selection.end());
        let values =
            [("sel_start", ss), ("sel_end", se), ("sel_len", se - ss), ("view_start", vs), ("view_end", ve), ("view_len", ve.saturating_sub(vs))];
        let mut committed = None;
        egui::Grid::new("selection_view").num_columns(4).show(ui, |ui| {
            ui.label("");
            ui.strong("Begin");
            ui.strong("End");
            ui.strong("Duration");
            ui.end_row();
            for (row, label) in [(0, "Selection"), (3, "View")] {
                ui.label(label);
                for (name, value) in &values[row..row + 3] {
                    if let Some(frame) = self.time_box(ui, name, *value, rate) {
                        committed = Some((*name, frame));
                    }
                }
                ui.end_row();
            }
        });
        let Some((name, frame)) = committed else { return };
        if self.doc.is_none() {
            return;
        }
        self.apply_panel_box(name, frame, frames, width);
    }

    /// Applies a confirmed Selection/View box (`sel_start`, `sel_end`, `sel_len`, `view_start`,
    /// `view_end`, `view_len`) with the Selection and view methods; a selection box halts play.
    /// The panel and the `SELBOX` control verb both call it, so both behave the same.
    pub(in crate::app) fn apply_panel_box(&mut self, name: &str, frame: usize, frames: usize, width: f32) {
        match name {
            "sel_start" => self.selection = self.selection.with_start(frame, frames),
            "sel_end" => self.selection = self.selection.with_end(frame, frames),
            "sel_len" => self.selection = self.selection.with_len(frame, frames),
            "view_start" => self.view.set_start(frame, width, frames),
            "view_end" => self.view.set_end(frame, width, frames),
            _ => self.view.set_duration(frame, width, frames),
        }
        if name.starts_with("sel") {
            self.halt_play();
        }
    }

    /// One text box of the Selection/View panel. Shows `value` formatted until it is clicked into;
    /// returns the frame typed when Enter is pressed or the box is left (Escape drops the text).
    pub(in crate::app) fn time_box(&mut self, ui: &mut egui::Ui, name: &'static str, value: usize, rate: u32) -> Option<usize> {
        let editing = matches!(&self.panel_edit, Some((n, _)) if *n == name);
        if !editing {
            // Shown as text: a click starts typing, a drag across the digits scrubs (A105).
            let shown = self.time_format.format_with(value, rate, &self.tempo);
            let r = ui.add(egui::Label::new(egui::RichText::new(&shown).monospace()).sense(egui::Sense::click_and_drag()));
            let r = r.on_hover_text("Click to type; drag up or down across a digit group to scrub");
            if r.clicked() && rate != 0 {
                self.panel_edit = Some((name, shown.clone()));
            }
            return if rate == 0 { None } else { self.scrub_drag(&r, name, &shown, value, rate) };
        }
        let mut text = self.panel_edit.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
        let r =
            ui.add(egui::TextEdit::singleline(&mut text).desired_width(theme::metrics().text_field_standard_width).font(egui::TextStyle::Monospace));
        if r.changed() {
            self.panel_edit = Some((name, text.clone()));
        }
        if !r.has_focus() && !r.lost_focus() {
            r.request_focus();
        }
        if !r.lost_focus() {
            return None;
        }
        let escaped = ui.input(|i| i.key_pressed(Key::Escape));
        self.panel_edit = None;
        if escaped || rate == 0 {
            return None;
        }
        match self.time_format.parse_with(&text, rate, &self.tempo) {
            Some(frame) if self.time_format.format_with(frame, rate, &self.tempo) != self.time_format.format_with(value, rate, &self.tempo) => {
                Some(frame)
            }
            Some(_) => None,
            None => {
                self.error = Some(format!("\"{text}\" is not a time in the {} format", self.time_format.menu()));
                None
            }
        }
    }
}
