use egui::{Align2, FontId, Pos2, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use soundcraft_dsp::{ParamInfo, PluginInfo, Unit, eq1_response, eq7_response};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::Insert;

use super::state::MtRackState;
use crate::theme;

impl MtRackState {
    /// Floating parameter editor window for the currently open real-time Track Insert.
    /// Returns `true` if any insert parameter or bypass changed.
    pub fn insert_editor_ui(&mut self, ctx: &egui::Context, mt: &mut Multitrack) -> bool {
        let Some(ed) = self.open_insert.clone() else { return false };
        let Some(tr) = mt.session.track(ed.track) else {
            self.open_insert = None;
            return false;
        };
        let Some(Some(ins_snap)) = tr.mixer.inserts.get(ed.slot) else {
            self.open_insert = None;
            return false;
        };
        let Some(info) = soundcraft_dsp::plugin_info(&ins_snap.plugin) else {
            self.open_insert = None;
            return false;
        };
        let track_name = tr.name.clone();
        let mut edited = false;
        let mut open = true;
        let title = format!("Track Effect - {} ({}, Slot {})", info.name, track_name, ed.slot + 1);
        egui::Window::new(title)
            .id(egui::Id::new(("mt_insert_editor", ed.track.0, ed.slot)))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                let Some(tr) = mt.session.track_mut(ed.track) else { return };
                let Some(Some(ins)) = tr.mixer.inserts.get_mut(ed.slot) else { return };
                if info.id == "eq_7band" || info.id == "eq_1band" {
                    draw_insert_eq_graph(ui, info, ins);
                    ui.add_space(theme::metrics().space_6);
                }
                egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                    egui::Grid::new(("mt_insert_params", ed.track.0, ed.slot)).num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
                        for p in info.params {
                            let cur = ins.params.get(p.id).copied().unwrap_or(p.default);
                            let mut val = cur;
                            ui.label(p.name);
                            draw_plugin_param(ui, p, &mut val);
                            if (val - cur).abs() > 1e-6 {
                                ins.params.insert(p.id.to_string(), p.clamp(val));
                                edited = true;
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.add_space(theme::metrics().space_6);
                ui.separator();
                ui.horizontal(|ui| {
                    let pal = theme::pal();
                    let active = ins.active && !ins.bypass;
                    let fill = if active { pal.ok } else { pal.button_off };
                    let fg = if active { pal.white } else { pal.text_dim };
                    if ui.add(egui::Button::new(egui::RichText::new("Power").color(fg)).small().fill(fill)).clicked() {
                        ins.bypass = !ins.bypass;
                        ins.active = true;
                        edited = true;
                    }
                    if ui.small_button("Reset").clicked() {
                        ins.params.clear();
                        edited = true;
                    }
                });
            });
        if !open {
            self.open_insert = None;
        }
        edited
    }
}

fn draw_plugin_param(ui: &mut Ui, p: &ParamInfo, val: &mut f32) {
    match p.unit {
        Unit::Toggle => {
            let mut on = *val >= 0.5;
            let label = if on { "On" } else { "Off" };
            if ui.checkbox(&mut on, label).changed() {
                *val = if on { 1.0 } else { 0.0 };
            }
        }
        Unit::Choice => {
            let idx = (val.round() as usize).min(p.choices.len().saturating_sub(1));
            let label = p.choices.get(idx).copied().unwrap_or("");
            egui::ComboBox::from_id_salt(p.id).selected_text(label).show_ui(ui, |ui| {
                for (i, ch) in p.choices.iter().enumerate() {
                    ui.selectable_value(val, i as f32, *ch);
                }
            });
        }
        _ => {
            let mut slider = egui::Slider::new(val, p.min..=p.max).clamping(egui::SliderClamping::Always);
            if p.taper == soundcraft_dsp::Taper::Log && p.min > 0.0 {
                slider = slider.logarithmic(true);
            }
            let suffix = match p.unit {
                Unit::Db => " dB",
                Unit::Hz => " Hz",
                Unit::Ms => " ms",
                Unit::Percent => " %",
                Unit::Ratio => ":1",
                Unit::Semitones => " st",
                Unit::Cents => " ct",
                Unit::Seconds => " s",
                _ => "",
            };
            if !suffix.is_empty() {
                slider = slider.suffix(suffix);
            }
            ui.add(slider);
        }
    }
}

fn draw_insert_eq_graph(ui: &mut Ui, info: &PluginInfo, ins: &Insert) {
    let pal = theme::pal();
    let (rect, _) = ui.allocate_exact_size(vec2(theme::metrics().mt_rack_curve_width, theme::metrics().mt_rack_curve_height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 0.0, pal.background);
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, pal.divider), StrokeKind::Inside);

    let freqs: Vec<f32> = (0..=160)
        .map(|i| {
            let t = i as f32 / 160.0;
            20.0 * (20_000.0_f32 / 20.0).powf(t)
        })
        .collect();
    let params: Vec<(&str, f32)> = ins.params.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let resp = if info.id == "eq_7band" { eq7_response(&params, &freqs, 48_000.0) } else { eq1_response(&params, &freqs, 48_000.0) };

    let max_db = 24.0_f32;
    let y_of = |db: f32| rect.top() + ((max_db - db.clamp(-max_db, max_db)) / (2.0 * max_db)) * rect.height();
    for db in [-12.0, 0.0, 12.0] {
        let y = y_of(db);
        p.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, if db == 0.0 { pal.divider } else { pal.hairline }));
        p.text(pos2(rect.left() + 3.0, y), Align2::LEFT_BOTTOM, format!("{db:+.0}"), FontId::monospace(theme::metrics().text_9), pal.canvas_text);
    }
    for hz in [100.0_f32, 1000.0, 10_000.0] {
        let t = (hz / 20.0).ln() / (20_000.0_f32 / 20.0).ln();
        let x = rect.left() + t * rect.width();
        p.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, pal.hairline));
    }
    let pts: Vec<Pos2> = resp
        .iter()
        .enumerate()
        .map(|(i, &db)| {
            let x = rect.left() + (i as f32 / (resp.len().saturating_sub(1).max(1) as f32)) * rect.width();
            pos2(x, y_of(db))
        })
        .collect();
    p.add(Shape::line(pts, Stroke::new(2.0, if ins.bypass { pal.text_faint } else { pal.accent })));
}
