//! Effect dialog UI and live effect preview lifecycle.

use crate::app::*;

impl WaveApp {
    /// Draw the effect dialog, if up, and carry out its answer.
    pub(in crate::app) fn effect_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.effect_dialog.as_mut() else { return };
        dialog.io_channels = self.doc.as_ref().map_or(2, |d| d.channels());
        match dialog.show(ctx, self.rack.preset_store()) {
            Some(Answer::Preview) => {
                if let Err(why) = self.start_preview() {
                    self.error = Some(why);
                }
            }
            Some(Answer::TogglePreview) => {
                if let Err(why) = self.toggle_effect_preview() {
                    self.error = Some(why);
                }
            }
            Some(Answer::SelectEntireFile) => self.select_entire_file(),
            Some(answer) => {
                let _ = self.finish_effect_dialog(answer == Answer::Ok, ctx);
            }
            None => {}
        }
        // The live preview follows the dialog: the button says whether one runs, and each changed
        // setting goes to the worker once. Values are taken every frame, so a start sends only later changes.
        let running = self.effect_preview.is_some();
        if let Some(dialog) = self.effect_dialog.as_mut() {
            dialog.preview_on = running;
            let changed = dialog.take_changed_values();
            if let (Some(values), Some(preview)) = (changed, self.effect_preview.as_ref()) {
                preview.set_params(values);
            }
            if let (Some(power), Some(preview)) = (dialog.take_changed_power(), self.effect_preview.as_ref()) {
                preview.set_bypass(!power);
            }
        }
        // The preview loops while the dialog is up.
        if self.previewing && !self.player.is_playing() {
            let _ = self.start_preview();
        }
        if self.previewing {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Play a short loop of the open Generate dialog's sound through the player (f21). The file
    /// is put back by [`WaveApp::end_preview`] when the dialog closes. Returns the preview's
    /// length in frames.
    pub(in crate::app) fn start_preview(&mut self) -> Result<usize, String> {
        let Some(dialog) = self.effect_dialog.as_ref().filter(|d| d.generator) else { return Err("no generator dialog is open".to_string()) };
        let Some(doc) = self.doc.as_ref() else { return Err("no file is open".to_string()) };
        if self.rec.is_active() {
            return Err("stop recording to preview".to_string());
        }
        let g = wavcraft_core::generate::all()[usize::from(dialog.index)];
        wavcraft_core::generate::validate(g, &dialog.values)?;
        let rate = doc.sample_rate();
        let secs = g.duration(&dialog.values).min(PREVIEW_SECONDS);
        let frames = (secs * f64::from(rate)).round() as usize;
        let channels = wavcraft_core::generate::render(g, &dialog.values, rate, doc.channels().max(1), frames, PREVIEW_SEED);
        let preview = wavcraft_core::AudioBuffer { sample_rate: rate, channels };
        let state = wavcraft_core::Document::from_buffer(preview).map_err(|e| e.to_string())?.state;
        self.set_audio(Some(state));
        self.player.play(0, frames);
        self.previewing = true;
        Ok(frames)
    }

    /// Stop the effect dialog's live preview, if one runs, and take the monitor off the player.
    pub(in crate::app) fn stop_effect_preview(&mut self) {
        // Only a running preview clears the monitor: the slot also holds a recording's input monitor.
        if let Some(p) = self.effect_preview.take() {
            p.stop();
            let _ = self.player.set_monitor(None);
        }
    }

    /// Start the open effect dialog's live preview, or stop it when one runs. Returns whether a
    /// preview is now running. The document and its undo list are not touched.
    pub(in crate::app) fn toggle_effect_preview(&mut self) -> Result<bool, String> {
        if self.effect_preview.is_some() {
            self.stop_effect_preview();
            return Ok(false);
        }
        let Some(dialog) = self.effect_dialog.as_ref().filter(|d| !d.generator) else { return Err("no effect dialog is open".to_string()) };
        let Some(doc) = self.doc.as_ref() else { return Err("no file is open".to_string()) };
        if self.rec.is_active() {
            return Err("stop recording to preview".to_string());
        }
        let effect = dialog.effect();
        wavcraft_core::effects::validate(effect, &dialog.values)?;
        let channels = self.editor.as_ref().map_or(wavcraft_core::ChannelMask::ALL, |e| e.channels);
        let preview = crate::effect_preview::EffectPreview::start_at_rate(
            doc.state.clone(),
            effect,
            dialog.values.clone(),
            self.selection_range(),
            channels,
            self.player.device_rate(),
        )
        .map_err(|e| e.to_string())?;
        if let Err(why) = self.player.set_monitor(Some((preview.ring(), preview.out_rate()))) {
            preview.stop();
            return Err(why);
        }
        if !dialog.power() {
            preview.set_bypass(true);
        }
        self.effect_preview = Some(preview);
        Ok(true)
    }

    /// If an effect preview is running and the output device's sample rate changed underneath it,
    /// restart the preview at the new device rate so the monitor ring stays in step (E6.8).
    pub(in crate::app) fn restart_effect_preview_if_rate_changed(&mut self) {
        let device_rate = self.player.device_rate();
        let needs_restart = self.effect_preview.as_ref().is_some_and(|p| device_rate != 0 && p.out_rate() != device_rate);
        if !needs_restart {
            return;
        }
        self.stop_effect_preview();
        if let Err(why) = self.toggle_effect_preview() {
            log::warn!(target: "wavcraft", "effect preview stopped after output device rate changed to {device_rate} Hz: {why}");
        }
    }

    /// Stop a preview and give the player the open file back.
    pub(in crate::app) fn end_preview(&mut self) {
        if self.previewing {
            self.previewing = false;
            self.set_audio(self.doc.as_ref().map(|d| d.state.clone()));
        }
    }
}
