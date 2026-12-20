//! Parameter control widgets and EQ frequency-response plot for Track Insert editors.

use egui::{Align2, FontId, Pos2, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use soundcraft_dsp::{ParamInfo, PluginInfo, Unit, eq1_response, eq7_response};
use wavcraft_core::multitrack::soundcraft_model::Insert;

use crate::theme;

/// Draw an appropriate egui control (toggle, combo box, or slider) for a single plugin parameter.
pub(super) fn draw_plugin_param(ui: &mut Ui, p: &ParamInfo, val: &mut f32) {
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

/// Plot the live frequency-response curve for `eq_7band` or `eq_1band` track inserts.
pub(super) fn draw_insert_eq_graph(ui: &mut Ui, info: &PluginInfo, ins: &Insert) {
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
