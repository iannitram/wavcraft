//! Filter and phase shifter factory presets (Notch Filter, Scientific Filter, Graphic Phase Shifter).

use super::super::{Effect, graphic_phase_shifter, notch};
use super::preset;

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

pub(super) fn notch(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(super) fn scientific_filter(out: &mut Vec<(&'static str, Vec<f64>)>) {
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

pub(super) fn graphic_phase_shifter(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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
            &[(26.66, 0.08), (724.31, 1.87), (731.87, 179.39), (812.16, 179.96), (943.12, 180.67), (940.48, -0.02), (13671.82, 0.0), (24000.0, 0.0)],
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
