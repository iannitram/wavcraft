//! Clip Properties window on `MtView`.

use wavcraft_core::multitrack::soundcraft_model::Fade;
use wavcraft_core::multitrack::{ClipProps, MtError};

use wavcraft_core::i18n::tr;

use crate::dialog::{Buttons, Dialog};
use crate::theme;

use super::super::menu;
use super::super::state::{MtView, note};

impl MtView {
    /// The Clip Properties panel (f119): name, gain, tempo in BPM, beats and key. "Apply" writes
    /// them to the clip in the model. "Detect" (read the tempo from the audio) is not built yet.
    pub fn props_ui(&mut self, ctx: &egui::Context) {
        let (Some(mt), Some(f)) = (&mut self.mt, &mut self.props) else { return };
        let (mut apply, mut close) = (false, false);
        let cancelled = Dialog::new("Clip Properties").cancelable(ctx, |ui| {
            egui::Grid::new("clip-props").num_columns(2).show(ui, |ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut f.name);
                ui.end_row();
                ui.label("Gain");
                ui.add(egui::Slider::new(&mut f.gain, -60.0..=24.0).suffix(" dB").fixed_decimals(1));
                ui.end_row();
                ui.label("Fade In");
                ui.add(egui::DragValue::new(&mut f.fade_in_ms).speed(10.0).range(0.0..=60_000.0).suffix(" ms"));
                ui.end_row();
                ui.label("Fade Out");
                ui.add(egui::DragValue::new(&mut f.fade_out_ms).speed(10.0).range(0.0..=60_000.0).suffix(" ms"));
                ui.end_row();
                ui.label("State");
                ui.horizontal(|ui| {
                    ui.checkbox(&mut f.muted, "Muted");
                    ui.checkbox(&mut f.locked, "Lock in Time");
                });
                ui.end_row();
                ui.label("Original tempo");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut f.bpm).desired_width(theme::metrics().text_field_small_width).hint_text("BPM"));
                    ui.add_enabled(false, egui::Button::new("Detect")).on_disabled_hover_text("Detecting the tempo from the audio comes later");
                });
                ui.end_row();
                ui.label("Beats");
                ui.add(egui::TextEdit::singleline(&mut f.beats).desired_width(theme::metrics().text_field_small_width));
                ui.end_row();
                ui.label("Key");
                ui.add(
                    egui::TextEdit::singleline(&mut f.key).desired_width(theme::metrics().text_field_mid_width).hint_text("optional, e.g. A minor"),
                );
                ui.end_row();
            });
            match Buttons::default().confirm(tr("button.apply")).cancel(tr("button.close")).answer(ui) {
                Some(true) => apply = true,
                Some(false) => close = true,
                None => {}
            }
        });
        close |= cancelled;
        let mut failure = None;
        if apply {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            let num = |s: &str| -> Result<Option<f64>, MtError> {
                let s = s.trim();
                if s.is_empty() { Ok(None) } else { s.parse().map(Some).map_err(|_| MtError(format!("{s:?} is not a number"))) }
            };
            let r = num(&f.bpm).and_then(|bpm| {
                let beats = num(&f.beats)?;
                mt.set_clip_props(
                    f.track,
                    f.clip,
                    &ClipProps {
                        name: Some(f.name.clone()),
                        gain_db: Some(f.gain),
                        bpm: Some(bpm),
                        beats: Some(beats),
                        key: Some(Some(f.key.clone())),
                    },
                )
            });
            if r.is_ok() {
                let sr = f64::from(mt.rate().max(1));
                let fi = ((f64::from(f.fade_in_ms.max(0.0)) / 1000.0) * sr).round() as i64;
                let fo = ((f64::from(f.fade_out_ms.max(0.0)) / 1000.0) * sr).round() as i64;
                if let Some(clip) = mt.session.track_mut(f.track).and_then(|t| t.playlist_mut()).and_then(|p| p.clip_mut(f.clip)) {
                    clip.muted = f.muted;
                    clip.time_locked = f.locked;
                    clip.set_fade_in(Fade { len: fi, ..clip.fade_in });
                    clip.set_fade_out(Fade { len: fo, ..clip.fade_out });
                }
            }
            if self.undo.last().is_some_and(|s| s.matches(mt)) {
                self.undo.pop();
            }
            note(&mut failure, r);
        }
        self.message = failure;
        if close {
            self.props = None;
        }
        if apply {
            self.sync_live_playback();
        }
    }
}
