//! Modulation, pitch, stereo, and guitar suite factory presets.

mod suites;

pub(super) use suites::{chorus_flanger, guitar_suite, phaser};

use super::super::Effect;
use super::preset;

/// Appends factory presets for the channel mixer effect.
pub(super) fn channel_mixer(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

/// Appends factory presets for the stereo expander effect.
pub(super) fn stereo_expander(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

/// Appends factory presets for the pitch shift effect.
pub(super) fn pitch_shift(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    for (name, st, cents) in [("Angry Gerbil", 12.0, 0.0), ("Deathly Ill", -1.0, 0.0), ("Stretch", -9.0, 40.0), ("The Dark Lord", -12.0, 0.0)] {
        out.push(preset(e, name, &[("semitones", st), ("cents", cents)]));
    }
}

/// Appends factory presets for the chorus effect.
pub(super) fn chorus(out: &mut Vec<(&'static str, Vec<f64>)>) {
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

/// Appends factory presets for the flanger effect.
pub(super) fn flanger(out: &mut Vec<(&'static str, Vec<f64>)>) {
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
