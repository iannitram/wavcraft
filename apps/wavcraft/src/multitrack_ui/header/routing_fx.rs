//! Rows 3 and 4 of the pinned track header: I/O routing, FX summary, and Read automation toggle.

use wavcraft_core::mtrecord::FAKE_CHANNELS;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, BusId, Route, TrackId};

use crate::theme;

use super::super::state::{FrameActions, MtView};
use super::TrackHeaderInfo;

impl MtView {
    /// Row 3 (I/O tab): input channel and output bus/master routing selectors.
    pub(super) fn draw_io_row(
        &mut self,
        h: &mut egui::Ui,
        info: &TrackHeaderInfo,
        buses: &[(BusId, String)],
        arm: &mut bool,
        actions: &mut FrameActions,
    ) {
        let id = info.id;
        h.horizontal(|ui| {
            ui.weak("In:");
            if info.is_bus {
                ui.label(egui::RichText::new("Bus").small().color(theme::pal().text_dim));
            } else {
                let in_label = if *arm { format!("Ch {}", self.arm_input) } else { "None".to_string() };
                ui.menu_button(in_label, |ui| {
                    if ui.selectable_label(!*arm, "None").clicked() {
                        *arm = false;
                        ui.close();
                    }
                    for ch_i in 1..=FAKE_CHANNELS {
                        if ui.selectable_label(*arm && self.arm_input == ch_i, format!("Input Ch {ch_i}")).clicked() {
                            self.arm_input = ch_i;
                            *arm = true;
                            ui.close();
                        }
                    }
                });
            }
            ui.weak("Out:");
            let out_label = match info.cur_out {
                Route::Bus(bid) => buses.iter().find(|(b, _)| *b == bid).map_or("Bus", |(_, n)| n.as_str()),
                _ => "Mix",
            };
            ui.menu_button(out_label, |ui| {
                if ui.selectable_label(info.cur_out == Route::Main, "Mix (Master)").clicked() {
                    actions.route_track = Some((id, None));
                    ui.close();
                }
                for (bid, bname) in buses {
                    if info.cur_in_bus == Some(*bid) {
                        continue;
                    }
                    if ui.selectable_label(info.cur_out == Route::Bus(*bid), format!("Bus: {bname}")).clicked() {
                        actions.route_track = Some((id, Some(*bid)));
                        ui.close();
                    }
                }
            });
        });
    }

    /// Row 3 (FX tab): effects rack button, active insert or clip summary, and Read automation toggle.
    pub(super) fn draw_fx_row(&mut self, h: &mut egui::Ui, info: &TrackHeaderInfo, fx_summary: (usize, Option<String>), actions: &mut FrameActions) {
        let id = info.id;
        let (fx_count, fx_first) = fx_summary;
        h.horizontal(|ui| {
            let fx_on = fx_count > 0;
            let fx_badge = egui::Button::new(egui::RichText::new("fx").small().color(if fx_on { theme::pal().white } else { theme::pal().text_dim }))
                .fill(if fx_on { theme::pal().ok } else { theme::pal().button_off });
            if ui.add_sized([22.0, 16.0], fx_badge).on_hover_text("Open Track Effects Rack for this track").clicked() {
                actions.focus_fx_track = Some(id);
            }
            if let Some(first_fx) = &fx_first {
                let txt = if fx_count > 1 { format!("{first_fx} (+{})", fx_count - 1) } else { first_fx.clone() };
                ui.add(egui::Label::new(egui::RichText::new(txt).small().color(theme::pal().accent)).truncate());
            } else if info.is_bus {
                ui.weak("Bus track");
            } else {
                ui.weak(if info.clip_count == 1 { "1 clip".to_string() } else { format!("{} clips", info.clip_count) });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.draw_read_toggle(ui, id);
            });
        });
    }

    /// Row 4 (I/O tab): Read automation lane toggle.
    pub(super) fn draw_automation_read_row(&mut self, h: &mut egui::Ui, id: TrackId) {
        h.horizontal(|ui| {
            self.draw_read_toggle(ui, id);
        });
    }

    fn draw_read_toggle(&mut self, ui: &mut egui::Ui, id: TrackId) {
        let mut shown = self.lanes.contains_key(&id);
        if ui.toggle_value(&mut shown, "Read").on_hover_text("Show volume/pan automation lane").changed() {
            if shown {
                self.lanes.insert(id, AutoParam::Volume);
            } else {
                self.lanes.remove(&id);
            }
        }
    }
}
