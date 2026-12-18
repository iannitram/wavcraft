//! Graphic Equalizer (10 Bands) factory presets.

use super::super::super::Effect;
use super::super::{DEFAULT, preset};

/// Graphic Equalizer (10 Bands): the ten band gains, Range and Gain.
fn geq(effect: &dyn Effect, name: &'static str, bands: [f64; 10], range: f64, gain: f64) -> (&'static str, Vec<f64>) {
    const IDS: [&str; 10] = ["g01_db", "g02_db", "g03_db", "g04_db", "g05_db", "g06_db", "g07_db", "g08_db", "g09_db", "g10_db"];
    let mut set: Vec<(&str, f64)> = IDS.iter().copied().zip(bands).collect();
    set.extend([("bands", 0.0), ("range_db", range), ("master_db", gain)]);
    preset(effect, name, &set)
}

pub(super) fn presets(e: &dyn Effect) -> Vec<(&'static str, Vec<f64>)> {
    let mut out = vec![geq(e, DEFAULT, [0.0; 10], 48.0, 0.0)];
    for (name, bands, range, gain) in [
        ("1965", [-6.0, -17.2, -6.0, 0.0, -3.6, 9.2, 1.2, 9.2, 3.6, -5.2], 36.0, -5.0),
        ("1965 - Part 2", [-18.0, -14.4, 0.0, 0.0, -3.6, 9.2, 1.2, 9.2, 3.6, -5.2], 36.0, -5.0),
        ("Lo-Fidelity", [-15.1, -9.4, 0.0, 2.3, -2.0, 4.3, 4.3, -2.3, -4.6, -8.9], 48.0, 0.0),
        ("Musical Presence", [0.0, 0.0, 0.0, 0.0, 0.0, 2.5, 5.0, 2.5, 0.0, 0.0], 36.0, 0.0),
        ("Notch Every Two Octaves", [-18.0, 18.0, 18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0], 36.0, -18.0),
        ("Quick Hi-Pass Filter", [-60.0, -60.0, -60.0, -60.0, -60.0, 0.0, 0.0, 0.0, 0.0, 0.0], 120.0, 0.0),
        ("Quick Low-Pass Filter", [0.0, 0.0, 0.0, 0.0, 0.0, -60.0, -60.0, -60.0, -60.0, -60.0], 120.0, 0.0),
        ("Rattle The Trunk (Be Careful)", [18.0, 18.0, 9.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], 36.0, 0.0),
        ("Simple Bass Cut", [-4.0, -3.0, -2.0, -2.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0], 36.0, 0.0),
        ("Simple Bass Lift", [6.0, 6.0, 3.0, 3.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0], 36.0, 0.0),
        ("Simple High Cut", [0.0, 0.0, 0.0, 0.0, 0.0, -2.0, -2.0, -3.0, -3.0, -3.0], 36.0, 0.0),
        ("Simple High Lift", [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.0, 3.0, 4.0], 36.0, 0.0),
        ("Vocal Presence - Boost", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 6.5, 0.0, 0.0, 0.0], 36.0, 0.0),
        ("Vocal Presence - Cut", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -6.5, 0.0, 0.0, 0.0], 36.0, 0.0),
    ] {
        out.push(geq(e, name, bands, range, gain));
    }
    out
}
