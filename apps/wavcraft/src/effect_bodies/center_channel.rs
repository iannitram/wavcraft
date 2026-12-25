//! The Center Channel Extractor dialog body: an Extraction and a Discrimination tab, the center
//! and side levels beside them, and FFT Size, Overlays and Window Width under Advanced.

use egui::{Ui, vec2};
use wavcraft_core::effects::center_channel::{
    AMP_BANDWIDTH, AMP_DISCRIMINATION, BLEED, CENTER_DB, DECAY, DELAY, END_HZ, EXTRACT, EXTRACTS, FFT_SIZE, FFT_SIZES, OVERLAYS, PAN, PHASE,
    PHASE_DISCRIMINATION, RANGE, RANGES, SIDE_DB, START_HZ, WINDOW_WIDTH, range_hz,
};

use super::widgets::{choice_menu, count_menu};
use super::{BAND_H, BodyState};
use crate::effect_frame::{band_slider, row_label, slider_row, value_field};
use crate::theme;

/// Width of the label column: "Amplitude Discrimination:" is the longest.
const LABELS_W: f32 = 160.0;
/// Width of the two tabs' area, so the levels stay put when the tab changes.
const TABS_W: f32 = 420.0;
/// Width of each level's column, and how far its slider goes either way.
const LEVEL_W: f32 = 96.0;
const LEVEL_SPAN: f64 = 48.0;
/// The last entry of the Extract and Frequency Range menus is Custom.
const CUSTOM_EXTRACT: f64 = 4.0;
const CUSTOM_RANGE: f64 = 4.0;
const TOP_HZ: f64 = 24_000.0;

pub(super) fn center_channel(ui: &mut Ui, v: &mut [f64], state: &mut BodyState) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(TABS_W);
            ui.horizontal(|ui| {
                for (n, name) in ["Extraction", "Discrimination"].iter().enumerate() {
                    if ui.selectable_label(state.center_tab == n, *name).clicked() {
                        state.center_tab = n;
                    }
                }
            });
            if state.center_tab == 0 { extraction(ui, v) } else { discrimination(ui, v) }
        });
        level(ui, "Center Channel Level", &mut v[CENTER_DB]);
        level(ui, "Side Channel Levels", &mut v[SIDE_DB]);
    });
    egui::CollapsingHeader::new("Advanced").id_salt("center_advanced").show(ui, |ui| {
        ui.horizontal(|ui| {
            dim(ui, "FFT Size:");
            choice_menu(ui, "center_fft", &mut v[FFT_SIZE], FFT_SIZES);
            dim(ui, "Overlays:");
            count_menu(ui, "center_overlays", &mut v[OVERLAYS], 2, 12);
            dim(ui, "Window Width:");
            value_field(ui, &mut v[WINDOW_WIDTH], 10.0..=100.0, "%", 1);
        });
    });
}

fn dim(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(theme::pal().text_dim));
}

fn level(ui: &mut Ui, title: &str, value: &mut f64) {
    ui.push_id(title, |ui| {
        ui.vertical(|ui| {
            ui.set_width(LEVEL_W);
            dim(ui, title);
            band_slider(ui, value, LEVEL_SPAN, 10.0, BAND_H, LEVEL_W, true);
            ui.allocate_ui(vec2(LEVEL_W, theme::metrics().control_height), |ui| value_field(ui, value, -LEVEL_SPAN..=LEVEL_SPAN, "dB", 1));
        });
    });
}

fn extraction(ui: &mut Ui, v: &mut [f64]) {
    ui.horizontal(|ui| {
        row_label(ui, "Extract:", LABELS_W);
        choice_menu(ui, "center_extract", &mut v[EXTRACT], EXTRACTS);
    });
    ui.add_enabled_ui(v[EXTRACT].round() == CUSTOM_EXTRACT, |ui| {
        slider_row(ui, "Phase Angle:", LABELS_W, &mut v[PHASE], -180.0..=180.0, &[-180.0, -90.0, 0.0, 90.0, 180.0], "\u{b0}", 0);
        slider_row(ui, "Pan:", LABELS_W, &mut v[PAN], -100.0..=100.0, &[-100.0, -50.0, 0.0, 50.0, 100.0], "%", 0);
        slider_row(ui, "Delay:", LABELS_W, &mut v[DELAY], -5.0..=5.0, &[-5.0, -3.0, -1.0, 1.0, 3.0, 5.0], "ms", 2);
    });
    let before = v[RANGE];
    ui.horizontal(|ui| {
        row_label(ui, "Frequency Range:", LABELS_W);
        // Going to Custom starts from the range that was chosen.
        let named = range_hz(v);
        choice_menu(ui, "center_range", &mut v[RANGE], RANGES);
        if before.round() != CUSTOM_RANGE && v[RANGE].round() == CUSTOM_RANGE {
            (v[START_HZ], v[END_HZ]) = named;
        }
    });
    ui.add_enabled_ui(v[RANGE].round() == CUSTOM_RANGE, |ui| {
        ui.horizontal(|ui| {
            let (mut start, mut end) = range_hz(v);
            row_label(ui, "Start:", LABELS_W);
            let moved = value_field(ui, &mut start, 0.0..=TOP_HZ, "Hz", 0).changed();
            dim(ui, "End:");
            if value_field(ui, &mut end, 0.0..=TOP_HZ, "Hz", 0).changed() || moved {
                (v[START_HZ], v[END_HZ]) = (start.min(end), end.max(start));
            }
        });
    });
}

fn discrimination(ui: &mut Ui, v: &mut [f64]) {
    let forty = [0.0, 10.0, 20.0, 30.0, 40.0];
    let hundred = [0.0, 20.0, 40.0, 60.0, 80.0, 100.0];
    slider_row(ui, "Crossover Bleed:", LABELS_W, &mut v[BLEED], 0.0..=100.0, &hundred, "%", 0);
    slider_row(ui, "Phase Discrimination:", LABELS_W, &mut v[PHASE_DISCRIMINATION], 0.0..=20.0, &[0.0, 5.0, 10.0, 15.0, 20.0], "\u{b0}", 1);
    slider_row(ui, "Amplitude Discrimination:", LABELS_W, &mut v[AMP_DISCRIMINATION], 0.0..=40.0, &forty, "dB", 1);
    slider_row(ui, "Amplitude BandWidth:", LABELS_W, &mut v[AMP_BANDWIDTH], 0.0..=40.0, &forty, "dB", 1);
    slider_row(ui, "Spectral Decay Rate:", LABELS_W, &mut v[DECAY], 0.0..=100.0, &hundred, "ms/60dB", 0);
}
