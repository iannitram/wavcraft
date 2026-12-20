//! Dynamics, single-band compressor, and tube-modeled compressor factory presets.

use super::super::super::Effect;
use super::super::preset;

pub(in super::super) fn dynamics(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(in super::super) fn single_band_and_tube(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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
