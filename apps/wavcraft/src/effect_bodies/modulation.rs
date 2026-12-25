//! Effect dialog bodies for Chorus, Flanger, Phaser, and Chorus/Flanger.

use egui::Ui;

use super::widgets::{count_menu, toggle};
use crate::effect_frame::{SLIDER_W, group, row_label, slider_row, tick_slider, value_field, wide_group};
use crate::theme;

/// Chorus: Characteristics (Voices, Delay Time, Delay Rate, Feedback, Spread, Modulation Depth
/// and Rate, Highest Quality) beside Stereo Width and Output Level.
pub(super) fn chorus(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::modulation::chorus::*;
    const W: f32 = 110.0;
    let half_w = W * 0.5;
    ui.horizontal_top(|ui| {
        group(ui, "Characteristics", |ui| {
            ui.horizontal(|ui| {
                row_label(ui, "Voices:", W);
                count_menu(ui, "chorus_voices", &mut v[VOICES], 1, 12);
            });
            slider_row(ui, "Delay Time:", W, &mut v[DELAY], 0.0..=50.0, &[0.0, 10.0, 20.0, 30.0, 40.0, 50.0], "ms", 1);
            slider_row(ui, "Delay Rate:", W, &mut v[DELAY_RATE], 0.0..=12.0, &[0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0], "Hz", 1);
            slider_row(ui, "Feedback:", W, &mut v[FEEDBACK], 0.0..=50.0, &[0.0, 10.0, 20.0, 30.0, 40.0, 50.0], "%", 1);
            slider_row(ui, "Spread:", W, &mut v[SPREAD], 0.0..=200.0, &[0.0, 50.0, 100.0, 150.0, 200.0], "ms", 0);
            slider_row(ui, "Modulation Depth:", W, &mut v[MOD_DEPTH], 0.0..=15.0, &[0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0], "dB", 1);
            slider_row(ui, "Modulation Rate:", W, &mut v[MOD_RATE], 0.0..=30.0, &[0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0], "Hz", 1);
            ui.horizontal(|ui| {
                ui.add_space(half_w);
                toggle(ui, &mut v[QUALITY], "Highest Quality (utilizes more processing)");
            });
        });
        ui.vertical(|ui| {
            group(ui, "Stereo Width", |ui| {
                toggle(ui, &mut v[AVERAGE], "Average Left & Right channel input");
                toggle(ui, &mut v[BINAURAL], "Add Binaural Cues");
                slider_row(ui, "Stereo Field:", 80.0, &mut v[FIELD], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 0);
            });
            group(ui, "Output Level", |ui| {
                slider_row(ui, "Dry:", 80.0, &mut v[DRY], 0.0..=200.0, &[0.0, 50.0, 100.0, 150.0, 200.0], "%", 0);
                slider_row(ui, "Wet:", 80.0, &mut v[WET], 0.0..=200.0, &[0.0, 50.0, 100.0, 150.0, 200.0], "%", 0);
            });
        });
    });
}

/// Flanger: Characteristics (Initial and Final Delay Time, Stereo Phasing, Feedback,
/// Modulation Rate with its length in beats at 120 BPM), Mode, and Mix from Dry to Wet.
pub(super) fn flanger(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::modulation::flanger::*;
    let pal = theme::pal();
    const W: f32 = 120.0;
    wide_group(ui, "Characteristics", |ui| {
        slider_row(ui, "Initial Delay Time:", W, &mut v[INITIAL], 0.0..=20.0, &[0.0, 5.0, 10.0, 15.0, 20.0], "ms", 2);
        slider_row(ui, "Final Delay Time:", W, &mut v[FINAL], 0.0..=20.0, &[0.0, 5.0, 10.0, 15.0, 20.0], "ms", 2);
        slider_row(ui, "Stereo Phasing:", W, &mut v[PHASING], 0.0..=360.0, &[0.0, 100.0, 200.0, 300.0], "°", 0);
        slider_row(ui, "Feedback:", W, &mut v[FEEDBACK], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 0);
        slider_row(ui, "Modulation Rate:", W, &mut v[RATE], 0.01..=60.0, &[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0], "Hz", 3);
        ui.horizontal(|ui| {
            ui.add_space(W + SLIDER_W);
            ui.label(egui::RichText::new(format!("{:.3} beats", 2.0 / v[RATE].max(0.01))).color(pal.timecode));
        });
    });
    wide_group(ui, "Mode", |ui| {
        toggle(ui, &mut v[INVERTED], "Inverted");
        toggle(ui, &mut v[SPECIAL], "Special Effects");
        toggle(ui, &mut v[SINE], "Sinusoidal");
    });
    slider_row(ui, "Mix:", 60.0, &mut v[MIX], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 0);
}

/// Phaser: Stages, then Intensity, Depth, Mod Rate, Phase Diff, Upper Freq (log), Feedback, Mix
/// and Output Gain.
pub(super) fn phaser(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::modulation::phaser::*;
    const W: f32 = 80.0;
    ui.horizontal(|ui| {
        row_label(ui, "Stages:", W);
        count_menu(ui, "phaser_stages", &mut v[STAGES], 1, 12);
    });
    slider_row(ui, "Intensity:", W, &mut v[INTENSITY], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 1);
    slider_row(ui, "Depth:", W, &mut v[DEPTH], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 1);
    slider_row(ui, "Mod Rate:", W, &mut v[RATE], 0.0..=5.0, &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0], "Hz", 2);
    slider_row(ui, "Phase Diff:", W, &mut v[PHASE_DIFF], -180.0..=180.0, &[-180.0, -100.0, 0.0, 100.0, 180.0], "°", 0);
    ui.horizontal(|ui| {
        row_label(ui, "Upper Freq:", W);
        tick_slider(ui, &mut v[UPPER], 20.0..=20_000.0, &[20.0, 200.0, 2000.0, 20_000.0], SLIDER_W, true);
        value_field(ui, &mut v[UPPER], 20.0..=20_000.0, "Hz", 0);
    });
    slider_row(ui, "Feedback:", W, &mut v[FEEDBACK], -90.0..=90.0, &[-90.0, -60.0, -30.0, 0.0, 30.0, 60.0, 90.0], "%", 0);
    slider_row(ui, "Mix:", W, &mut v[MIX], 0.0..=100.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], "%", 0);
    slider_row(ui, "Output Gain:", W, &mut v[GAIN], -18.0..=6.0, &[-18.0, -15.0, -10.0, -5.0, 0.0, 5.0], "dB", 1);
}

/// Chorus/Flanger: Mode, then Speed, Width, Intensity and Transience.
pub(super) fn chorus_flanger(ui: &mut Ui, v: &mut [f64]) {
    use wavcraft_core::effects::chorus_flanger::*;
    const W: f32 = 80.0;
    let pct = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0];
    ui.horizontal(|ui| {
        row_label(ui, "Mode:", W + 40.0);
        if ui.radio(v[MODE] < 0.5, "Chorus").clicked() {
            v[MODE] = 0.0;
        }
        if ui.radio(v[MODE] >= 0.5, "Flanger").clicked() {
            v[MODE] = 1.0;
        }
    });
    slider_row(ui, "Speed:", W, &mut v[SPEED], 0.0..=10.0, &[0.0, 2.0, 4.0, 6.0, 8.0, 10.0], "Hz", 1);
    slider_row(ui, "Width:", W, &mut v[WIDTH], 0.0..=100.0, &pct, "%", 0);
    slider_row(ui, "Intensity:", W, &mut v[INTENSITY], 0.0..=100.0, &pct, "%", 0);
    slider_row(ui, "Transience:", W, &mut v[TRANSIENCE], 0.0..=100.0, &pct, "%", 0);
}
