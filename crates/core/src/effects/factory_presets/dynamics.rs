//! Dynamics, level, and compressor factory presets.

use super::super::{Effect, compressors};
use super::preset;

pub(super) fn amplify(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(super) fn deesser(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(super) fn speech_leveler(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(super) fn dynamics(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(super) fn hard_limiter(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(super) fn single_band_and_tube(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Both dialogs list the same presets with the same values.
    for (name, threshold, ratio, attack, release, gain) in [
        ("Blissful Bass", -12.9, 4.6, 13.4, 200.0, 3.0),
        ("Brickwall Limiter", -10.0, 20.0, 3.3, 24.0, 10.0),
        ("Generous Allowance", -20.0, 2.0, 13.0, 360.0, 0.0),
        ("Guitar Charmer", -17.0, 3.0, 26.0, 220.0, 0.0),
        ("Light Mastering", -3.6, 2.5, 3.3, 24.0, 2.0),
        ("Low-Mid Enhancer", -9.8, 9.2, 87.6, 1355.9, 9.0),
        ("Metal Face", -33.0, 30.0, 0.5, 450.0, 15.0),
        ("More Punch", -22.7, 18.9, 56.5, 3361.6, 4.2),
        ("Pad Treatment", -25.0, 5.0, 50.0, 1000.0, 15.0),
        ("Pancake Batter", -25.0, 5.0, 1.0, 500.0, 5.0),
        ("Radio Leveler", -12.5, 4.9, 62.2, 2146.9, 4.9),
        ("Vocal Attacker", -27.1, 21.1, 0.0, 3587.6, 20.8),
        ("Vocal Booster", -10.8, 11.8, 93.2, 3559.3, 10.3),
        ("Voice Leveler", -10.0, 12.0, 0.0, 100.0, 0.0),
        ("Voice Over", -16.0, 8.0, 5.0, 100.0, 4.0),
        ("Voice Thickener", -25.0, 4.0, 0.0, 200.0, 12.0),
    ] {
        out.push(preset(
            e,
            name,
            &[("threshold_db", threshold), ("ratio", ratio), ("attack_ms", attack), ("release_ms", release), ("gain_db", gain)],
        ));
    }
}

pub(super) fn multiband_compressor(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    // Crossovers; per band threshold, gain, ratio, attack, release; the limiter's
    // threshold, margin, attack and release; Brickwall; which bands are soloed.
    for (name, xo, bands, limit, brickwall, solo) in [
        (
            "Broadcast",
            [137.0, 1147.0, 6910.0],
            [[-20.2, 1.0, 3.0, 1.0, 100.0], [-17.6, 0.0, 2.0, 1.0, 100.0], [-24.8, 0.0, 2.0, 1.0, 100.0], [-25.0, 3.0, 3.0, 1.0, 100.0]],
            [-10.0, -0.1, 4.0, 500.0],
            true,
            [false, false, false, false],
        ),
        (
            "Classical Master",
            [120.0, 2000.0, 10000.0],
            [[-20.0, 0.0, 1.5, 10.0, 100.0], [-18.0, 0.0, 1.4, 10.0, 100.0], [-18.0, 0.0, 1.4, 10.0, 100.0], [-25.0, 0.0, 1.6, 10.0, 100.0]],
            [0.0, 0.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "De-Esser",
            [54.8, 4000.0, 10153.0],
            [[0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [-25.0, 0.0, 4.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0]],
            [0.0, -5.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Drums",
            [120.0, 2050.0, 10000.0],
            [[-19.0, 3.0, 3.0, 20.0, 150.0], [-22.2, 2.0, 4.0, 20.0, 150.0], [-23.0, 0.0, 4.0, 20.0, 150.0], [-33.0, 3.0, 2.0, 20.0, 150.0]],
            [-1.0, -3.0, 5.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Enhance Highs",
            [120.0, 4500.0, 10000.0],
            [[-10.0, -2.0, 2.5, 10.0, 100.0], [-10.0, -2.0, 2.0, 10.0, 100.0], [-20.0, 5.0, 1.8, 10.0, 100.0], [-22.0, 5.0, 2.0, 10.0, 100.0]],
            [0.0, 0.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Enhance Lows",
            [80.0, 250.0, 10000.0],
            [[-20.0, 6.0, 2.5, 1.0, 200.0], [-18.0, 6.0, 2.0, 1.0, 200.0], [0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0]],
            [0.0, 0.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Full Reset",
            [120.0, 1200.0, 6000.0],
            [[0.0, 0.0, 1.0, 10.0, 120.0], [0.0, 0.0, 1.0, 10.0, 120.0], [0.0, 0.0, 1.0, 10.0, 120.0], [0.0, 0.0, 1.0, 10.0, 120.0]],
            [0.0, 0.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Heavy Guitar",
            [800.0, 1200.0, 8000.0],
            [[-14.5, 4.0, 2.0, 1.0, 100.0], [-17.6, 0.0, 3.0, 1.0, 100.0], [-19.1, 0.0, 3.0, 1.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0]],
            [0.0, 0.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Hiss Reduction",
            [120.0, 2000.0, 10000.0],
            [[0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [-50.0, 0.0, 6.0, 10.0, 100.0]],
            [0.0, 0.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Indie Lo-Fi",
            [120.0, 1200.0, 6000.0],
            [[-30.0, 0.0, 4.0, 10.0, 120.0], [-18.0, 4.0, 1.2, 10.0, 120.0], [-18.0, 4.0, 1.4, 10.0, 120.0], [-40.0, 0.0, 4.0, 10.0, 120.0]],
            [-10.0, -2.0, 4.0, 500.0],
            true,
            [false, false, false, false],
        ),
        (
            "Internet Delivery",
            [120.0, 1200.0, 10000.0],
            [[-20.0, 0.0, 4.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 4.0, 1.0, 10.0, 100.0], [-40.0, 14.0, 3.0, 10.0, 100.0]],
            [-12.0, 0.0, 4.0, 500.0],
            true,
            [false, false, false, false],
        ),
        (
            "Kill the Harshness",
            [120.0, 2764.0, 4000.0],
            [[0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [-28.0, 0.0, 3.0, 10.0, 100.0], [-20.0, 0.0, 2.0, 10.0, 100.0]],
            [-4.0, -1.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Pop Master",
            [120.0, 2000.0, 10000.0],
            [[-22.0, 0.0, 2.3, 2.0, 100.0], [-22.0, 0.0, 2.6, 3.0, 100.0], [-22.0, 0.0, 2.6, 2.5, 100.0], [-30.0, 0.0, 3.0, 3.0, 100.0]],
            [-12.0, -1.0, 2.0, 500.0],
            true,
            [false, false, false, false],
        ),
        (
            "Raise Vocals",
            [400.0, 2100.0, 6000.0],
            [[0.0, 0.0, 1.0, 10.0, 100.0], [-18.0, 6.0, 4.0, 1.0, 200.0], [-20.0, 7.0, 4.0, 1.0, 200.0], [0.0, 0.0, 1.0, 10.0, 100.0]],
            [0.0, 0.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Snare Chunk",
            [220.0, 450.0, 10000.0],
            [[0.0, 0.0, 1.0, 10.0, 100.0], [-25.0, 8.0, 6.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0]],
            [0.0, 0.0, 4.0, 500.0],
            false,
            [false, false, false, false],
        ),
        (
            "Tighter Bass",
            [60.0, 150.0, 10000.0],
            [[0.0, 0.0, 1.0, 1.0, 100.0], [-20.0, 4.0, 3.0, 1.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0]],
            [-6.0, -2.0, 4.0, 500.0],
            true,
            [false, false, false, false],
        ),
        (
            "Toy",
            [921.0, 1781.0, 4000.0],
            [[-60.0, -18.0, 20.0, 10.0, 100.0], [-30.0, 0.0, 3.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [-60.0, 0.0, 20.0, 10.0, 100.0]],
            [-20.0, -2.0, 4.0, 500.0],
            true,
            [false, true, true, false],
        ),
        (
            "Walkie Talkie",
            [991.0, 2569.0, 10000.0],
            [[0.0, 0.0, 1.0, 10.0, 100.0], [-30.0, 18.0, 4.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0], [0.0, 0.0, 1.0, 10.0, 100.0]],
            [0.0, -5.0, 4.0, 500.0],
            false,
            [false, true, false, false],
        ),
    ] {
        let (_, mut v) = preset(e, name, &[]);
        v[..3].copy_from_slice(&xo);
        for (b, band) in bands.iter().enumerate() {
            let at = compressors::multiband::BAND + b * compressors::multiband::STRIDE;
            v[at..at + 5].copy_from_slice(band);
            v[at + 5] = if solo[b] { 1.0 } else { 0.0 };
        }
        v[compressors::multiband::LIMIT_THRESHOLD..compressors::multiband::LIMIT_THRESHOLD + 4].copy_from_slice(&limit);
        v[compressors::multiband::BRICKWALL] = if brickwall { 1.0 } else { 0.0 };
        out.push((name, v));
    }
}
