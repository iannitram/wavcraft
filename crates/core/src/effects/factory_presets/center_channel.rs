//! Center Channel Extractor factory presets, as read from Audition 2025's dialog.

use super::super::Effect;
use super::preset;

/// Name, range (4 is Custom), Start, End, Crossover Bleed, Phase Discrimination, Amplitude
/// Discrimination, Amplitude Bandwidth, center dB, side dB, Overlays, Window Width.
#[rustfmt::skip]
const PRESETS: &[(&str, [f64; 11])] = &[
    ("Acapella",                     [4.0, 115.0, 17_000.0, 68.0, 6.0, 3.0,  7.0,   0.0, -48.0, 5.0,  80.7]),
    ("Amplify Vocals 6dB",           [0.0,  90.0, 20_000.0, 50.0, 5.0, 2.0, 10.0,   6.0,   0.0, 5.0,  88.8]),
    ("Boost Center Channel Bass",    [2.0,  20.0,    120.0, 50.0, 5.0, 2.0, 10.0,  10.0,   0.0, 5.0,  88.8]),
    ("Karaoke (Drop Vocals 20dB)",   [4.0, 125.0, 15_000.0, 80.0, 6.0, 1.0,  5.0, -20.0,   0.0, 5.0,  88.8]),
    ("Lift Vocals 10dB",             [0.0,  90.0, 20_000.0, 77.0, 5.0, 2.0,  4.0,   0.0, -10.0, 5.0,  88.8]),
    ("Sing Along (Drop Vocals 6dB)", [0.0,  90.0, 20_000.0, 50.0, 5.0, 2.0,  8.0,  -6.0,   0.0, 5.0,  67.3]),
    ("Vocal Remove",                 [4.0, 120.0, 20_000.0, 90.0, 5.0, 6.0,  9.0, -40.0,   0.0, 5.0, 100.0]),
];

/// The setting each column of [`PRESETS`] sets.
const IDS: [&str; 11] =
    ["range", "start_hz", "end_hz", "bleed", "phase_disc", "amp_disc", "amp_bandwidth", "center_db", "side_db", "overlays", "window_width"];

/// Append the Center Channel Extractor presets to `out`.
pub(super) fn center_channel(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    for (name, values) in PRESETS {
        let set: Vec<(&str, f64)> = IDS.iter().copied().zip(*values).collect();
        out.push(preset(e, name, &set));
    }
}
