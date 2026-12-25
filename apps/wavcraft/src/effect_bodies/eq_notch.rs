//! Effect dialog bodies for Graphic Equalizer and Notch Filter.

use egui::{Ui, vec2};
use wavcraft_core::effects::{CENTRES_10, CENTRES_20, CENTRES_30, GEQ_MASTER, GEQ_RANGE, GEQ_SHELF_HZ, notch, notch_response_db};

use super::BAND_H;
use super::widgets::{choice_menu, response_graph, toggle};
use crate::effect_frame::{SLIDER_W, band_slider, group, row_label, tick_slider, tick_text, value_field, wide_group};
use crate::theme;

/// Graphic Equalizer: band labels, one vertical slider per band over the Range, its value below;
/// then Range, Bands and Gain.
pub(super) fn graphic_eq(ui: &mut Ui, v: &mut [f64]) {
    let pal = theme::pal();
    let m = theme::metrics();
    let bands = (v[0] as usize).min(2);
    let centres: &[f64] = match bands {
        0 => &CENTRES_10,
        1 => &CENTRES_20,
        _ => &CENTRES_30,
    };
    let span = (v[GEQ_RANGE] / 2.0).clamp(6.0, 60.0);
    let step = if span > 30.0 { 10.0 } else { 5.0 };
    let col = if centres.len() > 10 { 26.0 } else { 44.0 };
    wide_group(ui, "", |ui| {
        ui.horizontal(|ui| {
            ui.add_space(m.space_s);
            for (k, c) in centres.iter().enumerate() {
                let text = match k {
                    0 => format!("<{}", tick_text(c.trunc())),
                    // 20 and 30 bands: the top slider is a treble shelf from 16 kHz, labelled for what it does.
                    _ if k + 1 == centres.len() && bands > 0 => format!(">{}", tick_text(GEQ_SHELF_HZ)),
                    _ if k + 1 == centres.len() => format!(">{}", tick_text(c.trunc())),
                    _ => tick_text(c.trunc()),
                };
                ui.add_sized(vec2(col, m.channel_chip_height), egui::Label::new(egui::RichText::new(text).small().color(pal.text_dim)));
            }
            ui.label(egui::RichText::new("Hz").small().color(pal.text_dim));
        });
        ui.horizontal(|ui| {
            ui.add_space(m.space_s);
            for k in 0..centres.len() {
                band_slider(ui, &mut v[1 + k], span, step, BAND_H, col, k == 0 || k + 1 == centres.len());
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(m.space_s);
            for k in 0..centres.len() {
                let mut g = v[1 + k];
                ui.scope(|ui| {
                    ui.spacing_mut().interact_size.x = col;
                    ui.visuals_mut().override_text_color = Some(pal.timecode);
                    if ui
                        .add_sized(vec2(col, m.channel_button_height), egui::DragValue::new(&mut g).range(-span..=span).speed(0.1).max_decimals(1))
                        .changed()
                    {
                        v[1 + k] = g;
                    }
                });
            }
        });
    });
    wide_group(ui, "", |ui| {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Range:").color(pal.text_dim));
            value_field(ui, &mut v[GEQ_RANGE], 12.0..=120.0, "dB", 0);
            ui.add_space(m.space_l);
            ui.label(egui::RichText::new("Bands:").color(pal.text_dim));
            egui::ComboBox::from_id_salt("geq-bands").selected_text(["10", "20", "30"][bands]).width(48.0).show_ui(ui, |ui| {
                for (n, name) in ["10", "20", "30"].into_iter().enumerate() {
                    ui.selectable_value(&mut v[0], n as f64, name);
                }
            });
            ui.add_space(m.space_l);
            ui.label(egui::RichText::new("Gain:").color(pal.text_dim));
            tick_slider(ui, &mut v[GEQ_MASTER], -50.0..=50.0, &[-50.0, 0.0, 50.0], 90.0, false);
            value_field(ui, &mut v[GEQ_MASTER], -50.0..=50.0, "dB", 1);
        });
    });
}

/// Notch Filter: the response graph, then six rows (enabled, Frequency and Gain), Notch Width,
/// Ultra Quiet and Fix Gain to.
pub(super) fn notch_filter(ui: &mut Ui, v: &mut [f64]) {
    let m = theme::metrics();
    let shown = v.to_vec();
    response_graph(ui, 30.0, -100.0, 10.0, |hz| notch_response_db(&shown, hz, 48_000.0));
    ui.add_space(m.space_6);
    let fixed = v[notch::FIX_GAIN] >= 0.5;
    group(ui, "", |ui| {
        for n in 0..notch::COUNT {
            let at = n * notch::STRIDE;
            ui.horizontal(|ui| {
                toggle(ui, &mut v[at + 2], "");
                ui.add_enabled_ui(v[at + 2] >= 0.5, |ui| {
                    row_label(ui, "Frequency:", 64.0);
                    tick_slider(ui, &mut v[at], 20.0..=20_000.0, &[100.0, 1000.0, 10_000.0], SLIDER_W, true);
                    value_field(ui, &mut v[at], 20.0..=20_000.0, "Hz", 1);
                    ui.add_enabled_ui(!fixed, |ui| {
                        row_label(ui, "Gain:", 36.0);
                        tick_slider(ui, &mut v[at + 1], -96.0..=48.0, &[-80.0, -40.0, 0.0, 40.0], 110.0, false);
                        value_field(ui, &mut v[at + 1], -96.0..=48.0, "dB", 1);
                    });
                });
            });
        }
    });
    ui.horizontal(|ui| {
        ui.label("Notch Width:");
        choice_menu(ui, "notch_width", &mut v[notch::WIDTH], &["Narrow", "Very Narrow", "Super Narrow"]);
        ui.add_space(m.space_l);
        toggle(ui, &mut v[notch::ULTRA_QUIET], "Ultra Quiet");
        ui.add_space(m.space_l);
        toggle(ui, &mut v[notch::FIX_GAIN], "Fix Gain to:");
        ui.add_enabled_ui(v[notch::FIX_GAIN] >= 0.5, |ui| {
            value_field(ui, &mut v[notch::FIX_GAIN_DB], -96.0..=48.0, "dB", 1);
        });
    });
}
