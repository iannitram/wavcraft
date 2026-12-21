//! Effect dialog bodies for Hard Limiter, Single-band Compressor, Tube-modeled Compressor, and
//! Multiband Compressor.

use egui::Ui;

use super::widgets::toggle;
use super::{CHECK_INDENT, LABEL_W};
use crate::effect_frame::{group, row_label, slider_row, value_field};

/// Hard Limiter: Peak / True Peak, Maximum Amplitude, Input Boost, Look-Ahead Time, Release Time
/// and Link Channels.
pub(super) fn hard_limiter(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::compressors::limiter::{BOOST_DB, LINK, LOOKAHEAD, MAX_DB, MODE, RELEASE};
    ui.horizontal(|ui| {
        ui.add_space(CHECK_INDENT);
        ui.radio_value(&mut v[MODE], 0.0, "Peak");
        ui.radio_value(&mut v[MODE], 1.0, "True Peak");
    });
    slider_row(ui, "Maximum Amplitude:", LABEL_W, &mut v[MAX_DB], -100.0..=0.0, &[-100.0, -80.0, -60.0, -40.0, -20.0, 0.0], "dB", 1);
    slider_row(ui, "Input Boost:", LABEL_W, &mut v[BOOST_DB], -100.0..=50.0, &[-100.0, -50.0, 0.0, 50.0], "dB", 1);
    slider_row(ui, "Look-Ahead Time:", LABEL_W, &mut v[LOOKAHEAD], 1.0..=20.0, &[6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0], "ms", 0);
    slider_row(ui, "Release Time:", LABEL_W, &mut v[RELEASE], 10.0..=200.0, &[50.0, 100.0, 150.0, 200.0], "ms", 0);
    ui.horizontal(|ui| {
        ui.add_space(CHECK_INDENT);
        toggle(ui, &mut v[LINK], "Link Channels");
    });
}

/// Single-band Compressor: Threshold, Ratio, Attack, Release and Output Gain sliders.
pub(super) fn single_band_compressor(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::compressors::comp::{ATTACK, GAIN, RATIO, RELEASE, THRESHOLD};
    slider_row(ui, "Threshold:", LABEL_W, &mut v[THRESHOLD], -60.0..=0.0, &[-60.0, -50.0, -40.0, -30.0, -20.0, -10.0, 0.0], "dB", 1);
    slider_row(ui, "Ratio:", LABEL_W, &mut v[RATIO], 1.0..=30.0, &[5.0, 10.0, 15.0, 20.0, 25.0, 30.0], "x:1", 1);
    slider_row(ui, "Attack:", LABEL_W, &mut v[ATTACK], 0.0..=500.0, &[0.0, 100.0, 200.0, 300.0, 400.0, 500.0], "ms", 1);
    slider_row(ui, "Release:", LABEL_W, &mut v[RELEASE], 0.0..=5000.0, &[0.0, 1000.0, 2000.0, 3000.0, 4000.0, 5000.0], "ms", 1);
    slider_row(ui, "Output Gain:", LABEL_W, &mut v[GAIN], -30.0..=30.0, &[-30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0], "dB", 1);
}

/// Tube-modeled Compressor: Threshold, Output Gain, Ratio, Attack and Release as value fields.
pub(super) fn tube_compressor(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::compressors::comp::{ATTACK, GAIN, RATIO, RELEASE, THRESHOLD};
    group(ui, "", |ui| {
        for (label, i, range, unit) in [
            ("Threshold:", THRESHOLD, -60.0..=0.0, "dB"),
            ("Output Gain:", GAIN, -30.0..=30.0, "dB"),
            ("Ratio:", RATIO, 1.0..=30.0, "x:1"),
            ("Attack:", ATTACK, 0.0..=500.0, "ms"),
            ("Release:", RELEASE, 0.0..=5000.0, "ms"),
        ] {
            ui.horizontal(|ui| {
                row_label(ui, label, LABEL_W);
                value_field(ui, &mut v[i], range, unit, 1);
            });
        }
    });
}

/// Multiband Compressor: the crossovers, four band columns (S and B, Thresh, Gain, Ratio, Attack,
/// Release), the Limiter box, Output Gain and the Options.
pub(super) fn multiband_compressor(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::compressors::multiband as mb;
    ui.horizontal(|ui| {
        ui.label("Crossover:");
        for (label, i) in [("Low:", mb::LOW), ("Mid:", mb::MID), ("High:", mb::HIGH)] {
            row_label(ui, label, 36.0);
            value_field(ui, &mut v[i], 20.0..=22_000.0, "Hz", 0);
        }
    });
    ui.horizontal_top(|ui| {
        for b in 0..4 {
            let at = mb::BAND + b * mb::STRIDE;
            group(ui, &format!("Band {}", b + 1), |ui| {
                ui.horizontal(|ui| {
                    toggle(ui, &mut v[at + 5], "S");
                    toggle(ui, &mut v[at + 6], "B");
                });
                for (label, k, range, unit) in [
                    ("Thresh:", 0, -60.0..=0.0, "dB"),
                    ("Gain:", 1, -18.0..=18.0, "dB"),
                    ("Ratio:", 2, 1.0..=30.0, ":1"),
                    ("Attack:", 3, 0.0..=500.0, "ms"),
                    ("Release:", 4, 0.0..=5000.0, "ms"),
                ] {
                    ui.horizontal(|ui| {
                        row_label(ui, label, 50.0);
                        value_field(ui, &mut v[at + k], range, unit, 1);
                    });
                }
            });
        }
        ui.vertical(|ui| {
            group(ui, "Output Gain", |ui| {
                value_field(ui, &mut v[mb::OUTPUT_GAIN], -18.0..=18.0, "dB", 1);
            });
            group(ui, "Limiter", |ui| {
                toggle(ui, &mut v[mb::LIMIT_BYPASS], "B");
                for (label, i, range, unit) in [
                    ("Thresh:", mb::LIMIT_THRESHOLD, -60.0..=0.0, "dB"),
                    ("Margin:", mb::LIMIT_MARGIN, -60.0..=0.0, "dB"),
                    ("Attack:", mb::LIMIT_ATTACK, 0.0..=500.0, "ms"),
                    ("Release:", mb::LIMIT_RELEASE, 0.0..=5000.0, "ms"),
                ] {
                    ui.horizontal(|ui| {
                        row_label(ui, label, 50.0);
                        value_field(ui, &mut v[i], range, unit, 1);
                    });
                }
            });
            group(ui, "Options", |ui| {
                toggle(ui, &mut v[mb::SPECTRUM_INPUT], "Spectrum on Input");
                toggle(ui, &mut v[mb::BRICKWALL], "Brickwall Limiter");
                toggle(ui, &mut v[mb::LINK_BANDS], "Link Band Controls");
            });
        });
    });
}
