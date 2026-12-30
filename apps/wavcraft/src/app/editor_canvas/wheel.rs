//! Mouse-wheel and trackpad pinch zoom/scroll navigation and playback auto-scroll.

use crate::app::*;

impl WaveApp {
    /// Handle mouse wheel and trackpad pinch zoom/scroll inside the editor, plus auto-scroll.
    pub(in crate::app) fn editor_handle_wheel(&mut self, ui: &egui::Ui, response: &egui::Response, ec: &EditorCtx) {
        if let Some(pointer) = ui.input(|i| i.pointer.hover_pos()).filter(|p| ec.full.contains(*p) && ui.rect_contains_pointer(ec.full)) {
            let input = wheel_input(ui);
            let pinch: f32 = ui.input(|i| i.events.iter().map(|e| if let egui::Event::Zoom(f) = e { *f } else { 1.0 }).product());
            let x = pointer.x - ec.rect.left();
            let zone = if ec.over_freq_ruler(pointer) {
                wheel::WheelZone::FreqRuler
            } else if ec.amp_col.contains(pointer) {
                wheel::WheelZone::AmpRuler
            } else if ec.ruler_rect.contains(pointer) {
                wheel::WheelZone::TimeRuler
            } else if ec.spectrum_zone.is_some_and(|a| a.contains(pointer)) {
                wheel::WheelZone::Spectral
            } else {
                wheel::WheelZone::Waveform
            };
            let freq_zoom = |app: &mut WaveApp, factor: f32| {
                let (t, _) = ec.lane_at(pointer.y);
                let axis = app.freq_axis().zoom_at(1.0 / factor, t, ec.rate);
                spectral::set_axis(&mut app.params, &mut app.spectrum, axis, ec.rate);
            };
            if pinch.is_finite() && pinch > 0.0 && pinch != 1.0 {
                if zone == wheel::WheelZone::FreqRuler {
                    freq_zoom(self, pinch);
                } else {
                    self.view.zoom_at(f64::from(pinch), x, ec.width, ec.frames);
                }
            }
            if !input.is_empty() {
                match wheel::action(zone, input.mods, input.notches, input.sideways, self.settings.zoom_factor) {
                    wheel::WheelAction::ZoomTime(f) => {
                        let playhead = if self.player.is_playing() { self.player.position() as f64 } else { self.selection.start() as f64 };
                        let swap = input.mods.ctrl && zone == wheel::WheelZone::TimeRuler;
                        let at = if self.settings.wheel_zoom_playhead != swap { self.view.x_of(playhead) } else { x };
                        self.view.zoom_at(f, at.clamp(0.0, ec.width), ec.width, ec.frames);
                    }
                    wheel::WheelAction::ScrollTime(share) => {
                        if self.transport.mode != Mode::Stopped {
                            self.transport.auto_scroll = false;
                        }
                        self.view.scroll_by(share * ec.width, ec.width, ec.frames);
                    }
                    wheel::WheelAction::ZoomAmplitude(f) => self.amp_zoom.by(f),
                    wheel::WheelAction::ZoomFrequency(f) => freq_zoom(self, f),
                    wheel::WheelAction::FreqScale(n) => {
                        let mut axis = self.freq_axis();
                        match (axis.log, axis.partial, n > 0.0) {
                            (false, _, true) => (axis.log, axis.partial) = (true, true),
                            (true, true, true) => axis.partial = false,
                            (true, false, false) => axis.partial = true,
                            (true, true, false) => (axis.log, axis.partial) = (false, false),
                            _ => {}
                        }
                        spectral::set_axis(&mut self.params, &mut self.spectrum, axis, ec.rate);
                    }
                    _ => {}
                }
            }
        }
        if self.transport.mode == Mode::Playing {
            if let Some(follow) = self.follow_mode()
                && !response.is_pointer_button_down_on()
            {
                transport::follow_view(follow, &mut self.view, self.player.position() as f64, ec.width, ec.frames);
            }
        } else if self.player.is_playing() && !self.previewing && !response.is_pointer_button_down_on() {
            self.view.reveal(self.player.position() as f64, ec.width, ec.frames);
        }
        self.view.clamp(ec.width, ec.frames);
    }
}
