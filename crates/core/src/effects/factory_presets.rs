//! Built-in factory presets for effect dialogs: `(Default)` is always first and equals the
//! effect's parameter defaults.
//!
//! A preset names only the settings it changes ([`preset`] starts from the defaults), so adding
//! a setting to an effect leaves its presets intact. Controls WavCraft does not implement
//! (Graphic Equalizer Accuracy, Pitch Shifter splicing settings) are omitted.

use super::{Effect, ParametricEq, compressors, find, graphic_phase_shifter, notch, parametric_eq_factory_presets};

/// The name of the defaults entry, as Audition writes it.
pub const DEFAULT: &str = "(Default)";

/// One preset: `name` and the values of `effect` with `set` (setting id, value) changed from the
/// defaults. An unknown setting id is a programming error caught by the tests.
fn preset(effect: &dyn Effect, name: &'static str, set: &[(&str, f64)]) -> (&'static str, Vec<f64>) {
    let descs = effect.parameters();
    let mut values: Vec<f64> = descs.iter().map(|d| d.default).collect();
    for (id, v) in set {
        if let Some(i) = descs.iter().position(|d| d.id == *id) {
            values[i] = *v;
        }
    }
    (name, values)
}

/// Graphic Equalizer (10 Bands): the ten band gains, Range and Gain.
fn geq(effect: &dyn Effect, name: &'static str, bands: [f64; 10], range: f64, gain: f64) -> (&'static str, Vec<f64>) {
    const IDS: [&str; 10] = ["g01_db", "g02_db", "g03_db", "g04_db", "g05_db", "g06_db", "g07_db", "g08_db", "g09_db", "g10_db"];
    let mut set: Vec<(&str, f64)> = IDS.iter().copied().zip(bands).collect();
    set.extend([("bands", 0.0), ("range_db", range), ("master_db", gain)]);
    preset(effect, name, &set)
}

/// Graphic Equalizer (20 Bands) presets: name, Range, Gain, the 20 band gains.
const GEQ_20: &[(&str, f64, f64, &[f64])] = &[
    (
        "20 Band Classic V",
        36.0,
        0.0,
        &[5.0, 6.0, 3.5, 0.6, -0.5, -2.5, -5.0, -7.0, -8.0, -8.0, -7.0, -5.0, -3.0, -2.5, -1.0, 2.0, 3.0, 4.0, 5.0, 4.0],
    ),
    ("Bowed String", 36.0, -2.0, &[0.0, 0.0, -1.2, -1.6, -2.4, -2.8, -1.6, -1.6, -1.6, 0.0, 0.0, 0.0, 0.0, 0.0, 2.4, 3.6, 5.6, 0.0, 0.0, 0.0]),
    ("Bright and Punchy", 36.0, -2.0, &[-3.0, 3.0, 6.0, 4.5, 3.0, 1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 4.0, 4.0, 4.0]),
    ("Cymbal Shimmer", 48.0, 0.0, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.1, -0.3, -0.5, -0.4, 0.2, 1.3, 2.6, 3.6, 4.0]),
    (
        "Dark and Dull",
        36.0,
        -2.0,
        &[-6.0, -4.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0, -6.0, -9.0, -12.0, -15.0, -18.0, -18.0],
    ),
    (
        "Destination - Car Stereo",
        36.0,
        -3.0,
        &[-4.0, -2.0, 0.0, 3.0, 4.0, 3.0, 1.5, 0.0, -1.0, -2.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 2.0, 0.0, -3.0],
    ),
    ("Heavy Guitar", 48.0, 0.0, &[0.0, -0.2, -0.1, 1.0, 1.9, 1.6, 0.4, -0.5, -1.1, -2.2, -3.6, -3.9, -2.9, -1.6, -0.5, 0.1, 0.1, 0.0, 0.0, 0.0]),
    ("Liven up dead samples", 48.0, 0.0, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.1, -0.2, -0.6, 0.5, 3.0, 3.9, 1.5, -0.4]),
    (
        "Notch Every Octave",
        36.0,
        -18.0,
        &[-18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0],
    ),
    ("Possible Bass", 36.0, -5.0, &[0.0, 0.0, 5.2, 6.0, 3.2, 0.0, -11.6, -5.2, -4.0, -4.0, 0.0, 3.2, 4.8, 0.0, 0.0, 0.0, -3.2, -7.2, -10.8, -14.0]),
    ("Sloping High End Boost", 36.0, 0.0, &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 6.0, 7.0, 8.0, 8.0]),
    ("Sloping Low End Boost", 36.0, 0.0, &[8.0, 8.0, 8.0, 8.0, 7.0, 6.0, 5.0, 4.0, 3.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    (
        "Tinny and Brittle",
        36.0,
        -2.0,
        &[-10.0, -9.0, -8.0, -7.0, -6.0, -5.0, -4.0, -3.0, -2.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.5, 6.0, 6.0, 3.0, 1.0],
    ),
    (
        "Vocal Magic (breath)",
        36.0,
        -2.0,
        &[-10.0, -9.0, -8.0, -7.0, -6.0, -5.0, -4.0, -3.0, -2.0, -1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.5, 6.0, 6.0, 3.0, 1.0],
    ),
];

/// Graphic Equalizer (30 Bands) presets: name, Range, Gain, the 30 band gains.
const GEQ_30: &[(&str, f64, f64, &[f64])] = &[
    (
        "Bass - Increased Clarity",
        48.0,
        0.0,
        &[
            -4.0, -3.4, -1.9, -0.3, 0.6, 0.6, 0.2, -0.3, -1.2, -1.5, 1.4, 2.9, 0.7, 0.2, 0.8, 0.5, 0.0, -2.0, -0.5, -0.5, -0.4, -0.2, 0.0, 0.0, -0.2,
            -0.4, -0.4, -0.3, -0.1, 0.0,
        ],
    ),
    (
        "Bkg. Vocal - Separate from Lead Vocal",
        48.0,
        0.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.2, -0.3, -0.4, -0.4, -3.0, -6.0, -3.0, 0.0, 0.0,
            -0.1, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "Classic V",
        48.0,
        0.0,
        &[
            3.0, 2.5, 1.3, 0.2, -0.4, -0.5, -0.2, 0.2, 0.4, 0.3, -0.3, -1.6, -3.4, -5.7, -8.2, -10.2, -10.9, -9.8, -7.4, -4.5, -2.3, -0.9, -0.1, 0.0,
            -0.2, -0.3, 0.2, 1.3, 2.5, 3.0,
        ],
    ),
    (
        "Destination - Home Theater",
        36.0,
        -3.0,
        &[
            4.5, 6.0, 7.5, 7.5, 5.0, 3.0, 1.5, 0.5, 0.0, -0.5, -1.5, -3.0, -5.0, -3.0, -1.5, 0.0, 1.5, 3.0, 3.0, 3.0, 1.5, 0.0, 0.0, 3.0, 6.0, 7.5,
            7.5, 6.0, 3.0, 0.0,
        ],
    ),
    (
        "Drums",
        48.0,
        0.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.1, 0.3, 0.4, -2.0, -2.8, 0.0, 0.6, -0.2, -0.1, 0.0, -0.2, -0.3, -0.5, -0.4, -0.1, 0.0, 0.0, 0.2,
            -0.3, -0.1, 2.5, 2.1, 0.0,
        ],
    ),
    (
        "Generic Attack Booster",
        48.0,
        0.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.1, -0.1, -0.1, 0.2, 0.6, 1.3, 2.0, 2.8, 3.1, 2.7, 1.8, 0.6,
            -0.2, -0.3, -0.1, 0.0,
        ],
    ),
    (
        "Generic Mud Removal",
        48.0,
        0.0,
        &[
            0.0, 0.0, 0.0, 0.0, -0.1, -0.3, -0.7, -1.5, -2.4, -3.0, -2.8, -2.0, -0.8, 0.0, 0.4, 0.3, 0.0, -0.1, -0.1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "Gentle Hi Boost",
        36.0,
        -1.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.0, 5.0, 5.0,
            3.0, 1.5, 0.5,
        ],
    ),
    (
        "Gentle Hi Cut",
        36.0,
        -1.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.5, -1.5, -3.0, -5.0,
            -5.0, -3.0, -1.5, -0.5,
        ],
    ),
    (
        "Gentle Low Boost",
        36.0,
        -1.0,
        &[
            0.0, 0.5, 1.5, 3.0, 5.0, 3.0, 1.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0,
        ],
    ),
    (
        "Gentle Low Cut",
        36.0,
        -1.0,
        &[
            0.0, -0.5, -1.5, -3.0, -5.0, -3.0, -1.5, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "Gentle Mid Boost",
        36.0,
        -1.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.0, 5.0, 5.0, 3.0, 1.5, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0,
        ],
    ),
    (
        "Gentle Mid Cut",
        36.0,
        -1.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.5, -1.5, -3.0, -5.0, -5.0, -3.0, -1.5, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "Guitar - Increases Attack",
        48.0,
        0.0,
        &[
            0.0, 0.0, 0.0, 0.0, -1.5, -4.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.2, -0.3, -0.4, 2.0, 0.0, -0.1, 0.0, 0.0, 0.0,
            -0.1, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "Keyboards - Bright and Clear",
        48.0,
        0.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.2, -0.3, -0.4, -0.4, 2.0, 5.0, 2.5, 0.0, 0.0,
            -0.1, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "Kick - Less Boxy, more Attack",
        48.0,
        0.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -2.5, -6.0, -2.5, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0, 5.0, 2.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0,
        ],
    ),
    (
        "Lead Vocal - Presence and Clarity",
        48.0,
        0.0,
        &[
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -0.2, -0.3, -0.4, -0.4, 0.0, 2.0, 0.0, 0.0, 4.0,
            -0.1, 0.0, 0.0, 0.0,
        ],
    ),
    (
        "Notch Every 2/3 Octave",
        36.0,
        -18.0,
        &[
            -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0,
            18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0, -18.0, 18.0,
        ],
    ),
    (
        "RIAA De-Emphasis",
        48.0,
        0.0,
        &[
            18.3, 17.6, 16.7, 15.6, 14.2, 12.8, 11.3, 9.6, 8.0, 6.5, 5.0, 3.7, 2.6, 1.6, 0.7, 0.0, -0.7, -1.6, -2.6, -3.7, -5.1, -6.6, -8.2, -10.0,
            -11.9, -13.8, -15.7, -17.7, -19.7, -20.0,
        ],
    ),
    (
        "Snare - Increase Snap",
        48.0,
        0.0,
        &[
            0.0, -0.1, -0.2, -0.1, 0.5, 1.3, 1.9, 1.9, 1.3, 0.4, -0.1, -0.3, -0.2, 0.0, 0.1, 0.0, 0.0, -0.1, -0.2, -0.4, -0.6, -0.7, -0.5, 1.5, 2.0,
            0.0, 0.0, 0.0, 0.9, 0.0,
        ],
    ),
    (
        "Take the \"gong\" out of the cymbals",
        48.0,
        0.0,
        &[
            -8.0, -6.5, -3.3, -0.4, 0.4, -0.5, -2.3, -3.7, -4.5, -4.4, -3.7, -2.3, -0.9, 0.1, 0.5, 0.3, 0.0, -0.3, -0.5, -0.5, -0.4, -0.2, 0.0, 0.1,
            0.0, 0.0, -0.1, 0.0, 0.0, 0.0,
        ],
    ),
];

/// A Dynamics Processing preset: name, thresholds, segments (type, ratio), Make-Up Gain, Spline
/// Curves and the twelve Settings-tab values.
type DynProcPreset = (&'static str, &'static [f64], &'static [(f64, f64)], f64, bool, [f64; 12]);

/// Notch Filter: six notches (frequency, gain, enabled), Notch Width, Ultra Quiet and the fixed
/// gain when "Fix Gain to" is on.
#[allow(clippy::too_many_arguments)]
fn notch_preset(
    effect: &dyn Effect,
    name: &'static str,
    freqs: [f64; 6],
    gains: [f64; 6],
    on: [bool; 6],
    width: f64,
    quiet: bool,
    fix: Option<f64>,
) -> (&'static str, Vec<f64>) {
    let (_, mut v) = preset(effect, name, &[]);
    for n in 0..6 {
        let at = n * notch::STRIDE;
        v[at] = freqs[n];
        v[at + 1] = gains[n];
        v[at + 2] = if on[n] { 1.0 } else { 0.0 };
    }
    v[notch::WIDTH] = width;
    v[notch::ULTRA_QUIET] = if quiet { 1.0 } else { 0.0 };
    v[notch::FIX_GAIN] = if fix.is_some() { 1.0 } else { 0.0 };
    v[notch::FIX_GAIN_DB] = fix.unwrap_or(-30.0);
    (name, v)
}

/// The factory presets for the effect `id`, `(Default)` first. An effect without any lists only
/// `(Default)`; an unknown id lists nothing.
pub fn factory_presets(id: &str) -> Vec<(&'static str, Vec<f64>)> {
    let Some(e) = find(id) else { return Vec::new() };
    let mut out = vec![preset(e, DEFAULT, &[])];
    match id {
        "amplify" => {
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
        "channel_mixer" => {
            const H: f64 = 70.71;
            for (name, ll, lr, rl, rr) in [
                ("All Channels 50%", 50.0, 50.0, 50.0, 50.0),
                ("Downmix to 1/0 (Mono)", H, H, 0.0, 0.0),
                ("Fill Left with Right", 0.0, 100.0, 0.0, 100.0),
                ("Fill Right with Left", 100.0, 0.0, 100.0, 0.0),
                ("Mid/Side to Stereo", H, H, H, -H),
                ("Stereo to Mid/Side", H, H, H, -H),
                ("Swap Left & Right", 0.0, 100.0, 100.0, 0.0),
            ] {
                out.push(preset(e, name, &[("l_from_l", ll), ("l_from_r", lr), ("r_from_l", rl), ("r_from_r", rr)]));
            }
        }
        "deesser" => {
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
        "graphic_eq" => {
            out = vec![geq(e, DEFAULT, [0.0; 10], 48.0, 0.0)];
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
            for (count, list) in [(1.0, GEQ_20), (2.0, GEQ_30)] {
                for (name, range, gain, bands) in list {
                    let (_, mut v) = preset(e, name, &[("bands", count), ("range_db", *range), ("master_db", *gain)]);
                    v[1..1 + bands.len()].copy_from_slice(bands);
                    // The top slider is now a treble shelf from 16 kHz. Audition's >22k/>25k value
                    // was out of hearing, so the presets leave the shelf flat to sound as they did.
                    v[bands.len()] = 0.0;
                    out.push((name, v));
                }
            }
        }
        "pitch_shift" => {
            for (name, st, cents) in [("Angry Gerbil", 12.0, 0.0), ("Deathly Ill", -1.0, 0.0), ("Stretch", -9.0, 40.0), ("The Dark Lord", -12.0, 0.0)]
            {
                out.push(preset(e, name, &[("semitones", st), ("cents", cents)]));
            }
        }
        "notch" => {
            // Frequencies, gains, enabled, Notch Width (0 Narrow, 1 Very Narrow, 2 Super Narrow),
            // Ultra Quiet and "Fix Gain to". A fixed-gain preset's own gains are its fixed gain.
            #[allow(clippy::type_complexity)]
            let list: [(&'static str, [f64; 6], [f64; 6], [bool; 6], f64, bool, Option<f64>); 27] = [
                (
                    "100 Hz Elimination",
                    [100.0, 180.0, 300.0, 420.0, 540.0, 660.0],
                    [-96.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    [true, false, false, false, false, false],
                    2.0,
                    true,
                    None,
                ),
                (
                    "200 Hz and Harmonics (Heavy)",
                    [200.0, 400.0, 600.0, 800.0, 1000.0, 1200.0],
                    [-40.0, -32.0, -24.0, -16.0, -8.0, -4.0],
                    [true; 6],
                    1.0,
                    true,
                    None,
                ),
                (
                    "200 Hz and Octaves",
                    [200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0],
                    [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0],
                    [true; 6],
                    0.0,
                    true,
                    None,
                ),
                (
                    "400 Hz and Harmonics (Heavy)",
                    [400.0, 800.0, 1200.0, 1600.0, 2000.0, 2400.0],
                    [-40.0, -32.0, -24.0, -16.0, -8.0, -4.0],
                    [true; 6],
                    1.0,
                    true,
                    None,
                ),
                (
                    "400 Hz and Octaves",
                    [400.0, 800.0, 1600.0, 3200.0, 6400.0, 12800.0],
                    [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0],
                    [true; 6],
                    0.0,
                    true,
                    None,
                ),
                (
                    "50 Hz and Harmonics (Heavy)",
                    [50.0, 150.0, 250.0, 350.0, 450.0, 550.0],
                    [-40.0, -32.0, -24.0, -16.0, -8.0, -4.0],
                    [true; 6],
                    2.0,
                    true,
                    None,
                ),
                (
                    "50 Hz and Harmonics Removal",
                    [50.0, 150.0, 250.0, 350.0, 450.0, 550.0],
                    [-25.0, -18.0, -12.0, -8.0, -3.0, -2.0],
                    [true; 6],
                    1.0,
                    true,
                    None,
                ),
                (
                    "50 Hz and Lower Harmonics",
                    [50.0, 100.0, 150.0, 200.0, 250.0, 300.0],
                    [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0],
                    [true; 6],
                    1.0,
                    true,
                    None,
                ),
                (
                    "50 Hz and Octaves",
                    [50.0, 100.0, 200.0, 400.0, 800.0, 1600.0],
                    [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0],
                    [true; 6],
                    0.0,
                    true,
                    None,
                ),
                (
                    "60 Hz and Harmonics (Heavy)",
                    [60.0, 180.0, 300.0, 420.0, 540.0, 660.0],
                    [-40.0, -32.0, -24.0, -16.0, -8.0, -4.0],
                    [true; 6],
                    2.0,
                    true,
                    None,
                ),
                (
                    "60 Hz and Harmonics Removal",
                    [60.0, 180.0, 300.0, 420.0, 540.0, 660.0],
                    [-25.0, -18.0, -12.0, -8.0, -3.0, -2.0],
                    [true; 6],
                    1.0,
                    false,
                    None,
                ),
                (
                    "60 Hz and Lower Harmonics",
                    [60.0, 120.0, 180.0, 240.0, 300.0, 360.0],
                    [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0],
                    [true; 6],
                    1.0,
                    true,
                    None,
                ),
                (
                    "60 Hz and Octaves",
                    [60.0, 120.0, 240.0, 480.0, 960.0, 1920.0],
                    [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0],
                    [true; 6],
                    0.0,
                    true,
                    None,
                ),
                ("A's and E's", [220.0, 329.6, 440.0, 659.2, 880.0, 1318.4], [24.0; 6], [true; 6], 0.0, true, Some(24.0)),
                ("C Major Chord", [130.8, 329.6, 392.0, 523.3, 659.3, 784.0], [24.0; 6], [true; 6], 0.0, true, Some(24.0)),
                (
                    "DTMF Lower Tones Removal",
                    [697.0, 770.0, 852.0, 941.0, 1209.0, 1336.0],
                    [-24.0; 6],
                    [true, true, true, true, false, false],
                    1.0,
                    true,
                    Some(-24.0),
                ),
                (
                    "DTMF Upper Tones Removal",
                    [852.0, 941.0, 1209.0, 1336.0, 1477.0, 1633.0],
                    [-24.0; 6],
                    [false, false, true, true, true, true],
                    1.0,
                    true,
                    Some(-24.0),
                ),
                ("Dreamy", [261.6, 293.7, 329.6, 370.0, 415.3, 466.2], [24.0; 6], [true; 6], 0.0, true, Some(24.0)),
                ("E Minor Chord", [164.8, 392.0, 493.9, 659.3, 784.0, 987.8], [24.0; 6], [true; 6], 0.0, true, Some(24.0)),
                ("Ice Cream Truck", [1000.0, 1333.0, 1500.0, 2000.0, 2666.0, 3000.0], [25.0; 6], [true; 6], 2.0, false, Some(25.0)),
                ("Minor Thirds from C", [261.6, 311.1, 370.0, 440.0, 523.3, 622.3], [24.0; 6], [true; 6], 0.0, true, Some(24.0)),
                (
                    "Reduce High Freq Timecode Bleed",
                    [11000.0, 12000.0, 13000.0, 15800.0, 16800.0, 17800.0],
                    [-40.0; 6],
                    [true; 6],
                    0.0,
                    true,
                    Some(-40.0),
                ),
                ("Reduce Low Freq Timecode Bleed", [1400.0, 2400.0, 3400.0, 6200.0, 7200.0, 8200.0], [-40.0; 6], [true; 6], 0.0, true, Some(-40.0)),
                (
                    "Sibilance Softener (DeEsser)",
                    [5800.0, 6000.0, 6300.0, 6500.0, 7000.0, 8000.0],
                    [-30.0, -30.0, -30.0, -15.0, -15.0, -15.0],
                    [true, true, true, true, false, false],
                    0.0,
                    true,
                    None,
                ),
                ("Weaponized Dissonance", [80.0, 300.0, 500.0, 1000.0, 3000.0, 6000.0], [40.0; 6], [true; 6], 0.0, true, Some(40.0)),
                ("Whole Tone Scale from C", [261.6, 293.7, 329.6, 370.0, 415.3, 466.2], [24.0; 6], [true; 6], 0.0, true, Some(24.0)),
                ("Whole Tone Scale from C Sharp", [277.2, 311.1, 349.2, 392.0, 440.0, 493.9], [24.0; 6], [true; 6], 0.0, true, Some(24.0)),
            ];
            for (name, f, g, on, width, quiet, fix) in list {
                out.push(notch_preset(e, name, f, g, on, width, quiet, fix));
            }
        }
        "delay" => {
            // Left time, mix, invert; right time, mix, invert. "Bounce" and "Slap Back" load the
            // defaults in Audition too.
            for (name, l, lm, li, r, rm, ri) in [
                ("100ms Delay on Left", 100.0, 50.0, 0.0, 0.0, 50.0, 0.0),
                ("Bounce", 120.0, 75.0, 0.0, 180.0, 65.0, 0.0),
                ("Dueling Drunk Drummers", -482.0, 43.0, 1.0, 284.0, 57.0, 0.0),
                ("Mono Repeater", 120.0, 65.0, 0.0, 0.0, 100.0, 0.0),
                ("Out of Time", -500.0, 75.0, 0.0, 333.0, 65.0, 0.0),
                ("Rich Double", 60.0, 75.0, 0.0, 65.0, 65.0, 0.0),
                ("Rockabilly", 150.0, 50.0, 0.0, 150.0, 50.0, 0.0),
                ("Room Ambience", 110.0, 24.0, 0.0, 126.7, 23.0, 0.0),
                ("Slap Back", 120.0, 75.0, 0.0, 180.0, 65.0, 0.0),
                ("Spatial Echo", -200.0, 60.0, 0.0, 200.0, 60.0, 0.0),
                ("Stutter", 75.0, 75.0, 0.0, 75.0, 65.0, 0.0),
                ("Tape Slap", -200.0, 80.0, 0.0, 200.0, 80.0, 0.0),
                ("Wide Max Delay", -500.0, 50.0, 1.0, 500.0, 50.0, 0.0),
            ] {
                let set = [("left_ms", l), ("left_mix", lm), ("left_invert", li), ("right_ms", r), ("right_mix", rm), ("right_invert", ri)];
                out.push(preset(e, name, &set));
            }
        }
        "speech_leveler" => {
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
        "dynamics" => {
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
        "echo" => {
            // Left time, feedback, level; right time, feedback, level; the eight band gains;
            // Echo Bounce.
            #[allow(clippy::type_complexity)]
            let list: [(&'static str, [f64; 6], [f64; 8], bool); 13] = [
                ("Analog Delay", [800.0, 50.0, 85.01, 800.0, 50.0, 85.01], [-9.8, -9.9, -4.1, 4.5, 2.0, 1.0, 0.5, 0.0], false),
                ("Danger - Sci Fi Cliche Approaching", [2000.0, 75.0, 100.0, 200.0, 75.0, 100.0], [-9.8, 0.0, 1.0, -9.5, 1.0, -2.0, 1.0, 0.0], false),
                ("Delicate Whispers", [1800.0, 60.0, 75.0, 277.0, 60.0, 75.0], [-15.0, -15.0, -15.0, -15.0, -15.0, 1.0, 1.5, 2.0], false),
                ("Echo Weighted Left", [200.0, 40.0, 75.0, 100.0, 40.0, 75.0], [-4.4, -4.7, -4.1, -1.6, 6.9, -2.4, -5.5, -9.1], false),
                ("Echo Weighted Right", [100.0, 40.0, 75.0, 200.0, 40.0, 75.0], [-4.5, -4.7, -4.1, -1.6, 6.9, -2.4, -5.5, -9.1], false),
                ("Formant Delay", [1000.0, 70.0, 85.01, 1000.0, 70.0, 85.01], [-9.8, -9.9, -6.7, -4.0, -2.4, -1.0, -1.2, -4.0], false),
                ("Hi-Pass Delay", [400.0, 50.0, 85.01, 800.0, 50.0, 85.01], [-15.0, -15.0, -15.0, -15.0, 1.0, 2.0, 3.0, 4.0], false),
                ("Infinite Loop", [600.0, 80.0, 75.0, 600.0, 80.0, 75.0], [9.8, 9.8, 9.6, 0.5, -2.4, 0.5, -1.1, 0.0], false),
                ("Low-Pass Delay", [348.8, 64.04, 85.01, 232.6, 64.04, 85.01], [-5.0, -3.0, -2.0, 1.0, -2.4, -7.0, -3.0, -3.0], false),
                ("Spooky", [200.0, 70.0, 100.0, 200.0, 70.0, 100.0], [-9.8, -9.9, -9.6, 1.0, -2.2, -4.7, -9.5, -15.0], true),
                ("Springy Telephone", [160.0, 64.04, 85.01, 160.0, 64.04, 85.01], [-9.8, -9.9, -9.6, -9.5, 4.0, -7.0, -1.1, 0.0], false),
                ("Stereo Vocals", [250.0, 64.04, 30.0, 200.0, 64.04, 30.0], [-9.8, -9.9, -9.6, 0.0, 2.0, 0.0, -1.1, 0.0], false),
                ("Synthesizing SMPTE", [80.0, 45.0, 75.0, 80.0, 45.0, 75.0], [-4.5, -4.7, -4.1, -1.6, 6.9, -2.4, -5.5, -9.1], true),
            ];
            for (name, lr, eq, bounce) in list {
                let (_, mut v) = preset(e, name, &[]);
                v[..6].copy_from_slice(&lr);
                v[super::echo::EQ..super::echo::EQ + 8].copy_from_slice(&eq);
                v[super::echo::BOUNCE] = if bounce { 1.0 } else { 0.0 };
                out.push((name, v));
            }
        }
        "analog_delay" => {
            // Mode (0 Tape, 1 Tape/Tube, 2 Analog), Dry Out, Wet Out, Delay, Feedback, Trash, Spread.
            for (name, mode, dry, wet, ms, fb, trash, spread) in [
                ("50's Slapback", 2.0, 100.0, 37.0, 160.0, 0.0, 92.0, 0.0),
                ("Call of Kaifu", 2.0, 100.0, 100.0, 427.0, 82.0, 40.0, 168.0),
                ("Canyon Echoes", 0.0, 100.0, 55.0, 749.0, 25.0, 58.0, 72.0),
                ("Crazy Train", 2.0, 100.0, 55.0, 333.0, 22.0, 67.0, 87.0),
                ("Dagon Lives!", 1.0, 100.0, 66.0, 1999.0, 160.0, 60.0, 0.0),
                ("Delay to Wash", 1.0, 34.0, 62.0, 1751.0, 132.0, 100.0, 0.0),
                ("Drain Pipe", 0.0, 100.0, 72.0, 56.0, 35.0, 71.0, 173.0),
                ("Dub Delay", 2.0, 100.0, 70.0, 215.0, 73.0, 85.0, 0.0),
                ("Guitar Pedal", 1.0, 64.0, 62.0, 550.0, 79.0, 66.0, 92.0),
                ("Hot Fusion", 1.0, 0.0, 81.0, 875.0, 170.0, 80.0, 164.0),
                ("Idling Semi", 1.0, 100.0, 12.0, 125.0, 142.0, 89.0, 79.0),
                ("Jellyphone", 0.0, 80.0, 65.0, 250.0, 12.0, 93.0, 50.0),
                ("Monster Truck Rally", 2.0, 100.0, 50.0, 125.0, 30.0, 59.0, 150.0),
                ("Nightmare Steps", 2.0, 19.0, 76.0, 500.0, 85.0, 59.0, 160.0),
                ("Plastic 1968s", 2.0, 100.0, 71.0, 795.0, 9.0, 16.0, 161.0),
                ("Public Address", 1.0, 100.0, 55.0, 149.0, 20.0, 85.0, 87.0),
                ("Quagmire 120", 0.0, 0.0, 100.0, 8000.0, 89.0, 90.0, 0.0),
                ("Robot Voice", 0.0, 100.0, 62.0, 50.0, 33.0, 100.0, 0.0),
                ("Round-robin Delay", 0.0, 100.0, 80.0, 1800.0, 50.0, 50.0, 100.0),
                ("Triplet Refrain", 2.0, 50.0, 53.0, 333.0, 50.0, 20.0, 140.0),
            ] {
                let set = [("mode", mode), ("dry", dry), ("wet", wet), ("delay_ms", ms), ("feedback", fb), ("trash", trash), ("spread", spread)];
                out.push(preset(e, name, &set));
            }
        }
        "chorus" => {
            // Voices, Delay Time, Delay Rate, Feedback, Spread, Modulation Depth, Modulation Rate,
            // Highest Quality, Average Left & Right, Add Binaural Cues, Stereo Field, Dry, Wet.
            let list: [(&'static str, [f64; 13]); 14] = [
                ("10 Voices", [10.0, 25.0, 0.1, 2.0, 80.0, 2.0, 0.1, 0.0, 0.0, 0.0, 100.0, 20.0, 80.0]),
                ("5 Voices", [5.0, 20.0, 0.5, 10.0, 25.0, 1.0, 19.9, 0.0, 0.0, 0.0, 80.0, 40.0, 60.0]),
                ("Acoustic Duet", [2.0, 10.0, 0.1, 0.0, 10.0, 0.0, 0.1, 1.0, 0.0, 0.0, 40.0, 50.0, 50.0]),
                ("Bass Chorus", [4.0, 20.0, 0.1, 0.0, 10.0, 4.0, 9.7, 0.0, 0.0, 0.0, 75.0, 60.0, 40.0]),
                ("Broken Stereo", [1.0, 0.1, 12.0, 22.2, 79.0, 15.0, 30.0, 0.0, 0.0, 1.0, 100.0, 0.0, 30.0]),
                ("Chaos Pits", [4.0, 41.6, 12.0, 10.0, 177.0, 6.2, 12.9, 0.0, 0.0, 0.0, 20.0, 0.0, 100.0]),
                ("Fluttery", [3.0, 0.1, 0.5, 0.0, 10.0, 15.0, 14.8, 0.0, 0.0, 0.0, 80.0, 30.0, 50.0]),
                ("Project Nightmare", [12.0, 20.0, 0.1, 10.0, 200.0, 5.0, 1.5, 0.0, 0.0, 0.0, 100.0, 70.0, 30.0]),
                ("Quartet", [4.0, 31.4, 0.1, 0.0, 30.0, 5.0, 0.1, 0.0, 0.0, 0.0, 100.0, 50.0, 50.0]),
                ("Rich Chorus", [4.0, 5.0, 0.1, 0.0, 100.0, 5.0, 9.7, 1.0, 0.0, 0.0, 100.0, 50.0, 50.0]),
                ("Robotic Bee Attack", [6.0, 5.0, 4.7, 22.0, 120.0, 12.0, 3.6, 1.0, 0.0, 1.0, 100.0, 0.0, 1.0]),
                ("Subtle Vocal Chorus", [2.0, 5.0, 1.0, 0.0, 120.0, 0.0, 0.1, 0.0, 0.0, 0.0, 100.0, 80.0, 20.0]),
                ("Tiny Pebble", [2.0, 5.0, 1.0, 20.0, 80.0, 6.0, 9.7, 0.0, 0.0, 0.0, 100.0, 70.0, 30.0]),
                ("Wavery Sing-Along", [4.0, 10.0, 6.0, 20.0, 80.0, 3.0, 20.0, 0.0, 0.0, 0.0, 100.0, 70.0, 30.0]),
            ];
            for (name, v) in list {
                out.push((name, v.to_vec()));
            }
        }
        "flanger" => {
            // Initial and Final Delay Time, Stereo Phasing, Feedback, Modulation Rate, Inverted,
            // Special Effects, Sinusoidal, Mix.
            let list: [(&'static str, [f64; 9]); 17] = [
                ("Aural", [0.0, 4.16, 28.0, 60.0, 0.232, 0.0, 1.0, 1.0, 40.0]),
                ("Buzzed", [12.0, 15.0, 180.0, 100.0, 3.0, 0.0, 1.0, 1.0, 45.0]),
                ("Crazy Clock of Doom", [20.0, 19.0, 30.0, 100.0, 1.0, 0.0, 1.0, 1.0, 100.0]),
                ("Dan's Guitar", [15.59, 18.96, 339.05, 94.0, 9.564, 0.0, 1.0, 1.0, 40.0]),
                ("FlangeVerb", [7.9, 3.0, 0.0, 80.0, 10.8, 0.0, 0.0, 0.0, 40.0]),
                ("Guitar Flange", [0.0, 4.16, 90.0, 80.0, 1.5, 0.0, 0.0, 0.0, 50.0]),
                ("Haight-Ashbury", [0.0, 4.0, 26.0, 35.0, 0.1, 0.0, 0.0, 0.0, 80.0]),
                ("Heavy Flange", [0.0, 4.16, 26.0, 60.0, 0.23, 0.0, 1.0, 1.0, 40.0]),
                ("Hell's Chorus", [0.0, 6.22, 180.0, 0.0, 7.0, 0.0, 1.0, 1.0, 45.0]),
                ("Jimmy", [0.2, 3.0, 155.0, 80.0, 0.8, 0.0, 1.0, 1.0, 40.0]),
                ("Light Flange", [0.0, 4.16, 26.0, 60.0, 0.232, 0.0, 1.0, 1.0, 25.0]),
                ("Robotic", [20.0, 20.0, 360.0, 50.0, 20.0, 0.0, 1.0, 1.0, 100.0]),
                ("Synthetic YO-YO", [0.0, 0.5, 97.0, 100.0, 1.0, 0.0, 1.0, 1.0, 65.0]),
                ("Teleport", [4.0, 1.0, 30.0, 100.0, 8.0, 0.0, 1.0, 1.0, 100.0]),
                ("Tonal Sadness", [6.0, 6.0, 97.0, 80.0, 2.0, 0.0, 1.0, 1.0, 65.0]),
                ("Too Many Pills", [3.7, 2.0, 84.0, 68.0, 29.85, 0.0, 1.0, 1.0, 100.0]),
                ("Vocal Flange", [0.0, 4.16, 26.0, 60.0, 0.232, 0.0, 1.0, 1.0, 20.0]),
            ];
            for (name, v) in list {
                out.push((name, v.to_vec()));
            }
        }
        "phaser" => {
            // Stages, Intensity, Depth, Mod Rate, Phase Diff, Upper Freq, Feedback, Mix, Output Gain.
            let list: [(&'static str, [f64; 9]); 17] = [
                ("A Cup of Water", [4.0, 100.0, 22.5, 2.88, -180.0, 2265.0, 90.0, 100.0, 3.0]),
                ("Brainball", [5.0, 94.6, 100.0, 3.15, -28.0, 18793.0, 87.0, 78.0, -4.8]),
                ("Bubble Popper", [2.0, 100.0, 83.8, 0.86, -60.0, 1216.0, -61.0, 100.0, -1.0]),
                ("Cartoon Effect", [5.0, 94.6, 100.0, 0.5, -180.0, 18793.0, 90.0, 78.0, -4.8]),
                ("Crystalline Enmity", [6.0, 66.6, 86.5, 1.5, -60.0, 2250.0, 83.0, 50.0, 0.0]),
                ("Landing Lights", [3.0, 82.9, 31.5, 3.82, 135.0, 4700.0, -70.0, 50.0, 1.0]),
                ("Lo-Fi Phasing", [2.0, 100.0, 72.0, 2.43, 41.0, 54.0, 64.0, 100.0, -3.3]),
                ("Log Drummer", [6.0, 100.0, 0.9, 0.0, 180.0, 101.0, 88.0, 83.0, -2.0]),
                ("Magic Feather", [5.0, 25.1, 72.4, 0.77, 60.0, 13000.0, 33.0, 50.0, 0.0]),
                ("MegaPlexzor", [5.0, 100.0, 86.5, 1.44, -128.0, 2265.0, 90.0, 100.0, -12.6]),
                ("Over and Under", [6.0, 95.0, 96.6, 0.51, 45.0, 16314.0, 45.0, 86.0, 0.9]),
                ("Phase80", [6.0, 64.0, 97.6, 0.75, 94.0, 4967.0, 64.0, 93.0, 0.6]),
                ("Rubber Monster", [4.0, 100.0, 75.0, 4.91, -138.0, 129.0, -56.0, 100.0, 0.2]),
                ("Shimmer Phase", [6.0, 94.0, 87.4, 0.17, 110.0, 14000.0, 31.0, 84.0, 1.0]),
                ("Underwater", [6.0, 86.0, 76.2, 4.47, -31.0, 2251.0, 53.0, 87.0, 0.6]),
                ("Whistler's Brother", [2.0, 100.0, 37.8, 0.6, 92.0, 2180.0, -90.0, 50.0, 0.0]),
                ("Zed Lepplin", [6.0, 71.0, 89.8, 0.24, 94.0, 9913.0, -83.0, 83.0, 0.6]),
            ];
            for (name, v) in list {
                out.push((name, v.to_vec()));
            }
        }
        "guitar_suite" => {
            // Compressor Amount and Bypass; Filter, Type, Frequency, Resonance and Bypass; Distortion
            // Type, Amount and Bypass; Amplifier Box and Bypass; Mix.
            let list: [(&'static str, [f64; 13]); 18] = [
                ("Big And Dumb", [70.0, 0.0, 0.0, 0.0, 1000.0, 20.0, 1.0, 1.0, 72.0, 0.0, 4.0, 0.0, 100.0]),
                ("Breakfast of Radiation", [61.0, 0.0, 0.0, 2.0, 674.0, 100.0, 0.0, 0.0, 59.0, 0.0, 3.0, 0.0, 50.0]),
                ("Driven Box", [51.0, 0.0, 0.0, 0.0, 20000.0, 0.0, 1.0, 0.0, 50.0, 1.0, 6.0, 0.0, 100.0]),
                ("Drum Suite", [100.0, 0.0, 0.0, 0.0, 1000.0, 0.0, 1.0, 0.0, 44.0, 0.0, 13.0, 0.0, 50.0]),
                ("Drunken Filter", [29.0, 0.0, 5.0, 0.0, 522.0, 34.0, 0.0, 0.0, 56.0, 0.0, 6.0, 0.0, 100.0]),
                ("Fundamental Frequency", [0.0, 1.0, 5.0, 2.0, 420.0, 95.0, 0.0, 0.0, 0.0, 1.0, 9.0, 0.0, 50.0]),
                ("Gadget Kick", [50.0, 1.0, 0.0, 0.0, 180.0, 30.0, 0.0, 0.0, 30.0, 0.0, 0.0, 1.0, 50.0]),
                ("Grade A", [50.0, 1.0, 3.0, 1.0, 880.0, 50.0, 0.0, 2.0, 50.0, 0.0, 0.0, 1.0, 50.0]),
                ("Lowest Fidelity", [70.0, 0.0, 3.0, 2.0, 1549.0, 54.0, 0.0, 0.0, 55.0, 0.0, 6.0, 1.0, 100.0]),
                ("Metal Screamer", [0.0, 1.0, 2.0, 0.0, 20000.0, 0.0, 0.0, 2.0, 100.0, 0.0, 4.0, 0.0, 100.0]),
                ("Mix-n-Mojo", [100.0, 0.0, 1.0, 0.0, 6000.0, 30.0, 0.0, 0.0, 33.0, 0.0, 7.0, 0.0, 50.0]),
                ("Rez Box", [63.0, 0.0, 0.0, 0.0, 4593.0, 78.0, 0.0, 0.0, 46.0, 0.0, 1.0, 0.0, 100.0]),
                ("Ridiculous Resonance", [100.0, 0.0, 0.0, 0.0, 1876.0, 100.0, 0.0, 0.0, 69.0, 0.0, 9.0, 0.0, 100.0]),
                ("Slightly Burned", [0.0, 1.0, 1.0, 0.0, 20000.0, 48.0, 0.0, 1.0, 100.0, 0.0, 6.0, 1.0, 100.0]),
                ("Spasm", [50.0, 1.0, 6.0, 1.0, 1870.0, 100.0, 0.0, 2.0, 10.0, 0.0, 2.0, 0.0, 50.0]),
                ("Supermarket Speakers", [100.0, 0.0, 1.0, 1.0, 1876.0, 47.0, 0.0, 0.0, 44.0, 0.0, 9.0, 0.0, 89.0]),
                ("The Old School", [100.0, 0.0, 1.0, 2.0, 766.0, 0.0, 0.0, 2.0, 100.0, 0.0, 6.0, 1.0, 100.0]),
                ("Tin Can Telephony", [61.0, 0.0, 1.0, 2.0, 2800.0, 85.0, 0.0, 1.0, 0.0, 1.0, 2.0, 0.0, 50.0]),
            ];
            for (name, v) in list {
                out.push((name, v.to_vec()));
            }
        }
        "chorus_flanger" => {
            // Mode (0 Chorus, 1 Flanger), Speed, Width, Intensity, Transience.
            for (name, mode, speed, width, intensity, transience) in [
                ("Aggressive Flange", 1.0, 2.7, 86.0, 87.0, 52.0),
                ("Heavy Chorus", 0.0, 3.9, 16.0, 100.0, 81.0),
                ("High Voice", 0.0, 2.2, 33.0, 59.0, 0.0),
                ("Metallic Vibrato", 1.0, 10.0, 17.0, 100.0, 0.0),
                ("Mild Tension", 0.0, 1.4, 76.0, 69.0, 66.0),
                ("Smooth Chorus", 0.0, 0.1, 100.0, 83.0, 30.0),
                ("Springy Flanger", 1.0, 5.1, 83.0, 33.0, 20.0),
                ("Subtle Flanger", 1.0, 2.1, 17.0, 33.0, 0.0),
                ("Swirl Pool", 0.0, 0.1, 100.0, 89.0, 70.0),
                ("Thick Chorus", 0.0, 6.0, 47.0, 100.0, 0.0),
                ("Vocal Thickening", 0.0, 2.0, 100.0, 37.0, 0.0),
                ("Water Flange", 1.0, 0.9, 58.0, 73.0, 86.0),
            ] {
                out.push(preset(
                    e,
                    name,
                    &[("mode", mode), ("speed", speed), ("width", width), ("intensity", intensity), ("transience", transience)],
                ));
            }
        }
        "hard_limiter" => {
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
                out.push(preset(
                    e,
                    name,
                    &[("mode", mode), ("max_amplitude_db", max), ("boost_db", boost), ("lookahead_ms", look), ("release_ms", release)],
                ));
            }
        }
        "single_band_compressor" | "tube_compressor" => {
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
        "multiband_compressor" => {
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
                    [
                        [-10.0, -2.0, 2.5, 10.0, 100.0],
                        [-10.0, -2.0, 2.0, 10.0, 100.0],
                        [-20.0, 5.0, 1.8, 10.0, 100.0],
                        [-22.0, 5.0, 2.0, 10.0, 100.0],
                    ],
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
                    [
                        [-60.0, -18.0, 20.0, 10.0, 100.0],
                        [-30.0, 0.0, 3.0, 10.0, 100.0],
                        [0.0, 0.0, 1.0, 10.0, 100.0],
                        [-60.0, 0.0, 20.0, 10.0, 100.0],
                    ],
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
        "dynamics_processing" => {
            use compressors::dynproc::{COMPRESSOR as C, EXPANDER as E, NEUTRAL as N};
            // Thresholds (T1 first), segments from the top (type, ratio; 1000 is Infinite),
            // Make-Up Gain, Spline Curves, then the Settings tab: Look-Ahead, Noise Gating, Input
            // Gain, detector Attack and Release, RMS, Output Gain, gain Attack and Release, Link
            // Channels, Low and High Cutoff.
            let list: [DynProcPreset; 32] = [
                (
                    "3:1, Expander < 10dB",
                    &[-10.0, -38.8, -93.9],
                    &[(N, 1.0), (E, 3.0), (C, 15.31), (E, 1000.0)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 500.0, 0.0, 20.0, 24000.0],
                ),
                ("Boomy Kick", &[-25.0], &[(C, 5.0), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 20.0, 200.0, 0.0, 20.0, 24000.0]),
                (
                    "Broadcast Limiter",
                    &[-30.0],
                    &[(C, 20.0), (N, 1.0)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 50.0, 1.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "Cardboard Kick Drum",
                    &[-30.0],
                    &[(C, 10.0), (N, 1.0)],
                    15.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 0.0, 500.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "Cardboard Snare",
                    &[-45.0],
                    &[(C, 5.0), (N, 1.0)],
                    10.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 40.0, 500.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "Classic Soft Knee",
                    &[-10.0, -24.0, -40.0],
                    &[(C, 5.0), (C, 2.5), (C, 1.5), (E, 1.19)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 10.0, 250.0, 1.0, 20.0, 24000.0],
                ),
                (
                    "Compander",
                    &[-9.0, -40.0, -71.6],
                    &[(C, 3.75), (C, 1.1), (E, 2.0), (E, 1000.0)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 0.0, 40.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "DeEsser Hard",
                    &[-35.0],
                    &[(C, 4.02), (N, 1.0)],
                    0.0,
                    false,
                    [2.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 400.0, 0.0, 4352.0, 13060.0],
                ),
                (
                    "DeEsser Light",
                    &[-24.0],
                    &[(C, 1.5), (N, 1.0)],
                    0.0,
                    false,
                    [2.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 400.0, 0.0, 4352.0, 13060.0],
                ),
                (
                    "DeEsser Medium",
                    &[-30.0],
                    &[(C, 2.0), (N, 1.0)],
                    0.0,
                    false,
                    [2.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 400.0, 0.0, 4352.0, 13060.0],
                ),
                (
                    "Drum Machine Limiter",
                    &[-18.0],
                    &[(C, 5.45), (N, 1.0)],
                    14.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 10.0, 250.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "E. Guitar Gate",
                    &[-24.0, -45.7, -49.3],
                    &[(C, 5.45), (E, 1.6), (E, 14.81), (E, 1000.0)],
                    12.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 250.0, 0.0, 20.0, 24000.0],
                ),
                ("Fast Drums", &[-20.0], &[(C, 2.5), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 2.0, 20.0, 50.0, 0.0, 20.0, 24000.0]),
                ("Fat Bass", &[-30.0], &[(C, 6.0), (N, 1.0)], 12.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 50.0, 40.0, 0.0, 20.0, 24000.0]),
                ("Fat Snare", &[-25.0], &[(C, 4.03), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 100.0, 200.0, 0.0, 20.0, 24000.0]),
                (
                    "Maximum Pumping",
                    &[-27.6, -75.97],
                    &[(C, 21.9), (C, 2.4), (E, 3.01)],
                    20.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 100.0, 1.0, 0.0, 24.0, 100.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "Nasty Guitar",
                    &[-20.0, -29.0, -34.7],
                    &[(C, 5.41), (E, 1.6), (E, 13.96), (E, 1000.0)],
                    14.0,
                    false,
                    [7.0, 0.0, 0.0, 1.0, 300.0, 1.0, -2.0, 2.0, 750.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "Noise Gate @ 10dB",
                    &[-10.0, -19.6],
                    &[(N, 1.0), (E, 8.9), (C, 18.7)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 500.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "Noise Gate @ 20dB",
                    &[-20.0, -30.8, -93.7],
                    &[(N, 1.0), (E, 7.1), (C, 19.06), (E, 1000.0)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 500.0, 0.0, 20.0, 24000.0],
                ),
                ("Pick Bass", &[-18.0], &[(N, 1.0), (C, 3.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 2.0, 15.0, 54.0, 0.0, 20.0, 24000.0]),
                (
                    "Rap Presence",
                    &[-20.0, -73.3],
                    &[(C, 2.99), (E, 1.5), (E, 1000.0)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 0.0, 100.0, 0.0, 20.0, 24000.0],
                ),
                ("Rock Vocal", &[-24.0], &[(C, 3.48), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 0.0, 100.0, 0.0, 20.0, 24000.0]),
                ("Slap Bass", &[-14.0], &[(C, 2.0), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 24.0, 100.0, 0.0, 20.0, 24000.0]),
                ("Slow Drums", &[-22.0], &[(C, 2.5), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 0.0, 120.0, 0.0, 20.0, 24000.0]),
                ("Smooth Vocal", &[-20.0], &[(C, 2.0), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 150.0, 0.0, 20.0, 24000.0]),
                (
                    "Snare Shell Ring",
                    &[-40.0],
                    &[(C, 4.0), (N, 1.0)],
                    20.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 5.0, 40.0, 0.0, 20.0, 24000.0],
                ),
                (
                    "Soft Limit -12dB",
                    &[-12.0],
                    &[(C, 120.0), (N, 1.0)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 8.0, 5.0, 15.0, 1.0, 20.0, 24000.0],
                ),
                (
                    "Soft Limit -24dB",
                    &[-24.0],
                    &[(C, 120.0), (N, 1.0)],
                    0.0,
                    true,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 16.0, 5.0, 15.0, 1.0, 20.0, 24000.0],
                ),
                (
                    "Stereo Rock Mix",
                    &[-10.0],
                    &[(C, 2.0), (N, 1.0)],
                    0.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 10.0, 0.0, 1.0, 20.0, 24000.0],
                ),
                (
                    "Thunder Drums",
                    &[-39.94],
                    &[(C, 17.14), (E, 1.33)],
                    20.0,
                    false,
                    [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 12.0, 30.0, 15.0, 1.0, 20.0, 24000.0],
                ),
                ("Vocal Limiter", &[-8.0], &[(C, 6.15), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 0.0, 200.0, 0.0, 20.0, 24000.0]),
                ("Voice Over", &[-15.0], &[(C, 2.5), (C, 2.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 0.0, 150.0, 0.0, 20.0, 24000.0]),
            ];
            for (name, thresholds, segments, makeup, spline, settings) in list {
                let (_, mut v) = preset(e, name, &[]);
                v[compressors::dynproc::POINTS] = thresholds.len() as f64;
                for (k, t) in thresholds.iter().enumerate() {
                    v[compressors::dynproc::THRESHOLD + k] = *t;
                }
                for (s, (kind, ratio)) in segments.iter().enumerate() {
                    v[compressors::dynproc::SEGMENT + 2 * s] = *kind;
                    v[compressors::dynproc::SEGMENT + 2 * s + 1] = *ratio;
                }
                v[compressors::dynproc::SPLINE] = if spline { 1.0 } else { 0.0 };
                v[compressors::dynproc::MAKEUP] = makeup;
                v[compressors::dynproc::LOOKAHEAD..compressors::dynproc::LOOKAHEAD + 12].copy_from_slice(&settings);
                out.push((name, v));
            }
        }
        "graphic_phase_shifter" => {
            // Scale (0 Linear, 1 Logarithmic), Range (0 180, 1 360), Channel (0 Both, 1 Left, 2
            // Right), FFT Size (0 4096 .. 3 32768), Spline, then the points (Hz, degrees). The points
            // were fitted to the taps Audition gives each preset on an impulse: they reproduce them
            // to the 24-bit rounding, except Mono to Stereo (0.1 %) and Super Widener (0.5 %).
            type Gps = (&'static str, [f64; 5], &'static [(f64, f64)]);
            let list: [Gps; 10] = [
                ("+90 Degrees", [1.0, 0.0, 0.0, 2.0, 0.0], &[(20.0, 90.0), (24000.0, 90.0)]),
                ("-90 Degrees", [1.0, 0.0, 0.0, 2.0, 0.0], &[(20.0, -90.0), (24000.0, -90.0)]),
                (
                    "180 Degree Flip at 1kHz",
                    [1.0, 0.0, 0.0, 2.0, 1.0],
                    &[
                        (26.66, 0.08),
                        (724.31, 1.87),
                        (731.87, 179.39),
                        (812.16, 179.96),
                        (943.12, 180.67),
                        (940.48, -0.02),
                        (13671.82, 0.0),
                        (24000.0, 0.0),
                    ],
                ),
                (
                    "90 Degree Shift Below 100Hz",
                    [1.0, 0.0, 2.0, 2.0, 1.0],
                    &[(22.83, 90.0), (79.49, 90.01), (94.93, 89.94), (104.75, 0.0), (118.29, 0.0), (13537.52, 0.0), (24000.0, 0.0)],
                ),
                ("Linear Shift Over 360 Degrees", [0.0, 1.0, 0.0, 2.0, 0.0], &[(0.0, 0.0), (22050.0, 360.0), (24000.0, 360.0)]),
                (
                    "Mess with the Phase",
                    [1.0, 1.0, 0.0, 3.0, 0.0],
                    &[(23.41, 360.0), (100.74, -360.0), (810.59, 360.0), (6609.08, -360.0), (13657.94, 360.0), (24000.0, 360.0)],
                ),
                (
                    "Mono to Stereo",
                    [1.0, 0.0, 2.0, 3.0, 1.0],
                    &[
                        (20.7, 48.44),
                        (32.26, 77.02),
                        (43.59, 129.21),
                        (62.83, -0.61),
                        (601.95, -2.12),
                        (505.43, -0.64),
                        (945.17, -7.04),
                        (1415.13, -12.19),
                        (2824.66, -51.11),
                        (5085.43, -33.78),
                        (5849.91, 129.85),
                        (5882.73, 174.52),
                        (6491.12, 182.35),
                        (7021.9, -158.15),
                        (7709.81, -205.3),
                        (8658.62, 313.54),
                        (8931.74, -49.92),
                        (9088.84, -262.09),
                        (10271.69, 200.8),
                        (10652.61, 156.85),
                        (11227.88, -134.58),
                        (12628.27, 139.21),
                        (13620.75, 1.97),
                        (23644.46, -0.18),
                    ],
                ),
                (
                    "Phase Cancel the Low End (160 Hz)",
                    [1.0, 0.0, 1.0, 0.0, 0.0],
                    &[(20.0, -180.0), (160.0, -180.0), (160.0, 0.0), (13657.94, 0.0), (24000.0, 0.0)],
                ),
                (
                    "Stereo Widener from a Mono Source",
                    [1.0, 0.0, 2.0, 3.0, 0.0],
                    &[
                        (20.0, 0.0),
                        (818.37, 0.0),
                        (1537.7, 180.0),
                        (2223.85, -180.0),
                        (2889.31, 180.0),
                        (3539.79, -180.0),
                        (4178.58, 180.0),
                        (4807.81, -180.0),
                        (5428.96, 180.0),
                        (6043.14, -180.0),
                        (6651.2, 180.0),
                        (7253.8, -180.0),
                        (7851.48, 180.0),
                        (8444.68, -180.0),
                        (9033.78, 180.0),
                        (9619.11, -180.0),
                        (10200.92, 180.0),
                        (10779.47, -180.0),
                        (11354.96, 180.0),
                        (11927.58, -180.0),
                        (13657.94, 0.0),
                        (24000.0, 0.0),
                    ],
                ),
                (
                    "Super Widener (From Mono Source)",
                    [1.0, 1.0, 2.0, 0.0, 0.0],
                    &[
                        (23.77, -14.91),
                        (174.39, 12.56),
                        (259.56, -346.81),
                        (351.72, 237.62),
                        (820.33, -12.33),
                        (1002.33, 257.45),
                        (1286.39, -151.97),
                        (1789.39, 326.24),
                        (2239.45, 14.06),
                        (2589.34, 320.62),
                        (3416.29, 36.56),
                        (4878.79, -281.25),
                        (8492.66, -154.69),
                        (8605.49, 171.56),
                        (13657.94, -281.25),
                        (24000.0, -280.5),
                    ],
                ),
            ];
            for (name, head, pts) in list {
                let mut v: Vec<f64> = e.parameters().iter().map(|d| d.default).collect();
                v[..5].copy_from_slice(&head);
                v[graphic_phase_shifter::COUNT] = pts.len() as f64;
                for (k, (hz, deg)) in pts.iter().enumerate() {
                    v[graphic_phase_shifter::POINTS + 2 * k] = *hz;
                    v[graphic_phase_shifter::POINTS + 2 * k + 1] = *deg;
                }
                out.push((name, v));
            }
        }
        "stereo_expander" => {
            for (name, pan, expand) in [
                ("Center to Wide Left", -100.0, 300.0),
                ("Center to Wide Right", 100.0, 300.0),
                ("Focus Field", 0.0, 75.0),
                ("Narrow Field", 0.0, 50.0),
                ("Wide Field", 0.0, 200.0),
                ("Wider Field", 0.0, 300.0),
            ] {
                out.push(preset(e, name, &[("center_pan", pan), ("expand", expand)]));
            }
        }
        "scientific_filter" => {
            // Type, Mode, Cutoff, High Cutoff, set by (0 Order, 1 Transition), Order, Transition
            // Bandwidth, Stop Attn, Pass ripple, Gain, High width. Presets set by order show both
            // widths as an eighth of their cutoff.
            for (name, values) in [
                ("60Hz Hum Notch Filter", [0.0, 3.0, 59.0, 61.0, 0.0, 3.0, 7.37, 10.0, 0.0, 0.0, 7.625]),
                ("Drop Off Below 250Hz", [1.0, 1.0, 250.0, 16000.01, 0.0, 10.0, 31.25, 10.0, 0.0, 0.0, 2000.0]),
                ("Hiss Cut (above 10kHz)", [2.0, 0.0, 9999.98, 2646.0, 0.0, 10.0, 1250.0, 10.0, 0.0, 0.0, 330.75]),
                ("Leave the Bass (10Hz to 400Hz)", [2.0, 2.0, 10.0, 400.0, 0.0, 3.0, 1.25, 10.0, 1.0, 0.0, 50.0]),
                ("Notch around 1kHz by 6dB", [2.0, 3.0, 950.0, 1050.0, 1.0, 12.0, 10.0, 6.0, 0.01, 0.0, 80.0]),
                ("Remove Subsonic Rumble", [1.0, 1.0, 28.0, 5000.01, 0.0, 30.0, 3.5, 10.0, 0.0, 0.0, 625.0]),
                ("Strictly 1kHz", [1.0, 2.0, 500.0, 1500.0, 1.0, 66.0, 62.5, 15.0, 0.0, 3.0, 187.5]),
            ] {
                out.push((name, values.to_vec()));
            }
        }
        "parametric_eq" => {
            out = parametric_eq_factory_presets();
            if out.first().is_none_or(|(n, _)| *n != DEFAULT) {
                out.insert(0, preset(&ParametricEq, DEFAULT, &[]));
            }
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{all, validate};
    use super::*;

    #[test]
    fn every_preset_checks_out_and_default_comes_first() {
        for e in all() {
            let list = factory_presets(e.id());
            assert_eq!(list.first().map(|(n, _)| *n), Some(DEFAULT), "{}", e.id());
            for (name, values) in &list {
                assert_eq!(validate(*e, values), Ok(()), "{} preset {name}", e.id());
            }
            let mut names: Vec<_> = list.iter().map(|(n, _)| *n).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), list.len(), "{}: names are unique", e.id());
        }
        assert!(factory_presets("no_such_effect").is_empty());
    }

    #[test]
    fn presets_change_what_they_name() {
        let amp = factory_presets("amplify");
        assert_eq!(amp.len(), 9);
        assert_eq!(amp.iter().find(|(n, _)| *n == "-6dB Cut").map(|(_, v)| v.clone()), Some(vec![-6.0, -6.0, 1.0]));
        let geq = factory_presets("graphic_eq");
        let hi = geq.iter().find(|(n, _)| *n == "Quick Hi-Pass Filter").map(|(_, v)| v.clone()).unwrap_or_default();
        assert_eq!((&hi[1..6], hi[6], hi[super::super::GEQ_RANGE]), (&[-60.0; 5][..], 0.0, 120.0));
        let notch = factory_presets("notch");
        assert_eq!(notch.len(), 28);
        let dtmf = notch.iter().find(|(n, _)| *n == "DTMF Upper Tones Removal").map(|(_, v)| v.clone()).unwrap_or_default();
        assert_eq!((dtmf[6], dtmf[2], dtmf[8], dtmf[notch::FIX_GAIN_DB]), (1209.0, 0.0, 1.0, -24.0));
        assert_eq!(factory_presets("delay").len(), 14);
        assert_eq!(factory_presets("dynamics").len(), 11);
        assert_eq!(factory_presets("echo").len(), 14);
        assert_eq!(factory_presets("analog_delay").len(), 21);
        assert_eq!(factory_presets("chorus").len(), 15);
        assert_eq!(factory_presets("flanger").len(), 18);
        assert_eq!(factory_presets("phaser").len(), 18);
        assert_eq!(factory_presets("guitar_suite").len(), 19);
        assert_eq!(factory_presets("chorus_flanger").len(), 13);
        assert_eq!(factory_presets("speech_leveler").len(), 5);
        assert_eq!(factory_presets("hard_limiter").len(), 10);
        assert_eq!(factory_presets("single_band_compressor").len(), 17);
        assert_eq!(factory_presets("tube_compressor").len(), 17);
        assert_eq!(factory_presets("multiband_compressor").len(), 19);
        assert_eq!(factory_presets("dynamics_processing").len(), 33);
        assert_eq!(factory_presets("stereo_expander").len(), 7);
        assert_eq!(factory_presets("scientific_filter").len(), 8);
        assert_eq!(factory_presets("graphic_phase_shifter").len(), 11);
        // 15 for 10 bands, 14 for 20 and 21 for 30, one (Default) shared.
        assert_eq!(factory_presets("graphic_eq").len(), 50);
        let toy = factory_presets("multiband_compressor").into_iter().find(|(n, _)| *n == "Toy").map(|(_, v)| v).unwrap_or_default();
        let solo = |b: usize| toy[compressors::multiband::BAND + b * compressors::multiband::STRIDE + 5];
        assert_eq!((toy[0], solo(0), solo(1), solo(2), solo(3)), (921.0, 0.0, 1.0, 1.0, 0.0));
        let swap = factory_presets("channel_mixer");
        assert_eq!(swap.iter().find(|(n, _)| *n == "Swap Left & Right").map(|(_, v)| v[..4].to_vec()), Some(vec![0.0, 100.0, 100.0, 0.0]));
    }
}
