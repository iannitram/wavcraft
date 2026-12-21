//! Effect dialog bodies for Delay, Echo, and Analog Delay.

use egui::Ui;

use super::BAND_H;
use super::widgets::toggle;
use crate::effect_frame::{SLIDER_W, band_slider, group, row_label, slider_row, tick_slider, tick_text, value_field};
use crate::theme;

/// Delay: a Left Channel and a Right Channel box (Delay Time -500 to 500 ms, Mix from Dry to Wet,
/// Invert), then Delay Time Units (milliseconds only, so greyed out).
pub(super) fn delay(ui: &mut Ui, v: &mut [f64]) {
    let pal = theme::pal();
    let m = theme::metrics();
    for (title, at) in [("Left Channel", 0), ("Right Channel", 3)] {
        group(ui, title, |ui| {
            slider_row(ui, "Delay Time:", 80.0, &mut v[at], -500.0..=500.0, &[-400.0, -200.0, 0.0, 200.0, 400.0], "ms", 2);
            slider_row(ui, "Mix:", 80.0, &mut v[at + 1], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 0);
            ui.horizontal(|ui| {
                ui.add_space(m.text_field_narrow_width + m.space_s);
                ui.label(egui::RichText::new("Dry").size(m.text_9).color(pal.text_dim));
                ui.add_space(SLIDER_W - m.text_field_compact_width);
                ui.label(egui::RichText::new("Wet").size(m.text_9).color(pal.text_dim));
            });
            ui.horizontal(|ui| {
                ui.add_space(m.divider_corner_hit_size);
                toggle(ui, &mut v[at + 2], "Invert");
            });
        });
    }
    ui.horizontal(|ui| {
        ui.label("Delay Time Units:");
        ui.add_enabled_ui(false, |ui| {
            egui::ComboBox::from_id_salt("delay_units").selected_text("ms").show_ui(ui, |_| {});
        });
    });
}

/// Echo: Left Channel and Right Channel boxes (Delay Time, Feedback, Echo Level) beside the
/// Successive Echo Equalization (eight vertical +/-15 dB sliders), then Delay Time Units, Lock
/// Left & Right and Echo Bounce.
pub(super) fn echo(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::echo::{BOUNCE, EQ, EQ_HZ, LOCK, RIGHT_MS};
    let pal = theme::pal();
    let lock = v[LOCK] >= 0.5;
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            for (title, at) in [("Left Channel", 0), ("Right Channel", RIGHT_MS)] {
                group(ui, title, |ui| {
                    let before = [v[at], v[at + 1], v[at + 2]];
                    slider_row(ui, "Delay Time:", 80.0, &mut v[at], 1.0..=2000.0, &[0.0, 500.0, 1000.0, 1500.0, 2000.0], "ms", 2);
                    slider_row(ui, "Feedback:", 80.0, &mut v[at + 1], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 2);
                    slider_row(ui, "Echo Level:", 80.0, &mut v[at + 2], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 2);
                    if lock {
                        let other = RIGHT_MS - at;
                        for k in 0..3 {
                            if v[at + k] != before[k] {
                                v[other + k] = v[at + k];
                            }
                        }
                    }
                });
            }
        });
        group(ui, "Successive Echo Equalization", |ui| {
            ui.horizontal(|ui| {
                for (k, hz) in EQ_HZ.iter().enumerate() {
                    ui.vertical(|ui| {
                        ui.set_width(40.0);
                        ui.label(egui::RichText::new(tick_text(*hz)).color(pal.text_dim));
                        band_slider(ui, &mut v[EQ + k], 15.0, 5.0, BAND_H, 40.0, k == 0 || k + 1 == EQ_HZ.len());
                        ui.label(egui::RichText::new(format!("{:.1}", v[EQ + k])).color(pal.timecode));
                    });
                }
            });
        });
    });
    let m = theme::metrics();
    ui.horizontal(|ui| {
        ui.label("Delay Time Units:");
        ui.add_enabled_ui(false, |ui| {
            egui::ComboBox::from_id_salt("echo_units").selected_text("ms").show_ui(ui, |_| {});
        });
        ui.add_space(m.space_l);
        if toggle(ui, &mut v[LOCK], "Lock Left & Right") && v[LOCK] >= 0.5 {
            for k in 0..3 {
                v[RIGHT_MS + k] = v[k];
            }
        }
        ui.add_space(m.space_l);
        toggle(ui, &mut v[BOUNCE], "Echo Bounce");
    });
}

/// Analog Delay: Mode radio buttons, then Dry Out, Wet Out, Delay (log, 10 ms to 8 s), Feedback,
/// Trash and Spread.
pub(super) fn analog_delay(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::analog_delay::{DELAY, DRY, FEEDBACK, MODE, MODES, SPREAD, TRASH, WET};
    const W: f32 = 70.0;
    const PCT: [f64; 6] = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0];
    const PCT2: [f64; 5] = [0.0, 50.0, 100.0, 150.0, 200.0];
    ui.horizontal(|ui| {
        row_label(ui, "Mode:", W + 60.0);
        for (k, name) in MODES.iter().enumerate() {
            if ui.radio(v[MODE] as usize == k, *name).clicked() {
                v[MODE] = k as f64;
            }
        }
    });
    slider_row(ui, "Dry Out:", W, &mut v[DRY], 0.0..=100.0, &PCT, "%", 0);
    slider_row(ui, "Wet Out:", W, &mut v[WET], 0.0..=100.0, &PCT, "%", 0);
    ui.horizontal(|ui| {
        row_label(ui, "Delay:", W);
        tick_slider(ui, &mut v[DELAY], 10.0..=8000.0, &[10.0, 100.0, 1000.0, 8000.0], SLIDER_W, true);
        value_field(ui, &mut v[DELAY], 10.0..=8000.0, "ms", 0);
    });
    slider_row(ui, "Feedback:", W, &mut v[FEEDBACK], 0.0..=200.0, &PCT2, "%", 0);
    slider_row(ui, "Trash:", W, &mut v[TRASH], 0.0..=100.0, &PCT, "%", 0);
    slider_row(ui, "Spread:", W, &mut v[SPREAD], 0.0..=200.0, &PCT2, "%", 0);
}
