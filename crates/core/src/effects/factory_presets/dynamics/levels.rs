//! Level, de-esser, speech leveler, general dynamics, and hard limiter presets.

use super::super::preset;
use crate::effects::Effect;

pub(in crate::effects::factory_presets) fn amplify(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(in crate::effects::factory_presets) fn deesser(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(in crate::effects::factory_presets) fn speech_leveler(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(in crate::effects::factory_presets) fn dynamics(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // AutoGate (on, threshold, attack, release, hold), Compressor (on, threshold, ratio,
    // attack, release, makeup), Expander (on, threshold, ratio), Limiter (on, threshold,
    // release). "Soft Clip" loads the defaults in Audition too.
    #[allow(clippy::type_complexity)]
    let list: [(&'static str, [f64; 5], [f64; 6], [f64; 3], [f64; 3]); 10] = [
        ("All Dynamics Active", [1.0, -27.5, 1.0, 125.0, 11.1], [1.0, -20.0, 1.0, 1.0, 50.0, 5.8], [1.0, -20.0, 2.8], [1.0, -20.0, 71.1]),
        ("AutoGate", [1.0, -11.2, 1.0, 86.7, 1.0], [0.0, -20.0, 1.0, 1.0, 50.0, 0.0], [0.0, -20.0, 1.0], [0.0, -1.0, 50.0]),
        ("Expand", [0.0, -20.0, 1.0, 100.0, 1.0], [0.0, -20.0, 1.0, 1.0, 50.0, 0.0], [1.0, -20.0, 2.5], [0.0, -1.0, 50.0]),
        ("Hard Compression", [0.0, -20.0, 1.0, 86.7, 1.0], [1.0, -48.7, 3.0, 0.7, 50.0, 19.1], [0.0, -20.0, 2.5], [0.0, -1.0, 50.0]),
        ("Hard Limiting", [0.0, -20.0, 1.0, 100.0, 1.0], [0.0, -20.0, 1.0, 1.0, 50.0, 0.0], [0.0, -20.0, 1.0], [1.0, -30.9, 173.3]),
        ("Limiting", [0.0, -20.0, 1.0, 100.0, 1.0], [0.0, -20.0, 1.0, 1.0, 50.0, 0.0], [0.0, -20.0, 1.0], [1.0, -11.6, 73.5]),
        ("Medium Compression", [0.0, -20.0, 1.0, 100.0, 1.0], [1.0, -48.2, 2.2, 1.0, 50.0, 11.7], [0.0, -20.0, 1.0], [0.0, -1.0, 50.0]),
        ("Noise Gate", [1.0, -23.1, 4.3, 86.7, 1.0], [0.0, -20.0, 1.0, 1.0, 50.0, 0.0], [0.0, -20.0, 2.5], [0.0, -1.0, 50.0]),
        ("Soft Clip", [0.0, -20.0, 1.0, 100.0, 1.0], [0.0, -20.0, 1.0, 1.0, 50.0, 0.0], [0.0, -20.0, 1.0], [0.0, -1.0, 50.0]),
        ("Soft Compression", [0.0, -60.0, 0.1, 50.0, 0.1], [1.0, -12.3, 1.9, 1.0, 50.0, 3.3], [0.0, -20.0, 1.0], [0.0, -1.0, 50.0]),
    ];
    for (name, g, c, x, l) in list {
        let set = [
            ("gate_on", g[0]),
            ("autogate_db", g[1]),
            ("gate_attack_ms", g[2]),
            ("gate_release_ms", g[3]),
            ("gate_hold_ms", g[4]),
            ("comp_on", c[0]),
            ("comp_db", c[1]),
            ("comp_ratio", c[2]),
            ("attack_ms", c[3]),
            ("release_ms", c[4]),
            ("makeup_db", c[5]),
            ("expand_on", x[0]),
            ("gate_db", x[1]),
            ("expand_ratio", x[2]),
            ("limit_on", l[0]),
            ("limit_db", l[1]),
            ("limit_release_ms", l[2]),
        ];
        out.push(preset(e, name, &set));
    }
}

pub(in crate::effects::factory_presets) fn hard_limiter(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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
