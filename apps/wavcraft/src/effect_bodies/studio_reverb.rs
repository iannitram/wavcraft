//! Bespoke Audition-style dialog body for Studio Reverb (`Effects > Reverb > Studio Reverb`).

use egui::Ui;
use wavcraft_core::effects::studio_reverb;

use super::LABEL_W;
use crate::effect_frame::{SLIDER_W, row_label, slider_row, tick_slider, value_field, wide_group};
use crate::theme;

const PCT: [f64; 6] = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0];
const ROOM_TICKS: [f64; 5] = [20.0, 40.0, 60.0, 80.0, 100.0];
const DECAY_TICKS: [f64; 6] = [200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0];
const HI_CUT_TICKS: [f64; 6] = [20.0, 100.0, 500.0, 2000.0, 6000.0, 20_000.0];
const LO_CUT_TICKS: [f64; 6] = [20.0, 60.0, 200.0, 800.0, 2000.0, 4000.0];

fn log_slider_row(ui: &mut Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, ticks: &[f64], unit: &str) {
    ui.horizontal(|ui| {
        row_label(ui, label, LABEL_W);
        tick_slider(ui, v, range.clone(), ticks, SLIDER_W, true);
        value_field(ui, v, range, unit, 0);
    });
}

/// Studio Reverb dialog body: Characteristics box (8 sliders) above Output Level box (Dry, Wet).
pub(super) fn studio_reverb(ui: &mut Ui, v: &mut [f64]) {
    let m = theme::metrics();
    wide_group(ui, "Characteristics", |ui| {
        slider_row(ui, "Room Size:", LABEL_W, &mut v[studio_reverb::ROOM_SIZE], 1.0..=100.0, &ROOM_TICKS, "", 0);
        log_slider_row(ui, "Decay:", &mut v[studio_reverb::DECAY_MS], 200.0..=10_000.0, &DECAY_TICKS, "ms");
        slider_row(ui, "Early Reflections:", LABEL_W, &mut v[studio_reverb::EARLY_REFLECTIONS], 0.0..=100.0, &PCT, "%", 0);
        slider_row(ui, "Width:", LABEL_W, &mut v[studio_reverb::WIDTH], 0.0..=100.0, &PCT, "", 0);
        log_slider_row(ui, "High Frequency Cut:", &mut v[studio_reverb::HIGH_CUT_HZ], 20.0..=20_000.0, &HI_CUT_TICKS, "Hz");
        log_slider_row(ui, "Low Frequency Cut:", &mut v[studio_reverb::LOW_CUT_HZ], 20.0..=4000.0, &LO_CUT_TICKS, "Hz");
        slider_row(ui, "Damping:", LABEL_W, &mut v[studio_reverb::DAMPING], 0.0..=100.0, &PCT, "%", 0);
        slider_row(ui, "Diffusion:", LABEL_W, &mut v[studio_reverb::DIFFUSION], 0.0..=100.0, &PCT, "%", 0);
    });
    ui.add_space(m.space_6);
    wide_group(ui, "Output Level", |ui| {
        slider_row(ui, "Dry:", LABEL_W, &mut v[studio_reverb::DRY], 0.0..=100.0, &PCT, "%", 0);
        slider_row(ui, "Wet:", LABEL_W, &mut v[studio_reverb::WET], 0.0..=100.0, &PCT, "%", 0);
    });
}
