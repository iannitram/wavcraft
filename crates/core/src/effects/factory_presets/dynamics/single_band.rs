//! Single-band and tube-modeled compressor presets.

use super::super::preset;
use crate::effects::Effect;

pub(in crate::effects::factory_presets) fn single_band_and_tube(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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
