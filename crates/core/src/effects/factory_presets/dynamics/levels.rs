//! Amplify, de-esser, speech leveler, and hard limiter factory presets.

use super::super::super::Effect;
use super::super::preset;

pub(in super::super) fn amplify(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    for (name, db) in [
        ("+10dB Boost", 10.0),
        ("+1dB Boost", 1.0),
        ("+3dB Boost", 3.0),
        ("+6dB Boost", 6.0),
        ("-10dB Cut", -10.0),
        ("-1dB Cut", -1.0),
        ("-3dB Cut", -3.0),
        ("-6dB Cut", -6.0),
    ] {
        out.push(preset(e, name, &[("left_db", db), ("right_db", db), ("link", 1.0)]));
    }
}

pub(in super::super) fn deesser(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Mode: 0 Multiband, 1 Broadband.
    for (name, mode, thr, center, bw) in [
        ("4410 - 6100 Hz Ducking", 1.0, -30.0, 5400.0, 1400.0),
        ("4410 - 7000 Hz DeEsser", 0.0, -30.0, 5500.0, 2900.0),
        ("High Voice DeEsser", 0.0, -20.0, 2300.0, 2000.0),
        ("High Voice DeSher", 0.0, -24.0, 5000.0, 5000.0),
        ("Low Voice DeEsser", 0.0, -24.0, 4700.0, 3000.0),
        ("Low Voice DeSher", 0.0, -20.0, 3400.0, 4000.0),
        ("Reduce High-hat bleed", 0.0, -30.0, 7700.0, 7500.0),
    ] {
        out.push(preset(e, name, &[("mode", mode), ("threshold_db", thr), ("frequency_hz", center), ("bandwidth_hz", bw)]));
    }
}

pub(in super::super) fn speech_leveler(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Target, Leveling Amount, Target Dynamic Range, Boost Low Signals, Compressor and its
    // threshold, Noise Gate and its offset.
    for (name, target, amount, range, comp, thr, gate) in [
        ("Careful", -18.0, 50.0, 60.0, 1.0, -1.0, 0.0),
        ("Medium", -18.0, 80.0, 45.0, 1.0, -3.0, 1.0),
        ("Soft", -18.0, 50.0, 45.0, 1.0, -1.0, 1.0),
        ("Strong", -18.0, 100.0, 45.0, 1.0, -9.0, 1.0),
    ] {
        let set = [
            ("target_db", target),
            ("amount", amount),
            ("dynamic_range_db", range),
            ("boost_low", 0.0),
            ("compressor", comp),
            ("comp_threshold_db", thr),
            ("noise_gate", gate),
            ("gate_offset_db", 15.0),
        ];
        out.push(preset(e, name, &set));
    }
}

pub(in super::super) fn hard_limiter(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Mode (0 Peak, 1 True Peak), Maximum Amplitude, Input Boost, Look-Ahead, Release.
    for (name, mode, max, boost, look, release) in [
        ("Distorted", 0.0, -1.0, 30.0, 5.0, 40.0),
        ("Heavy", 0.0, -1.0, 15.0, 7.0, 100.0),
        ("Light", 0.0, -3.0, 3.0, 7.0, 100.0),
        ("Limit to -.1dB", 0.0, -0.1, 6.0, 7.0, 100.0),
        ("Limit to -3dB", 0.0, -3.0, 6.0, 7.0, 100.0),
        ("Limit to -6dB", 0.0, -6.0, 3.0, 7.0, 100.0),
        ("Medium", 0.0, -2.0, 6.0, 7.0, 100.0),
        ("That's one DEAD horse", 0.0, -1.0, 50.0, 10.0, 40.0),
        ("True Peak", 1.0, -1.0, 0.0, 12.0, 200.0),
    ] {
        out.push(preset(e, name, &[("mode", mode), ("max_amplitude_db", max), ("boost_db", boost), ("lookahead_ms", look), ("release_ms", release)]));
    }
}
