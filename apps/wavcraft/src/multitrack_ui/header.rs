//! Pinned track header controls (name, M/S/R/I, volume/pan, I/O & fx rows, resize handle) and Master row.

use egui::{Rect, Sense, Stroke, pos2, vec2};
use wavcraft_core::mtrecord::FAKE_CHANNELS;
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{AutoParam, BusId, ChannelFormat, Route, TrackId};

use crate::mt_rack::active_insert_summary;
use crate::theme;

use super::menu;
use super::state::{FrameActions, FrameMetrics, HEADER_ROW_H, HeaderTab, MAX_ROW_H, MIN_ROW_H, MtView, header_w, note};
use super::transport::t_armed;

/// Per-track metadata snapshot extracted before drawing the track header.
pub(super) struct TrackHeaderInfo {
    pub(super) id: TrackId,
    pub(super) is_bus: bool,
    pub(super) cur_out: Route,
    pub(super) cur_in_bus: Option<BusId>,
    pub(super) name: String,
    pub(super) chans: usize,
    pub(super) fmt_label: &'static str,
    pub(super) clip_count: usize,
    pub(super) orig_mute: bool,
    pub(super) orig_solo: bool,
    pub(super) orig_vol: f32,
    pub(super) orig_mon: bool,
    pub(super) orig_pan: f32,
    pub(super) orig_arm: bool,
    pub(super) row_h: f32,
    pub(super) header: Rect,
}

impl MtView {
    /// Draw one pinned track header (rows 1–4 + bottom resize handle) and apply mixer/arm edits.
    /// Returns the updated `mute` state so clip rendering reflects track muting immediately.
    pub(super) fn draw_track_header(
        &mut self,
        ui: &mut egui::Ui,
        mt: &mut Multitrack,
        info: &TrackHeaderInfo,
        buses: &[(BusId, String)],
        actions: &mut FrameActions,
    ) -> bool {
        let id = info.id;
        let is_bus = info.is_bus;
        let (mut mute, mut solo, mut vol, mut mon) = (info.orig_mute, info.orig_solo, info.orig_vol, info.orig_mon);
        let mut pan = info.orig_pan;
        let mut pan_changed = false;
        let mut arm = info.orig_arm;
        let (fx_count, fx_first) = active_insert_summary(mt, id);

        // Pinned Track Header:
        // Row 1: Track Name + square M (green) / S (amber) / R (red) / I (accent input monitor)
        // Row 2: Vol (dB) + Pan + format badge + menu
        // Row 3: Mode-specific I/O routing or fx summary
        // Row 4: Read automation toggle
        let mut h = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(info.header.shrink2(vec2(theme::metrics().space_m, theme::metrics().space_s)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        h.spacing_mut().item_spacing = vec2(theme::metrics().space_3, theme::metrics().space_3);
        h.horizontal(|ui| {
            if let Some((rid, text)) = self.rename.as_mut().filter(|(rid, _)| *rid == id) {
                let resp = ui.add(egui::TextEdit::singleline(text).desired_width(theme::metrics().multitrack_track_name_width));
                resp.request_focus();
                let (enter, esc) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
                if enter {
                    let to = text.clone();
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    note(&mut actions.failure, mt.rename_track(*rid, &to));
                    self.rename = None;
                } else if esc {
                    self.rename = None;
                }
            } else {
                let l = ui.add(egui::Label::new(egui::RichText::new(&info.name).strong()).truncate().sense(Sense::click()));
                if l.clicked() {
                    self.selected = Some(id);
                }
                if l.double_clicked() {
                    self.rename = Some((id, info.name.clone()));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !is_bus {
                    let i_btn = egui::Button::new(egui::RichText::new("I").small().color(if mon {
                        theme::pal().white
                    } else {
                        theme::pal().text_dim
                    }))
                    .fill(if mon { theme::pal().accent } else { theme::pal().button_off });
                    if ui.add_sized([18.0, 18.0], i_btn).on_hover_text("Input monitor").clicked() {
                        mon = !mon;
                    }
                    let r_btn = egui::Button::new(egui::RichText::new("R").small().color(if arm {
                        theme::pal().white
                    } else {
                        theme::pal().text_dim
                    }))
                    .fill(if arm { theme::pal().alert } else { theme::pal().button_off });
                    if ui.add_sized([18.0, 18.0], r_btn).on_hover_text("Arm track for recording").clicked() {
                        arm = !arm;
                    }
                } else {
                    ui.label(egui::RichText::new("BUS").small().color(theme::pal().accent));
                }
                let s_btn = egui::Button::new(egui::RichText::new("S").small().color(if solo { theme::pal().black } else { theme::pal().text_dim }))
                    .fill(if solo { theme::pal().caution } else { theme::pal().button_off });
                if ui.add_sized([18.0, 18.0], s_btn).on_hover_text("Solo track").clicked() {
                    solo = !solo;
                }
                let m_btn = egui::Button::new(egui::RichText::new("M").small().color(if mute { theme::pal().white } else { theme::pal().text_dim }))
                    .fill(if mute { theme::pal().ok } else { theme::pal().button_off });
                if ui.add_sized([18.0, 18.0], m_btn).on_hover_text("Mute track").clicked() {
                    mute = !mute;
                }
            });
        });

        let header_rows = ((info.row_h - 8.0 + 3.0) / HEADER_ROW_H).floor() as usize;
        let mut vol_undo_pushed = false;
        if header_rows >= 2 {
            h.horizontal(|ui| {
                ui.weak("Vol");
                let vol_dv = ui
                    .add(egui::DragValue::new(&mut vol).speed(0.2).range(-60.0..=12.0).fixed_decimals(1).suffix(" dB"))
                    .on_hover_text("Track volume (drag to change; double-click to reset to 0 dB)");
                if vol_dv.drag_started() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    vol_undo_pushed = true;
                }
                if vol_dv.double_clicked() {
                    if !vol_undo_pushed {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                        vol_undo_pushed = true;
                    }
                    vol = 0.0;
                } else if vol_dv.changed() && !vol_dv.dragged() && !vol_undo_pushed {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    vol_undo_pushed = true;
                }
                if vol_dv.drag_stopped() {
                    actions.vol_drag_ended = true;
                }
                let pan_text = if pan.abs() < 0.01 {
                    "C".to_string()
                } else if pan < 0.0 {
                    format!("L{:.0}", -pan * 100.0)
                } else {
                    format!("R{:.0}", pan * 100.0)
                };
                ui.weak("Pan");
                let pan_dv = ui
                    .add(egui::DragValue::new(&mut pan).speed(0.02).range(-1.0..=1.0).custom_formatter(|_, _| pan_text.clone()))
                    .on_hover_text("Track pan (-100% L to +100% R; double-click to center)");
                if pan_dv.drag_started() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                }
                if pan_dv.changed() {
                    if !pan_dv.dragged() {
                        menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    }
                    pan_changed = true;
                }
                if pan_dv.double_clicked() {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    pan = 0.0;
                    pan_changed = true;
                }
                if pan_dv.drag_stopped() {
                    actions.vol_drag_ended = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("...", |ui| {
                        if ui.button("Rename Track").clicked() {
                            self.rename = Some((id, info.name.clone()));
                            ui.close();
                        }
                        if ui.button("Reset Track Height").clicked() {
                            self.track_heights.remove(&id);
                            ui.close();
                        }
                        if ui.button("Remove Track").clicked() {
                            actions.remove = Some(id);
                            ui.close();
                        }
                    });
                    let short_fmt = match info.chans {
                        1 => "Mo",
                        2 => "St",
                        _ => info.fmt_label,
                    };
                    ui.weak(short_fmt).on_hover_text(format!("{} ({} channel(s))", info.fmt_label, info.chans));
                });
            });
        }
        if header_rows >= 3 {
            match self.header_tab {
                HeaderTab::Io => {
                    h.horizontal(|ui| {
                        ui.weak("In:");
                        if is_bus {
                            ui.label(egui::RichText::new("Bus").small().color(theme::pal().text_dim));
                        } else {
                            let in_label = if arm { format!("Ch {}", self.arm_input) } else { "None".to_string() };
                            ui.menu_button(in_label, |ui| {
                                if ui.selectable_label(!arm, "None").clicked() {
                                    arm = false;
                                    ui.close();
                                }
                                for ch_i in 1..=FAKE_CHANNELS {
                                    if ui.selectable_label(arm && self.arm_input == ch_i, format!("Input Ch {ch_i}")).clicked() {
                                        self.arm_input = ch_i;
                                        arm = true;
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
                HeaderTab::Fx => {
                    h.horizontal(|ui| {
                        let fx_on = fx_count > 0;
                        let fx_badge = egui::Button::new(egui::RichText::new("fx").small().color(if fx_on {
                            theme::pal().white
                        } else {
                            theme::pal().text_dim
                        }))
                        .fill(if fx_on { theme::pal().ok } else { theme::pal().button_off });
                        if ui.add_sized([22.0, 16.0], fx_badge).on_hover_text("Open Track Effects Rack for this track").clicked() {
                            actions.focus_fx_track = Some(id);
                        }
                        if let Some(first_fx) = &fx_first {
                            let txt = if fx_count > 1 { format!("{first_fx} (+{})", fx_count - 1) } else { first_fx.clone() };
                            ui.add(egui::Label::new(egui::RichText::new(txt).small().color(theme::pal().accent)).truncate());
                        } else if is_bus {
                            ui.weak("Bus track");
                        } else {
                            ui.weak(if info.clip_count == 1 { "1 clip".to_string() } else { format!("{} clips", info.clip_count) });
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut shown = self.lanes.contains_key(&id);
                            if ui.toggle_value(&mut shown, "Read").on_hover_text("Show volume/pan automation lane").changed() {
                                if shown {
                                    self.lanes.insert(id, AutoParam::Volume);
                                } else {
                                    self.lanes.remove(&id);
                                }
                            }
                        });
                    });
                }
            }
        }
        if self.header_tab == HeaderTab::Io && header_rows >= 4 {
            h.horizontal(|ui| {
                let mut shown = self.lanes.contains_key(&id);
                if ui.toggle_value(&mut shown, "Read").on_hover_text("Show volume/pan automation lane").changed() {
                    if shown {
                        self.lanes.insert(id, AutoParam::Volume);
                    } else {
                        self.lanes.remove(&id);
                    }
                }
            });
        }

        // Drag bottom edge of track header to resize track height.
        let resize_strip = Rect::from_min_max(pos2(info.header.left(), info.header.bottom() - 4.0), pos2(info.header.right(), info.header.bottom() + 2.0));
        let resize_resp =
            ui.interact(resize_strip, ui.id().with(("track_resize", id.0)), Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
        if resize_resp.dragged() {
            let next_h = (info.row_h + resize_resp.drag_delta().y).clamp(MIN_ROW_H, MAX_ROW_H);
            self.track_heights.insert(id, next_h);
        }

        // Checkpoint toggle changes on track header controls.
        if mute != info.orig_mute || solo != info.orig_solo || mon != info.orig_mon || (!is_bus && arm != info.orig_arm) {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
        }
        let _ = (mt.set_mute(id, mute), mt.set_solo(id, solo), mt.set_volume_db(id, vol), mt.set_input_monitor(id, mon));
        if pan_changed && let Some(tr) = mt.session.track_mut(id) {
            tr.mixer.pan = match tr.format {
                ChannelFormat::Stereo => {
                    if pan < 0.0 {
                        vec![-1.0, (1.0 + 2.0 * pan).clamp(-1.0, 1.0)]
                    } else {
                        vec![(-1.0 + 2.0 * pan).clamp(-1.0, 1.0), 1.0]
                    }
                }
                _ => vec![pan.clamp(-1.0, 1.0); tr.mixer.pan.len().max(1)],
            };
        }
        if !is_bus && arm != t_armed(mt, id) {
            note(&mut actions.failure, if arm { mt.arm_track(id, Some(self.arm_input)) } else { mt.disarm_track(id) });
        }
        mute
    }

    /// The master track, always at the bottom: its own pinned header + fader and mute.
    pub(super) fn draw_master_row(&mut self, ui: &mut egui::Ui, mt: &mut Multitrack, fm: &FrameMetrics, ph_x: f32, actions: &mut FrameActions) {
        let Some(m) = mt.session.master() else { return };
        let (label, orig_mute, orig_vol) = (m.format.label(), m.mixer.mute, m.mixer.volume_db);
        let (mut mute, mut vol) = (orig_mute, orig_vol);
        let master_h = 56.0;
        let (row, _) = ui.allocate_exact_size(vec2(fm.avail_w, master_h), Sense::hover());
        let header = Rect::from_min_size(row.min, vec2(header_w() - theme::metrics().space_xs, master_h));
        let lane = Rect::from_min_size(pos2(row.left() + header_w(), row.top()), vec2(fm.avail_lane_w, master_h));
        let p = ui.painter();
        p.rect_filled(header, 0.0, theme::pal().track_header_idle);
        p.rect_filled(lane, 0.0, theme::pal().track_lane);
        p.rect_filled(Rect::from_min_size(header.min, vec2(theme::metrics().space_s, master_h)), 0.0, theme::pal().accent);
        ui.painter_at(lane).line_segment([pos2(ph_x, lane.top()), pos2(ph_x, lane.bottom())], Stroke::new(1.5, theme::pal().alert));
        let mut h = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(header.shrink2(vec2(theme::metrics().space_m, theme::metrics().space_s)))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        h.spacing_mut().item_spacing = vec2(theme::metrics().space_6, theme::metrics().space_3);
        h.horizontal(|ui| {
            ui.label(egui::RichText::new("Master").strong());
            ui.weak(label);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let m_fill = if mute { theme::pal().ok } else { theme::pal().button_off };
                let m_fg = if mute { theme::pal().white } else { theme::pal().text_dim };
                if ui
                    .add_sized([20.0, 18.0], egui::Button::new(egui::RichText::new("M").small().color(m_fg)).fill(m_fill))
                    .on_hover_text("Mute master")
                    .clicked()
                {
                    mute = !mute;
                }
            });
        });
        let mut m_undo_pushed = false;
        h.horizontal(|ui| {
            ui.weak("Vol");
            let dv = ui
                .add(
                    egui::DragValue::new(&mut vol)
                        .speed(0.2)
                        .range(-60.0..=12.0)
                        .fixed_decimals(1)
                        .custom_formatter(|v, _| if v <= -59.9 { "-inf dB".to_string() } else { format!("{v:.1} dB") }),
                )
                .on_hover_text("Master volume in dB (double-click to reset to 0.0 dB)");
            if dv.drag_started() {
                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                m_undo_pushed = true;
            }
            if dv.double_clicked() {
                if !m_undo_pushed {
                    menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
                    m_undo_pushed = true;
                }
                vol = 0.0;
            } else if dv.changed() && !dv.dragged() && !m_undo_pushed {
                menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
            }
            if dv.drag_stopped() {
                actions.vol_drag_ended = true;
            }
        });
        if mute != orig_mute {
            menu::push_undo(&mut self.undo, &mut self.redo, &mut self.undo_gen, self.session_gen, mt);
        }
        let _ = (mt.set_master_mute(mute), mt.set_master_volume_db(vol));
    }
}
