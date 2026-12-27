//! Factory presets for Audition-style DeHummer (`Effects > Noise Reduction / Restoration > DeHummer`).

use super::super::super::Effect;
use super::super::preset;

/// Add all 8 named Audition DeHummer presets after `(Default)`.
pub(in crate::effects::factory_presets) fn dehummer(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    for (name, freq, q, gain, harmonics, slope, hum_only) in [
        ("1000 Hz Resonance", 1000.0, 30.0, -60.0, 1.0, 50.0, 1.0),
        ("120 Hz Notch", 120.0, 60.0, -60.0, 1.0, 50.0, 0.0),
        ("120 Hz Notch (Super Narrow)", 120.0, 3000.0, -60.0, 1.0, 50.0, 0.0),
        ("200 Hz Notch", 200.0, 60.0, -60.0, 1.0, 50.0, 0.0),
        ("200 Hz Notch (Super Narrow)", 200.0, 3000.0, -60.0, 1.0, 50.0, 0.0),
        ("Remove 400 Hz and Harmonics", 400.0, 60.0, -60.0, 8.0, 50.0, 0.0),
        ("Remove 50 Hz and Harmonics", 50.0, 60.0, -60.0, 8.0, 50.0, 0.0),
        ("Remove 60 Hz and Harmonics", 60.0, 60.0, -60.0, 8.0, 50.0, 0.0),
    ] {
        let set = [("frequency", freq), ("q", q), ("gain_db", gain), ("harmonics", harmonics), ("slope", slope), ("hum_only", hum_only)];
        out.push(preset(e, name, &set));
    }
}
