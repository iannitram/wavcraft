//! Tempo persistence, hover readout, and state formatting helpers for `WaveApp`.

use crate::app::*;

impl WaveApp {
    /// Remember `tempo` for the file at `path`.
    pub(in crate::app) fn keep_tempo(&mut self, path: &Path, tempo: Tempo) {
        self.settings.set_tempo_for(path, tempo);
        if let Some(file) = &self.settings_path
            && let Err(e) = self.settings.save(file)
        {
            log::warn!(target: "wavcraft", "could not save the tempo to {}: {e}", file.display());
        }
    }

    /// The stored sample at `frame` of channel `ch` in the current step.
    pub(in crate::app) fn sample_at(&self, ch: usize, frame: usize) -> Option<f32> {
        let state = self.editor.as_ref()?.history.current();
        let mut one = [0.0f32];
        (state.read(ch, frame as u64, &mut one).ok()? == 1).then_some(one[0])
    }

    /// The readout for editor pixel (`x`, `y`) from the editor's top-left corner: what `HOVER` answers.
    pub(in crate::app) fn hover_at(&self, x: f32, y: f32) -> String {
        let (Some(layout), Some(doc)) = (&self.editor_layout, &self.doc) else { return "ERR no file is shown yet".to_string() };
        let rate = doc.sample_rate();
        match Readout::at(layout, &self.view, &self.params, rate, doc.frames(), x, y) {
            None => "OK pane=outside".to_string(),
            Some(r) => {
                let ch = r.channel().map_or_else(|| "-".to_string(), |c| c.to_string());
                let (pane, extra) = match r.pane {
                    readout::Pane::Ruler => ("ruler", String::new()),
                    readout::Pane::Outside => ("outside", String::new()),
                    readout::Pane::Wave { channel, amplitude } => {
                        let db = readout::dbfs(amplitude).map_or_else(|| "-inf".to_string(), |d| format!("{d:.2}"));
                        let sample = channel.and_then(|ch| self.sample_at(ch, r.frame)).map_or_else(|| "-".to_string(), |v| format!("{v:.6}"));
                        ("wave", format!(" amp={amplitude:.4} dbfs={db} sample={sample}"))
                    }
                    readout::Pane::Spectrum { hz, .. } => ("spectrum", format!(" hz={hz:.1}")),
                };
                format!("OK pane={pane} channel={ch} frame={} time={}{extra}", r.frame, wavcraft_core::view::format_time(r.frame, rate))
            }
        }
    }

    /// The last operation and how long it took, for STATE (A327).
    pub(in crate::app) fn op_state(&self) -> String {
        match &self.last_op {
            Some((what, took)) => format!(" last_op={} last_op_ms={}", what.replace(' ', "_"), took.as_millis()),
            None => " last_op=- last_op_ms=0".to_string(),
        }
    }

    /// The `STATE` fields for the screen (f76): scale, the window rectangle and the primary
    /// monitor in physical pixels, and how start-up placed the window.
    pub(in crate::app) fn window_state(&self, ctx: &egui::Context) -> String {
        let r = |r: Option<display::PxRect>| r.map_or_else(|| "-".to_string(), |r| r.to_text());
        format!(
            "pixels_per_point={:.3} window={} primary={} monitors={} startup={}",
            ctx.pixels_per_point(),
            r(self.keeper.info.rect),
            r(self.keeper.info.primary),
            self.keeper.info.monitors,
            self.keeper.startup.name(),
        )
    }

    /// `frame` in the chosen time format at the open file's rate.
    pub(in crate::app) fn fmt_time(&self, frame: usize) -> String {
        self.time_format.format_with(frame, self.doc.as_ref().map_or(0, |d| d.sample_rate()), &self.tempo)
    }
}
