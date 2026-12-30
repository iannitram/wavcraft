//! Edit Tempo, Insert Silence, and custom frame-rate dialogs plus silence insertion runner.

use crate::app::*;

impl WaveApp {
    /// View › Edit Tempo…: the tempo and time signature Bars and Beats counts by, kept for this file.
    pub(in crate::app) fn tempo_dialog(&mut self, ctx: &egui::Context) {
        let Some((bpm, meter)) = self.tempo_dialog.as_mut() else { return };
        let (mut choice, mut in_meter) = (None, false);
        let cancelled = Dialog::new("Edit Tempo").cancelable(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Tempo (beats a minute):");
                ui.text_edit_singleline(bpm);
            });
            ui.horizontal(|ui| {
                ui.label("Time signature (e.g. 4/4):");
                let r = ui.text_edit_singleline(meter);
                in_meter = crate::dialog::has_keyboard(ui, r.id);
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    choice = Some(true);
                }
            });
            choice = Buttons::ok_cancel().enter(in_meter).answer(ui).or(choice);
        });
        if cancelled {
            choice = Some(false);
        }
        match choice {
            Some(true) => {
                let Some((bpm, meter)) = self.tempo_dialog.take() else { return };
                let parsed = bpm.trim().parse::<f64>().ok().zip(Tempo::parse_meter(&meter)).and_then(|(b, (n, d))| Tempo::new(b, n, d));
                match parsed {
                    Some(t) => self.set_tempo(t),
                    None => self.error = Some("Edit Tempo: a tempo from 20 to 400 and a time signature such as 4/4 or 6/8".to_string()),
                }
            }
            Some(false) => self.tempo_dialog = None,
            None => {}
        }
    }

    /// Insert › Silence…: a length in the chosen time format, inserted at the cursor on every channel.
    pub(in crate::app) fn insert_silence_dialog(&mut self, ctx: &egui::Context) {
        let time_format = self.time_format;
        let Some(text) = self.insert_silence.as_mut() else { return };
        let mut choice = None;
        let cancelled = Dialog::new(tr("dialog.insert_silence")).cancelable(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(format!("Duration ({}):", time_format.menu()));
                let r = ui.text_edit_singleline(text);
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    choice = Some(true);
                }
                r.request_focus();
            });
            choice = Buttons::ok_cancel().enter(true).answer(ui).or(choice);
        });
        if cancelled {
            choice = Some(false);
        }
        match choice {
            Some(true) => {
                let rate = self.editor.as_ref().map_or(0, |e| e.history.current().sample_rate());
                let frames = self.insert_silence.take().and_then(|t| self.time_format.parse_with(&t, rate, &self.tempo)).filter(|f| *f > 0);
                let Some(frames) = frames else {
                    self.error = Some(format!("Insert Silence: type a length above 0 in the {} format", self.time_format.menu()));
                    return;
                };
                self.run_insert_silence(frames as u64, ctx);
            }
            Some(false) => self.insert_silence = None,
            None => {}
        }
    }

    /// The custom frame rate dialog: a whole number of frames a second, 2 to 1000.
    pub(in crate::app) fn custom_fps_dialog(&mut self, ctx: &egui::Context) {
        let Some(text) = self.custom_fps_dialog.as_mut() else { return };
        let mut choice = None;
        let cancelled = Dialog::new(tr("dialog.frame_rate")).cancelable(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Frames per second (2 to 1000):");
                let r = ui.text_edit_singleline(text);
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    choice = Some(true);
                }
                r.request_focus();
            });
            choice = Buttons::ok_cancel().enter(true).answer(ui).or(choice);
        });
        if cancelled {
            choice = Some(false);
        }
        match choice {
            Some(true) => {
                let typed = self.custom_fps_dialog.take().unwrap_or_default();
                match typed.trim().parse::<u32>().ok().and_then(wavcraft_core::smpte::SmpteRate::custom) {
                    Some(r) => self.set_time_format(TimeFormat::Custom(r.nominal() as u16)),
                    None => self.error = Some("Custom frame rate: type a whole number from 2 to 1000".to_string()),
                }
            }
            Some(false) => self.custom_fps_dialog = None,
            None => {}
        }
    }

    /// Validate and insert `frames` of silence at the cursor.
    pub(in crate::app) fn run_insert_silence(&mut self, frames: u64, ctx: &egui::Context) -> Option<String> {
        if let Some(why) = self.edit_lock() {
            return Some(why.to_string());
        }
        if self.running.is_some() || self.saving.is_some() {
            return Some("wait for the background job or the save to finish".to_string());
        }
        let at = self.selection.start() as u64;
        let editor = self.editor.as_mut()?;
        let rate = editor.history.current().sample_rate();
        // The 24-hour cap, whichever way the length was typed.
        if let Err(why) = silence_frames(frames as f64 / f64::from(rate.max(1)), rate) {
            self.error = Some(why.clone());
            return Some(why);
        }
        match editor.insert_silence(at, frames) {
            Ok(out) => {
                self.selection = Selection { anchor: out.selection.start as usize, head: out.selection.end as usize };
                self.notice = out.message;
                self.error = None;
                if out.doc_changed {
                    self.rebuild(ctx);
                }
                None
            }
            Err(e) => {
                let why = format!("Insert Silence: {e}");
                self.error = Some(why.clone());
                Some(why)
            }
        }
    }
}
