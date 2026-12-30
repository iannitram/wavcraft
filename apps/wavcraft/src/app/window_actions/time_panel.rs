//! Selection text formatting, cursor go-to, Time panel UI, and digit-group scrubbing.

use crate::app::*;

impl WaveApp {
    /// The selection as `<start>-<end>` in the chosen format (STATE reports it).
    pub(in crate::app) fn selection_text(&self) -> String {
        format!("{}-{}", self.fmt_time(self.selection.start()), self.fmt_time(self.selection.end()))
    }

    /// Move the cursor to `frame` (kept inside the file), stop playing and bring it into view.
    pub(in crate::app) fn goto_frame(&mut self, frame: usize) {
        let total = self.doc.as_ref().map_or(0, Document::frames);
        let frame = frame.min(total);
        self.halt_play();
        self.selection = Selection::at(frame);
        let width = self.editor_width.max(1.0);
        if (frame as f64) < self.view.start || (frame as f64) > self.view.end(width) {
            let half = (self.view.end(width) - self.view.start) / 2.0;
            self.view.set_start((frame as f64 - half).max(0.0) as usize, width, total);
        }
    }

    /// Window › Time panel: the playhead (or, stopped, the cursor) as a large readout.
    pub(in crate::app) fn time_panel(&mut self, ui: &mut egui::Ui) {
        let frame = if self.playhead_live() { self.player.position() } else { self.selection.start() };
        let rate = self.doc.as_ref().map_or(0, Document::sample_rate);
        let text = self.time_format.format_with(frame, rate, &self.tempo);
        let mut jump = None;
        ui.horizontal(|ui| {
            ui.label("Time");
            if let Some(typed) = self.goto.as_mut() {
                // Go to Time: type a time in the chosen format, Enter moves the cursor, Escape drops it.
                let r = ui.add(
                    egui::TextEdit::singleline(typed)
                        .font(egui::FontId::monospace(theme::metrics().text_large))
                        .desired_width(theme::metrics().time_input_width),
                );
                if !r.has_focus() && !r.lost_focus() {
                    r.request_focus();
                }
                if r.lost_focus() {
                    if !ui.input(|i| i.key_pressed(Key::Escape)) {
                        match self.time_format.parse_with(typed, rate, &self.tempo) {
                            Some(f) => jump = Some(f),
                            None => self.error = Some(format!("\"{typed}\" is not a time in the {} format", self.time_format.menu())),
                        }
                    }
                    self.goto = None;
                }
            } else {
                let r = ui.add(
                    egui::Label::new(egui::RichText::new(&text).monospace().size(theme::metrics().text_large)).sense(egui::Sense::click_and_drag()),
                );
                let r = r.on_hover_text("Click to type a time; drag up or down across a digit group to scrub");
                if self.doc.is_some() {
                    if r.clicked() {
                        self.goto = Some(text.clone());
                    }
                    if let Some(f) = self.scrub_drag(&r, "time", &text, frame, rate) {
                        jump = Some(f);
                    }
                }
            }
            ui.label(self.time_format.menu());
        });
        if let Some(f) = jump {
            self.goto_frame(f);
        }
    }

    /// Dragging up or down across the digits of the time `text` shown in `r` steps the digit
    /// group under the pointer (A105). Returns the new frame when a step happened.
    pub(in crate::app) fn scrub_drag(&mut self, r: &egui::Response, name: &'static str, text: &str, value: usize, rate: u32) -> Option<usize> {
        let total = self.doc.as_ref().map_or(0, Document::frames);
        if r.drag_started() {
            let char_w = (r.rect.width() / text.chars().count().max(1) as f32).max(1.0);
            let x = r.interact_pointer_pos().map_or(0.0, |p| p.x - r.rect.left());
            let unit = self.time_format.unit_at_with(text, (x / char_w).floor().max(0.0) as usize, rate, &self.tempo);
            self.scrub = unit.map(|unit| Scrub { name, unit, pending: 0.0 });
        }
        if !r.dragged() {
            if r.drag_stopped() {
                self.scrub = None;
            }
            return None;
        }
        let scrub = self.scrub.as_mut().filter(|s| s.name == name)?;
        scrub.pending -= r.drag_delta().y;
        let steps = (scrub.pending / SCRUB_PX_PER_STEP).trunc();
        if steps == 0.0 {
            return None;
        }
        scrub.pending -= steps * SCRUB_PX_PER_STEP;
        let new = TimeFormat::scrub(value, steps as i64, scrub.unit, total);
        (new != value).then_some(new)
    }
}
