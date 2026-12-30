//! Menu-bar transport buttons and metronome controls for non-Workbench layouts.

use crate::app::*;

impl WaveApp {
    /// Renders play/record/metronome controls in the top menu bar.
    pub(in crate::app) fn top_menu_transport(&mut self, ui: &mut egui::Ui) {
        if self.settings.layout_style != settings::LayoutStyle::Workbench {
            let label = if self.player.is_playing() {
                menus::bar::STOP.label()
            } else if self.transport.mode == Mode::Paused {
                menus::bar::RESUME.label()
            } else {
                menus::bar::PLAY.label()
            };
            let playable = self.doc.is_some() || self.mtv.show || self.player.is_playing();
            if ui.add_enabled(playable && !self.rec.is_active(), egui::Button::new(label)).on_hover_text("Space").clicked() {
                self.toggle_play();
            }
            if self.rec.is_active() {
                if ui.button(menus::bar::STOP_RECORDING.label()).clicked() {
                    self.finish_recording(true, ui.ctx());
                }
                let label = if self.rec.is_paused() { menus::bar::RESUME_RECORDING.label() } else { menus::bar::PAUSE_RECORDING.label() };
                if ui.button(label).on_hover_text("Space").clicked() {
                    self.rec.set_paused(!self.rec.is_paused());
                }
            } else if self.rec.is_armed() {
                if ui.button(menus::bar::CANCEL_TIMED_RECORDING.label()).clicked() {
                    self.rec.disarm();
                }
            } else if ui
                .add_enabled(self.opening.is_none() && self.saving.is_none(), egui::Button::new(menus::bar::RECORD.label()))
                .on_hover_text("New Recording (Shift+Space records at once with the last settings)")
                .clicked()
            {
                self.rec.dialog = Some(self.rec.start_format(self.rec.device_channels()));
            }
            let mut m = self.player.metronome();
            let mut changed = ui
                .menu_checkbox(&mut m.on, menus::bar::METRONOME.label())
                .on_hover_text("A click on each beat of the document's tempo, in the playback only")
                .changed();
            if m.on {
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut m.volume)
                            .range(0.0..=1.0)
                            .speed(0.01)
                            .fixed_decimals(2)
                            .prefix(menus::bar::METRONOME_VOLUME.label()),
                    )
                    .changed();
                changed |= ui.add(egui::DragValue::new(&mut m.count_in_bars).range(0..=16).suffix(menus::bar::METRONOME_COUNT_IN.label())).changed();
            }
            if changed {
                self.set_metronome(m);
            }
        }
    }
}
