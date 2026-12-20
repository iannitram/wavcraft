//! Notch Filter factory presets.

use super::super::super::{Effect, notch};
use super::super::preset;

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

pub(in super::super) fn notch(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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
        ("200 Hz and Octaves", [200.0, 400.0, 800.0, 1600.0, 3200.0, 6400.0], [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0], [true; 6], 0.0, true, None),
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
        ("50 Hz and Octaves", [50.0, 100.0, 200.0, 400.0, 800.0, 1600.0], [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0], [true; 6], 0.0, true, None),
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
        ("60 Hz and Octaves", [60.0, 120.0, 240.0, 480.0, 960.0, 1920.0], [-40.0, -32.0, -24.0, -20.0, -16.0, -12.0], [true; 6], 0.0, true, None),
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
        ("Reduce High Freq Timecode Bleed", [11000.0, 12000.0, 13000.0, 15800.0, 16800.0, 17800.0], [-40.0; 6], [true; 6], 0.0, true, Some(-40.0)),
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
