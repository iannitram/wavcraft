//! Slim 1-row Multitrack action strip above the timeline.

use wavcraft_core::Document;
use wavcraft_core::multitrack::soundcraft_model::ChannelFormat;
use wavcraft_core::multitrack::{AudioType, Multitrack};

use crate::theme;

use super::super::menu;
use super::super::state::{FrameActions, HeaderTab, MtView, PropsForm, note};

impl MtView {
    /// Slim 1-row Multitrack action strip with I/O and fx track-header mode toggles, add-track buttons,
    /// clip import, punch range, markers, and clip type filters.
    pub(in super::super) fn draw_action_strip(&mut self, ui: &mut egui::Ui, mt: &mut Multitrack, doc: Option<&Document>, actions: &mut FrameActions) {
        egui::Frame::NONE.fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
            ui.horizontal(|ui| {
                let io_on = self.header_tab == HeaderTab::Io;
                let io_btn = egui::Button::new(egui::RichText::new("I/O").color(if io_on { theme::pal().accent } else { theme::pal().text_dim }))
                    .small()
                    .fill(if io_on { theme::pal().well } else { theme::pal().track_header });
                if ui.add(io_btn).on_hover_text("Show track Inputs & Outputs in track headers").clicked() {
                    self.header_tab = HeaderTab::Io;
                }
                let fx_on = self.header_tab == HeaderTab::Fx;
                let fx_btn = egui::Button::new(egui::RichText::new("fx").color(if fx_on { theme::pal().accent } else { theme::pal().text_dim }))
                    .small()
                    .fill(if fx_on { theme::pal().well } else { theme::pal().track_header });
                if ui.add(fx_btn).on_hover_text("Show track Effects summary in track headers").clicked() {
                    self.header_tab = HeaderTab::Fx;
                }
                ui.separator();
                if ui.small_button("+ Stereo").on_hover_text("Add stereo track").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_track(None, 2).map(|_| ()));
                }
                if ui.small_button("+ Mono").on_hover_text("Add mono track").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_track(None, 1).map(|_| ()));
                }
                if ui.small_button("+ 5.1").on_hover_text("Add 5.1 surround track").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_track_format(None, ChannelFormat::Surround51).map(|_| ()));
                }
                if ui.small_button("+ Bus").on_hover_text("Add stereo bus track").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_bus_track(None, ChannelFormat::Stereo).map(|_| ()));
                }
                ui.separator();
                let target = self.selected.filter(|id| mt.session.track(*id).is_some()).or_else(|| mt.track_ids().first().copied());
                if ui
                    .add_enabled(target.is_some(), egui::Button::new("Import Clip\u{2026}").small())
                    .on_hover_text("Import audio file onto the selected track at the playhead")
                    .clicked()
                    && let Some(t) = target
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Audio", &["wav", "wave", "bwf", "aif", "aiff", "flac", "mp3", "ogg", "m4a", "caf"])
                        .pick_file()
                {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    let at = if self.import_at > 0.0 { self.import_at } else { mt.playhead_seconds() };
                    note(&mut actions.failure, mt.add_clip_file(t, &path, at).map(|_| ()));
                }
                if ui
                    .add_enabled(target.is_some() && doc.is_some(), egui::Button::new("+ Open File").small())
                    .on_hover_text("Place open Waveform document on selected track")
                    .clicked()
                    && let (Some(t), Some(d)) = (target, doc)
                {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    let at = if self.import_at > 0.0 { self.import_at } else { mt.playhead_seconds() };
                    note(&mut actions.failure, mt.add_clip_document(t, d, at).map(|_| ()));
                }
                let sel = self.sel_clip.filter(|(t, c)| mt.session.track(*t).is_some_and(|t| t.clips().iter().any(|x| x.id == *c)));
                if ui
                    .add_enabled(sel.is_some(), egui::Button::new("Clip Props\u{2026}").small())
                    .on_hover_text("Edit selected clip gain, name, and tempo")
                    .clicked()
                    && let Some((t, c)) = sel
                {
                    let (cl, m) = (mt.session.track(t).and_then(|t| t.clips().iter().find(|x| x.id == c)).cloned(), mt.clip_tempo(c));
                    if let Some(cl) = cl {
                        let sr = f64::from(mt.rate().max(1));
                        self.props = Some(PropsForm {
                            track: t,
                            clip: c,
                            name: cl.name,
                            gain: cl.gain_db,
                            fade_in_ms: (cl.fade_in.len as f64 / sr * 1000.0) as f32,
                            fade_out_ms: (cl.fade_out.len as f64 / sr * 1000.0) as f32,
                            muted: cl.muted,
                            locked: cl.time_locked,
                            bpm: m.bpm.map(|b| b.to_string()).unwrap_or_default(),
                            beats: m.beats.map(|b| b.to_string()).unwrap_or_default(),
                            key: m.key.unwrap_or_default(),
                        });
                    }
                }
                ui.separator();
                ui.toggle_value(&mut self.show_punch, "Punch").on_hover_text("Toggle punch-in range controls");
                if self.show_punch {
                    let rate = mt.session.sample_rate;
                    let (mut pin, mut pout) = mt.punch.range.map_or((0.0, 0.0), |r| (rate.seconds(r.start), rate.seconds(r.end)));
                    let moved = ui.add(egui::DragValue::new(&mut pin).speed(0.1).range(0.0..=36_000.0).suffix(" s")).changed()
                        | ui.add(egui::DragValue::new(&mut pout).speed(0.1).range(0.0..=36_000.0).suffix(" s")).changed();
                    if moved {
                        note(&mut actions.failure, mt.punch.set(rate.samples(pin), rate.samples(pout.max(pin + 0.01))));
                    }
                    let mut on = mt.punch.on;
                    if ui.toggle_value(&mut on, "Active").changed() {
                        if on && mt.punch.range.is_none() {
                            actions.failure = Some("set a punch range first".into());
                        } else {
                            mt.punch.on = on;
                        }
                    }
                }
                if ui.small_button("+ Marker").on_hover_text("Add marker at playhead").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_marker_at_playhead().map(|_| ()));
                }
                if ui.small_button("+ Range").on_hover_text("Add marker from selection").clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.add_marker_from_selection().map(|_| ()));
                }
                ui.separator();
                egui::ComboBox::from_id_salt("type-filter").selected_text(mt.type_filter.map_or("All clips", AudioType::label)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut mt.type_filter, None, "All clips");
                    for t in AudioType::ALL {
                        ui.selectable_value(&mut mt.type_filter, Some(t), t.label());
                    }
                });
                if !self.sel_clips.is_empty() {
                    let sel_ids = self.sel_clips.clone();
                    let kinds = sel_ids.iter().map(|c| mt.clip_type(*c)).collect::<Vec<_>>();
                    let current = match kinds.first() {
                        Some(k) if kinds.iter().all(|x| x == k) => k.map_or("Type: None", AudioType::label),
                        Some(_) => "Type: Mixed",
                        None => "Type: -",
                    };
                    egui::ComboBox::from_id_salt("clip-type").selected_text(current).show_ui(ui, |ui| {
                        for t in AudioType::ALL {
                            if ui.selectable_label(false, t.label()).clicked() {
                                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                                note(&mut actions.failure, mt.set_clip_type(&sel_ids, Some(t)));
                            }
                        }
                        if ui.selectable_label(false, "None").clicked() {
                            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                            note(&mut actions.failure, mt.set_clip_type(&sel_ids, None));
                        }
                    });
                }
                if let Some(m) = &self.message {
                    ui.colored_label(theme::pal().alert, m);
                }
            });
        });
    }
}
