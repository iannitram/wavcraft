//! Microphone check lifecycle and dialog UI.

use crate::app::*;

impl WaveApp {
    /// `MICCHECK <seconds>`: listen, then answer the control channel with the numbers.
    pub(in crate::app) fn start_mic_check(&mut self, arg: &str, reply: std::sync::mpsc::Sender<String>) {
        let secs: f32 = if arg.is_empty() { 5.0 } else { arg.parse().unwrap_or(f32::NAN) };
        if !(0.1..=60.0).contains(&secs) {
            let _ = reply.send("ERR MICCHECK <seconds>, 0.1 to 60".to_string());
            return;
        }
        match self.begin_mic_check(secs, Some(reply.clone())) {
            Ok(()) => {}
            Err(e) => {
                let _ = reply.send(format!("ERR {e}"));
            }
        }
    }

    /// Start listening for `secs` (the dialog's button and `MICCHECK`).
    pub(in crate::app) fn begin_mic_check(&mut self, secs: f32, reply: Option<std::sync::mpsc::Sender<String>>) -> Result<(), String> {
        if self.mic.is_some() {
            return Err("a mic check is already listening".to_string());
        }
        self.mic = Some(MicCheck { started: std::time::Instant::now(), secs, reply: None });
        self.input.error = None;
        self.sync_input();
        if !self.input.is_open() {
            self.mic = None;
            return Err(self.input.error.clone().unwrap_or_else(|| "the input could not be opened".to_string()));
        }
        self.input.tap.reset_stats();
        if let Some(m) = self.mic.as_mut() {
            m.started = std::time::Instant::now();
            m.reply = reply;
        }
        let dialog = self.mic_dialog.get_or_insert(MicDialog { secs, result: None });
        dialog.secs = secs;
        Ok(())
    }

    /// Finish a mic check whose time is up.
    pub(in crate::app) fn poll_mic_check(&mut self) {
        let Some(m) = &self.mic else { return };
        if m.started.elapsed().as_secs_f32() < m.secs {
            return;
        }
        let stats = self.input.tap.stats();
        let source = self.input.source.clone();
        let m = self.mic.take();
        if let Some(reply) = m.as_ref().and_then(|m| m.reply.as_ref()) {
            let _ = reply.send(format!("OK seconds={:.1} {} source={}", m.as_ref().map_or(0.0, |m| m.secs), stats.line(), source.replace(' ', "_")));
        }
        if let Some(d) = self.mic_dialog.as_mut() {
            d.result = Some((stats, source));
        }
        self.sync_input();
    }

    /// Window › Mic Check…: listen for N seconds, then say how the level was.
    pub(in crate::app) fn mic_check_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.mic_dialog.take() else { return };
        let mut open = true;
        let mut start = false;
        let listening = self.mic.as_ref().map(|m| (m.started.elapsed().as_secs_f32(), m.secs));
        Dialog::new("Mic Check").window(ctx).open(&mut open).show(ctx, |ui| {
            ui.label("Speak or play at your normal level. Nothing is recorded.");
            ui.horizontal(|ui| {
                ui.label("Listen for");
                ui.add_enabled(listening.is_none(), egui::DragValue::new(&mut dialog.secs).range(1.0..=30.0).suffix(" s"));
                if ui.add_enabled(listening.is_none(), egui::Button::new("Start")).clicked() {
                    start = true;
                }
            });
            if let Some((t, total)) = listening {
                ui.add(egui::ProgressBar::new((t / total).clamp(0.0, 1.0)).text(format!("Listening… {:.0} s", (total - t).max(0.0).ceil())));
            } else if let Some(e) = &self.input.error {
                ui.colored_label(theme::pal().cursor, format!("Input unavailable: {e}"));
            }
            if let Some((stats, source)) = &dialog.result {
                ui.separator();
                let f = |v: f32| if v.is_finite() { format!("{v:.1} dBFS") } else { "-inf".to_string() };
                ui.label(format!("Source: {source}"));
                ui.label(format!("Peak: {}   Average: {}", f(stats.peak_db()), f(stats.average_db())));
                let v = stats.verdict();
                let colour = match v {
                    wavcraft_core::input_meter::Verdict::Ok => theme::pal().ok,
                    _ => theme::pal().cursor,
                };
                ui.colored_label(colour, v.advice());
            }
        });
        if start {
            let secs = dialog.secs;
            self.mic_dialog = Some(dialog);
            if let Err(e) = self.begin_mic_check(secs, None) {
                self.error = Some(format!("Mic check: {e}"));
            }
            return;
        }
        if open {
            self.mic_dialog = Some(dialog);
        }
    }
}
