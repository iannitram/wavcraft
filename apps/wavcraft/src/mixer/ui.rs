//! Mixer panel egui rendering: channel strips, console fader, and vertical peak meter.

use soundcraft_model::{ChannelFormat, Route, Session, TrackId, TrackKind, fader_db_to_pos};

use crate::theme;

use super::model::MixerModel;
use super::strip::{SetCmd, db_text, fader_pos, master_id, set, set_fader_pos, track_ids};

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

    fn strip_ui(&mut self, ui: &mut egui::Ui, sess: &mut Session, id: TrackId, strip_h: f32) {
        let Some(s) = self.strip(sess, id) else { return };
        let is_master = Some(id) == master_id(sess);
        let is_bus = sess.track(id).is_some_and(|t| t.kind == TrackKind::Aux);
        let [tr, tg, tb] = sess.track(id).map_or([80, 140, 200], |t| t.color);
        let track_col = if is_master { theme::pal().accent } else { theme::rgb(tr, tg, tb) };
        let armed = sess.track(id).is_some_and(|t| t.mixer.record_arm);
        let in_label = if is_master {
            "In: Mix".to_string()
        } else if is_bus {
            "In: Bus".to_string()
        } else {
            "In: None".to_string()
        };
        let out_label = if is_master {
            "Out: Main".to_string()
        } else {
            match sess.track(id).map(|t| &t.mixer.output) {
                Some(Route::Bus(bid)) => format!("Out: {}", sess.bus(*bid).map_or("Bus", |b| b.name.as_str())),
                _ => "Out: Mix".to_string(),
            }
        };
        let strip_w = 92.0;

        egui::Frame::NONE
            .fill(if is_master { theme::pal().track_header_idle } else { theme::pal().track_header })
            .stroke(egui::Stroke::new(1.0, theme::pal().well))
            .inner_margin(egui::Margin::symmetric(6, 5))
            .show(ui, |ui| {
                ui.set_width(strip_w);
                ui.set_min_height(strip_h);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(theme::metrics().space_3, theme::metrics().space_s);
                    // Top I/O routing badges.
                    egui::Frame::NONE.fill(theme::pal().well).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
                        ui.set_width(strip_w - 8.0);
                        ui.add(egui::Label::new(egui::RichText::new(&in_label).small().weak()).truncate());
                    });
                    egui::Frame::NONE.fill(theme::pal().well).inner_margin(egui::Margin::symmetric(4, 2)).show(ui, |ui| {
                        ui.set_width(strip_w - 8.0);
                        ui.add(egui::Label::new(egui::RichText::new(&out_label).small().color(theme::pal().text)).truncate());
                    });
                    ui.separator();

                    // Pan control (in accent color) & automation mode.
                    if !is_master {
                        let mut pan =
                            sess.track(id).map_or(0.0, |t| if t.mixer.pan.len() >= 2 { (t.mixer.pan[0] + t.mixer.pan[1]) * 0.5 } else { s.pan });
                        let pan_txt = if pan.abs() < 0.01 {
                            "C".to_string()
                        } else if pan < 0.0 {
                            format!("L{:.0}", -pan * 100.0)
                        } else {
                            format!("R{:.0}", pan * 100.0)
                        };
                        ui.horizontal(|ui| {
                            ui.weak("Pan");
                            let dv = ui.add(egui::DragValue::new(&mut pan).speed(0.02).range(-1.0..=1.0).custom_formatter(|_, _| pan_txt.clone()));
                            if dv.changed()
                                && let Some(tr) = sess.track_mut(id)
                            {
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
                            if dv.double_clicked()
                                && let Some(tr) = sess.track_mut(id)
                            {
                                tr.mixer.pan = match tr.format {
                                    ChannelFormat::Stereo => vec![-1.0, 1.0],
                                    _ => vec![0.0; tr.mixer.pan.len().max(1)],
                                };
                            }
                        });
                    } else {
                        ui.weak("Master");
                    }

                    // M / S / R square buttons (green M, amber S, red R).
                    ui.horizontal(|ui| {
                        let m_fill = if s.mute { theme::pal().ok } else { theme::pal().button_off };
                        let m_fg = if s.mute { theme::pal().white } else { theme::pal().text_dim };
                        if ui
                            .add_sized([22.0, 20.0], egui::Button::new(egui::RichText::new("M").small().color(m_fg)).fill(m_fill))
                            .on_hover_text("Mute")
                            .clicked()
                        {
                            let _ = set(sess, id, SetCmd { mute: Some(!s.mute), ..SetCmd::default() });
                        }
                        if !is_master {
                            let s_fill = if s.solo { theme::pal().caution } else { theme::pal().button_off };
                            let s_fg = if s.solo { theme::pal().black } else { theme::pal().text_dim };
                            if ui
                                .add_sized([22.0, 20.0], egui::Button::new(egui::RichText::new("S").small().color(s_fg)).fill(s_fill))
                                .on_hover_text("Solo")
                                .clicked()
                            {
                                let _ = set(sess, id, SetCmd { solo: Some(!s.solo), ..SetCmd::default() });
                            }
                            let r_fill = if armed { theme::pal().alert } else { theme::pal().button_off };
                            let r_fg = if armed { theme::pal().white } else { theme::pal().text_dim };
                            if ui
                                .add_sized([22.0, 20.0], egui::Button::new(egui::RichText::new("R").small().color(r_fg)).fill(r_fill))
                                .on_hover_text("Arm for recording")
                                .clicked()
                                && let Some(tr) = sess.track_mut(id)
                            {
                                tr.mixer.record_arm = !armed;
                            }
                        }
                    });
                    ui.separator();

                    // Tall console fader + vertical peak meter with dB scale.
                    let fader_h = (strip_h - 196.0).clamp(140.0, 560.0);
                    ui.horizontal(|ui| {
                        let mut pos = fader_pos(sess, id);
                        let (f_changed, f_reset) = console_fader_ui(ui, &mut pos, fader_h, track_col);
                        if f_reset {
                            let _ = set(sess, id, SetCmd { vol: Some(0.0), ..SetCmd::default() });
                        } else if f_changed {
                            set_fader_pos(sess, id, pos);
                        }
                        meter_ui(ui, s.peak_db, s.audible, fader_h);
                    });

                    // Numeric dB readout in accent color + track name + bottom track color stripe.
                    ui.vertical_centered(|ui| {
                        ui.label(egui::RichText::new(format!("{} dB", db_text(s.volume_db))).monospace().small().color(theme::pal().accent));
                        let title = if is_master { "Mix" } else { s.name.as_str() };
                        ui.add(egui::Label::new(egui::RichText::new(title).strong()).truncate());
                    });
                    let (bar, _) = ui.allocate_exact_size(egui::vec2(strip_w, theme::metrics().mixer_colour_bar_height), egui::Sense::hover());
                    ui.painter().rect_filled(bar, 0.0, track_col);
                });
            });
    }
}

/// Custom tall console fader with recessed track slot, dB tick marks, and track-colored cap outline.
fn console_fader_ui(ui: &mut egui::Ui, pos: &mut f32, height: f32, cap_col: egui::Color32) -> (bool, bool) {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(theme::metrics().mixer_fader_width, height), egui::Sense::click_and_drag());
    let mut changed = false;
    if (resp.dragged() || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let usable_top = rect.top() + 12.0;
        let usable_bot = rect.bottom() - 12.0;
        let next = (1.0 - (p.y - usable_top) / (usable_bot - usable_top).max(1.0)).clamp(0.0, 1.0);
        if (next - *pos).abs() > 1e-4 {
            *pos = next;
            changed = true;
        }
    }
    let reset = resp.double_clicked();
    let p = ui.painter();
    let slot_x = rect.center().x + 6.0;
    let slot = egui::Rect::from_min_max(egui::pos2(slot_x - 2.0, rect.top() + 8.0), egui::pos2(slot_x + 2.0, rect.bottom() - 8.0));
    p.rect_filled(slot, 1.0, theme::pal().black);
    // Tick marks along left of fader slot.
    let ticks = [(12.0, "12"), (6.0, "6"), (0.0, "0"), (-6.0, "-6"), (-12.0, "-12"), (-24.0, "-24"), (-48.0, "-48")];
    for (db, lbl) in ticks {
        let f = fader_db_to_pos(db);
        let y = (rect.bottom() - 12.0) - f * (rect.height() - 24.0);
        p.line_segment([egui::pos2(slot.left() - 4.0, y), egui::pos2(slot.left() - 1.0, y)], egui::Stroke::new(1.0, theme::pal().divider));
        p.text(
            egui::pos2(slot.left() - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            lbl,
            egui::FontId::monospace(theme::metrics().text_8_5),
            theme::pal().text_faint,
        );
    }
    // Fader cap: dark body with crisp track-colored outline + center line.
    let cap_y = (rect.bottom() - 12.0) - pos.clamp(0.0, 1.0) * (rect.height() - 24.0);
    let cap = egui::Rect::from_center_size(
        egui::pos2(slot_x, cap_y),
        egui::vec2(theme::metrics().mixer_fader_cap_width, theme::metrics().mixer_fader_cap_height),
    );
    p.rect_filled(cap, 2.0, theme::pal().track_header);
    p.rect_stroke(cap, 2.0, egui::Stroke::new(1.5, cap_col), egui::StrokeKind::Inside);
    p.line_segment(
        [egui::pos2(cap.left() + 3.0, cap.center().y), egui::pos2(cap.right() - 3.0, cap.center().y)],
        egui::Stroke::new(1.0, theme::pal().text),
    );
    (changed, reset)
}

/// A tall vertical peak meter bar from `FLOOR_DB` to +6 dB with dB ticks beside it.
fn meter_ui(ui: &mut egui::Ui, peak_db: f32, audible: bool, height: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(theme::metrics().mixer_meter_strip_width, height), egui::Sense::hover());
    let bar = egui::Rect::from_min_max(egui::pos2(rect.left() + 2.0, rect.top() + 8.0), egui::pos2(rect.left() + 14.0, rect.bottom() - 8.0));
    let p = ui.painter();
    p.rect_filled(bar, 1.0, theme::pal().black);
    let top = 6.0;
    let frac = ((peak_db.clamp(FLOOR_DB, top) - FLOOR_DB) / (top - FLOOR_DB)).clamp(0.0, 1.0);
    let h = bar.height() * frac;
    let colour = if peak_db > -3.0 {
        theme::pal().alert
    } else if peak_db > -12.0 {
        theme::pal().caution
    } else if audible {
        theme::pal().ok
    } else {
        theme::pal().divider
    };
    let fill = egui::Rect::from_min_max(egui::pos2(bar.left() + 1.0, bar.bottom() - h), egui::pos2(bar.right() - 1.0, bar.bottom()));
    p.rect_filled(fill, 0.0, colour);
    for db in [0.0, -6.0, -12.0, -18.0, -24.0, -36.0, -48.0] {
        let f = ((db - FLOOR_DB) / (top - FLOOR_DB)).clamp(0.0, 1.0);
        let y = bar.bottom() - f * bar.height();
        p.line_segment([egui::pos2(bar.right() + 1.0, y), egui::pos2(bar.right() + 4.0, y)], egui::Stroke::new(1.0, theme::pal().divider));
        p.text(
            egui::pos2(bar.right() + 6.0, y),
            egui::Align2::LEFT_CENTER,
            format!("{db:.0}"),
            egui::FontId::monospace(theme::metrics().text_8_5),
            theme::pal().text_faint,
        );
    }
}
