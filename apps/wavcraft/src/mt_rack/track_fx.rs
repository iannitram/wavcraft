use egui::{Ui, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{INSERT_SLOTS, Insert, TrackId};

use super::state::{InsertEditor, MtRackAction, MtRackState, track_plugins};
use crate::theme;

impl MtRackState {
    pub(super) fn show_track_fx(&mut self, ui: &mut Ui, mt: &mut Multitrack, selected_track: Option<TrackId>, playing: bool) -> Option<bool> {
        let pal = theme::pal();
        let mut session_edited = false;

        let tid = selected_track.filter(|id| mt.session.track(*id).is_some()).or_else(|| mt.track_ids().first().copied());
        let Some(tid) = tid else {
            ui.weak("Select a track in Multitrack to add Track Effects.");
            return None;
        };
        let track_name = mt.session.track(tid).map_or_else(|| "Track".to_string(), |t| t.name.clone());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(format!("Track: {track_name}")).strong().color(pal.accent));
        });
        ui.separator();

        let plugins = track_plugins();
        // Always keep strict margin so slot widgets can NEVER widen the sidebar panel.
        let slot_w = (ui.available_width() - 108.0).clamp(64.0, 260.0);
        for slot in 0..INSERT_SLOTS {
            let current = mt.session.track(tid).and_then(|t| t.mixer.inserts.get(slot)).and_then(|o| o.clone());
            let has_fx = current.is_some();
            let active = current.as_ref().is_some_and(|i| i.active && !i.bypass);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.add_sized([16.0, 18.0], egui::Label::new(egui::RichText::new(format!("{}", slot + 1)).weak().monospace()));
                let led_fill = if has_fx && active { pal.ok } else { pal.button_off };
                let led_fg = if has_fx && active { pal.white } else { pal.text_dim };
                if ui
                    .add_enabled(
                        has_fx,
                        egui::Button::new(egui::RichText::new(if active { "I" } else { "O" }).small().color(led_fg))
                            .min_size(vec2(theme::metrics().mt_rack_power_size, theme::metrics().mt_rack_power_size))
                            .fill(led_fill),
                    )
                    .on_hover_text("Toggle track insert bypass")
                    .clicked()
                    && let Some(tr) = mt.session.track_mut(tid)
                    && let Some(Some(ins)) = tr.mixer.inserts.get_mut(slot)
                {
                    ins.bypass = !ins.bypass;
                    ins.active = true;
                    session_edited = true;
                }

                let cur_id = current.as_ref().map(|i| i.plugin.as_str());
                let shown = cur_id.map_or("(empty)", |id| soundcraft_dsp::plugin_info(id).map_or(id, |p| p.name));
                let mut pick: Option<Option<&'static str>> = None;
                egui::ComboBox::from_id_salt(("mt_track_slot", tid.0, slot)).selected_text(shown).width(slot_w).show_ui(ui, |ui| {
                    if ui.selectable_label(cur_id.is_none(), "(empty)").clicked() {
                        pick = Some(None);
                    }
                    for p in &plugins {
                        if ui.selectable_label(cur_id == Some(p.id), p.name).clicked() {
                            pick = Some(Some(p.id));
                        }
                    }
                });
                if let Some(choice) = pick
                    && let Some(tr) = mt.session.track_mut(tid)
                {
                    if tr.mixer.inserts.len() <= slot {
                        tr.mixer.inserts.resize(INSERT_SLOTS, None);
                    }
                    match choice {
                        None => {
                            tr.mixer.inserts[slot] = None;
                            if self.open_insert.as_ref().is_some_and(|e| e.track == tid && e.slot == slot) {
                                self.open_insert = None;
                            }
                            session_edited = true;
                        }
                        Some(pid) if cur_id != Some(pid) => {
                            tr.mixer.inserts[slot] = Some(Insert::new(pid));
                            session_edited = true;
                            if soundcraft_dsp::plugin_info(pid).is_some_and(|i| !i.params.is_empty()) {
                                self.open_insert = Some(InsertEditor { track: tid, slot });
                            }
                        }
                        _ => {}
                    }
                }

                let has_params = cur_id.and_then(soundcraft_dsp::plugin_info).is_some_and(|i| !i.params.is_empty());
                if ui.add_enabled(has_params, egui::Button::new("Edit").small()).on_hover_text("Open track effect parameters").clicked() {
                    self.open_insert = Some(InsertEditor { track: tid, slot });
                }
            });
        }

        ui.separator();
        let any_active = mt.session.track(tid).is_some_and(|t| t.mixer.inserts.iter().flatten().any(|i| i.active && !i.bypass));
        let any_present = mt.session.track(tid).is_some_and(|t| t.mixer.inserts.iter().any(Option::is_some));
        ui.horizontal(|ui| {
            let pwr_fill = if any_active { pal.ok } else { pal.button_off };
            let pwr_fg = if any_active { pal.white } else { pal.text_dim };
            if ui
                .add_enabled(any_present, egui::Button::new(egui::RichText::new("Power").color(pwr_fg)).small().fill(pwr_fill))
                .on_hover_text("Bypass or enable all inserts on this track")
                .clicked()
                && let Some(tr) = mt.session.track_mut(tid)
            {
                let next_bypass = any_active;
                for ins in tr.mixer.inserts.iter_mut().flatten() {
                    ins.bypass = next_bypass;
                    ins.active = true;
                }
                session_edited = true;
            }
            if ui
                .add(egui::Button::new(if playing { "\u{25A0} Stop" } else { "\u{25B6} Preview" }).small())
                .on_hover_text("Play Multitrack session with track inserts live")
                .clicked()
            {
                self.actions.push(MtRackAction::TogglePlay);
            }
            if ui.add_enabled(any_present, egui::Button::new("Clear").small()).on_hover_text("Clear all inserts on this track").clicked()
                && let Some(tr) = mt.session.track_mut(tid)
            {
                tr.mixer.inserts.iter_mut().for_each(|s| *s = None);
                self.open_insert = None;
                session_edited = true;
            }
        });
        ui.weak("Track Effects run live in real time during playback and mixdown.");
        Some(session_edited)
    }
}
