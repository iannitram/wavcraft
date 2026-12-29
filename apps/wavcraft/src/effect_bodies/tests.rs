//! Unit tests for effect dialog bodies, parameter guards, and response graph bounds.

use super::widgets::response_graph;
use super::{BodyState, audition_title, bespoke_min_len, body, nice_ticks, normalize};

#[test]
fn nice_ticks_land_on_round_numbers_inside_the_range() {
    assert_eq!(nice_ticks(-80.0, 40.0, false), vec![-80.0, -60.0, -40.0, -20.0, 0.0, 20.0, 40.0]);
    assert_eq!(nice_ticks(0.0, 100.0, false), vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
    assert_eq!(nice_ticks(20.0, 20_000.0, true), vec![100.0, 1000.0, 10_000.0]);
    assert_eq!(nice_ticks(5.0, 5.0, false), vec![5.0]);
}

#[test]
fn titles_follow_audition() {
    assert_eq!(audition_title("graphic_eq", "Graphic EQ", &[1.0]), "Graphic Equalizer (20 Bands)");
    assert_eq!(audition_title("amplify", "Amplify", &[]), "Amplify");
}

#[test]
fn short_values_fall_back_to_generic_without_panicking() {
    const BESPOKE_IDS: [&str; 31] = [
        "amplify",
        "channel_mixer",
        "deesser",
        "dehummer",
        "graphic_eq",
        "pitch_shift",
        "notch",
        "delay",
        "speech_leveler",
        "dynamics",
        "echo",
        "analog_delay",
        "chorus",
        "flanger",
        "phaser",
        "guitar_suite",
        "chorus_flanger",
        "hard_limiter",
        "single_band_compressor",
        "tube_compressor",
        "multiband_compressor",
        "dynamics_processing",
        "stereo_expander",
        "graphic_phase_shifter",
        "fft_filter",
        "center_channel",
        "distortion",
        "scientific_filter",
        "vocal_enhancer",
        "mastering",
        "studio_reverb",
    ];
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for id in BESPOKE_IDS {
            let required = bespoke_min_len(id).expect("every bespoke effect declares a minimum length");
            assert!(required > 0, "{id} requires at least one parameter");
            let mut state = BodyState { mixer_tab: 1, dynproc_tab: 1, distortion_linked: true, center_tab: 1 };
            body(ui, id, &[], &mut [], &mut state, 2);
            let mut short = vec![0.0; required - 1];
            body(ui, id, &[], &mut short, &mut state, 2);
        }
        normalize(ui, &mut []);
    });
    output.textures_delta.clear();
}

#[test]
fn response_graph_returns_early_on_degenerate_inputs() {
    let ctx = egui::Context::default();
    let calls = std::cell::Cell::new(0usize);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        for (top, bottom, step) in
            [(0.0, 0.0, 5.0), (10.0, -10.0, 0.0), (10.0, -10.0, -5.0), (10.0, -10.0, f64::NAN), (10.0, -10.0, f64::INFINITY), (f64::NAN, -10.0, 5.0)]
        {
            response_graph(ui, top, bottom, step, |_| {
                calls.set(calls.get() + 1);
                0.0
            });
        }
    });
    output.textures_delta.clear();
    assert_eq!(calls.get(), 0, "degenerate response_graph inputs must return before sampling the curve");
}
