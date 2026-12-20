//! Channel strip rendering: I/O routing badges, pan control, M/S/R buttons, fader/meter row, and readout.

use soundcraft_model::{ChannelFormat, Route, Session, TrackId, TrackKind};

use crate::theme;

use super::super::model::MixerModel;
use super::super::strip::{SetCmd, db_text, fader_pos, master_id, set, set_fader_pos};
use super::controls::{console_fader_ui, meter_ui};

impl MixerModel {
    pub(super) fn strip_ui(&mut self, ui: &mut egui::Ui, sess: &mut Session, id: TrackId, strip_h: f32) {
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
