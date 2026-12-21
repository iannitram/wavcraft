//! Effect dialog bodies for Stereo Expander, Graphic Phase Shifter, and Scientific Filter.

use egui::{Ui, vec2};

use super::widgets::{choice_menu, count_menu, response_graph, toggle};
use super::{BAND_H, LABEL_W, SCALE_WORD_W};
use crate::effect_frame::{group, row_label, slider_row, tick_slider, value_field};
use crate::theme;

/// Stereo Expander: Center Channel Pan (Left, Center, Right) and Stereo Expand (Narrow, Normal,
/// Wide).
pub(super) fn stereo_expander(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::stereo_expander::{EXPAND, PAN};
    let pal = theme::pal();
    slider_row(ui, "Center Channel Pan:", LABEL_W, &mut v[PAN], -100.0..=100.0, &[-100.0, -50.0, 0.0, 50.0, 100.0], "", 0);
    ui.horizontal(|ui| {
        ui.add_space(LABEL_W);
        for w in ["Left", "Center", "Right"] {
            ui.add_sized(vec2(SCALE_WORD_W, theme::metrics().text_9), egui::Label::new(egui::RichText::new(w).color(pal.text_dim)));
        }
    });
    slider_row(ui, "Stereo Expand:", LABEL_W, &mut v[EXPAND], 0.0..=300.0, &[0.0, 50.0, 100.0, 150.0, 200.0, 250.0, 300.0], "%", 0);
    ui.horizontal(|ui| {
        ui.add_space(LABEL_W);
        for w in ["Narrow", "Normal", "Wide"] {
            ui.add_sized(vec2(SCALE_WORD_W, theme::metrics().text_9), egui::Label::new(egui::RichText::new(w).color(pal.text_dim)));
        }
    });
}

/// Graphic Phase Shifter: the phase curve over frequency, Spline Curves, Frequency Scale, Range,
/// Channel and FFT Size, then the points as Frequency and Phase rows.
pub(super) fn graphic_phase_shifter(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::graphic_phase_shifter::{CHANNEL, COUNT, FFT_SIZE, MAX_POINTS, POINTS, PhaseCurve, RANGE, SCALE, SPLINE};
    let m = theme::metrics();
    let range = if v[RANGE] >= 0.5 { 360.0 } else { 180.0 };
    let curve = PhaseCurve::from_params(v);
    response_graph(ui, range, -range, range / 4.0, |hz| curve.at(hz));
    ui.add_space(m.space_6);
    ui.horizontal(|ui| {
        toggle(ui, &mut v[SPLINE], "Spline Curves");
    });
    ui.horizontal(|ui| {
        row_label(ui, "Frequency Scale:", LABEL_W);
        ui.radio_value(&mut v[SCALE], 0.0, "Linear");
        ui.radio_value(&mut v[SCALE], 1.0, "Logarithmic");
    });
    ui.horizontal(|ui| {
        row_label(ui, "Range:", LABEL_W);
        ui.radio_value(&mut v[RANGE], 0.0, "180\u{b0}");
        ui.radio_value(&mut v[RANGE], 1.0, "360\u{b0}");
    });
    ui.horizontal(|ui| {
        row_label(ui, "Channel:", LABEL_W);
        choice_menu(ui, "gps_channel", &mut v[CHANNEL], &["Both", "Left", "Right"]);
    });
    ui.horizontal(|ui| {
        row_label(ui, "FFT Size:", LABEL_W);
        choice_menu(ui, "gps_fft", &mut v[FFT_SIZE], &["4096", "8192", "16384", "32768"]);
    });
    group(ui, "Points", |ui| {
        ui.horizontal(|ui| {
            row_label(ui, "Points:", LABEL_W);
            count_menu(ui, "gps_points", &mut v[COUNT], 2, MAX_POINTS);
        });
        let n = (v[COUNT].round() as usize).clamp(2, MAX_POINTS);
        egui::ScrollArea::vertical().max_height(BAND_H).show(ui, |ui| {
            for k in 0..n {
                ui.horizontal(|ui| {
                    row_label(ui, &format!("{}:", k + 1), LABEL_W);
                    value_field(ui, &mut v[POINTS + 2 * k], 0.0..=24_000.0, "Hz", 2);
                    value_field(ui, &mut v[POINTS + 2 * k + 1], -range..=range, "\u{b0}", 2);
                });
            }
        });
    });
}

/// Scientific Filter: the frequency response graph, Types, Modes and Gain, then Cutoff and High
/// Cutoff, Order or Transition Bandwidth, Stop Attn and Pass ripple.
pub(super) fn scientific_filter(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::scientific_filter::{
        BY_TRANSITION, CUTOFF, Design, GAIN, HIGH_CUTOFF, HIGH_WIDTH, MODE, ORDER, PASS_RIPPLE, STOP_ATTN, TRANSITION, TYPE,
    };
    let m = theme::metrics();
    let design = Design::new(v, 48_000.0);
    response_graph(ui, 5.0, -45.0, 5.0, |hz| design.response_db(hz, 48_000.0));
    ui.add_space(m.space_6);
    ui.horizontal(|ui| {
        ui.label("Types:");
        choice_menu(ui, "sci_type", &mut v[TYPE], &["Bessel", "Butterworth", "Chebychev", "Elliptical"]);
        ui.label("Modes:");
        choice_menu(ui, "sci_mode", &mut v[MODE], &["LowPass", "HighPass", "BandPass", "BandStop"]);
        row_label(ui, "Gain:", 40.0);
        tick_slider(ui, &mut v[GAIN], -50.0..=50.0, &[-50.0, 0.0, 50.0], 90.0, false);
        value_field(ui, &mut v[GAIN], -50.0..=50.0, "dB", 1);
    });
    let band = v[MODE] >= 1.5;
    let by_t = v[BY_TRANSITION] >= 0.5;
    let butter = v[TYPE].round() as i64 == 1;
    group(ui, "", |ui| {
        ui.horizontal(|ui| {
            row_label(ui, "Cutoff:", 90.0);
            value_field(ui, &mut v[CUTOFF], 1.0..=24_000.0, "Hz", 2);
            ui.add_enabled_ui(band, |ui| {
                row_label(ui, "High Cutoff:", 90.0);
                value_field(ui, &mut v[HIGH_CUTOFF], 1.0..=24_000.0, "Hz", 2);
            });
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut v[BY_TRANSITION], 0.0, "Order:");
            ui.add_enabled_ui(!by_t, |ui| value_field(ui, &mut v[ORDER], 1.0..=80.0, "", 0));
            ui.radio_value(&mut v[BY_TRANSITION], 1.0, "Transition Bandwidth:");
            ui.add_enabled_ui(by_t, |ui| value_field(ui, &mut v[TRANSITION], 0.1..=10_000.0, "Hz", 2));
            ui.add_enabled_ui(by_t && band, |ui| {
                ui.label("High width:");
                value_field(ui, &mut v[HIGH_WIDTH], 0.1..=10_000.0, "Hz", 2);
            });
        });
        ui.horizontal(|ui| {
            ui.add_enabled_ui(by_t, |ui| {
                row_label(ui, "Stop Attn:", 90.0);
                value_field(ui, &mut v[STOP_ATTN], 1.0..=120.0, "dB", 0);
            });
            ui.add_enabled_ui(!butter && v[TYPE].round() as i64 != 0, |ui| {
                row_label(ui, "Pass ripple:", 90.0);
                value_field(ui, &mut v[PASS_RIPPLE], 0.0..=6.0, "dB", 2);
            });
        });
    });
}
