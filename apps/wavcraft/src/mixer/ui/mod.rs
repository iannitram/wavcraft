//! Mixer panel egui rendering: channel strips, console fader, and vertical peak meter.

mod controls;
mod strip;

use soundcraft_model::{Session, TrackKind};

use crate::theme;

use super::model::MixerModel;
use super::strip::{master_id, track_ids};

/// Below this a fader reads "-inf" and a meter is empty.
pub const FLOOR_DB: f32 = -60.0;

impl MixerModel {
    /// The panel: full-height vertical mixing console strips per track plus the Master strip.
    pub fn show(&mut self, ui: &mut egui::Ui, session: Option<&mut Session>) {
        let Some(s) = session else {
            ui.label("No multitrack session. Make one with File > New > Multitrack Session; its tracks appear here.");
            return;
        };
        self.step(s);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
        let mut ids = track_ids(s);
        ids.extend(s.tracks.iter().filter(|t| t.kind == TrackKind::Aux).map(|t| t.id));
        ids.extend(master_id(s));
        let avail_h = ui.available_height().max(260.0);
        egui::Frame::NONE.fill(theme::pal().well).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
            egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(theme::metrics().space_xs, 0.0);
                ui.horizontal_top(|ui| {
                    for id in ids {
                        self.strip_ui(ui, s, id, avail_h - 10.0);
                    }
                });
            });
        });
    }
}
