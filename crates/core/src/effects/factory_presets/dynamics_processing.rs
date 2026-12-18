//! Dynamics Processing factory presets.

use super::super::{Effect, compressors};
use super::preset;

/// A Dynamics Processing preset: name, thresholds, segments (type, ratio), Make-Up Gain, Spline
/// Curves and the twelve Settings-tab values.
type DynProcPreset = (&'static str, &'static [f64], &'static [(f64, f64)], f64, bool, [f64; 12]);

pub(super) fn dynamics_processing(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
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
        ("Broadcast Limiter", &[-30.0], &[(C, 20.0), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 50.0, 1.0, 0.0, 20.0, 24000.0]),
        ("Cardboard Kick Drum", &[-30.0], &[(C, 10.0), (N, 1.0)], 15.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 0.0, 500.0, 0.0, 20.0, 24000.0]),
        ("Cardboard Snare", &[-45.0], &[(C, 5.0), (N, 1.0)], 10.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 40.0, 500.0, 0.0, 20.0, 24000.0]),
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
        ("DeEsser Hard", &[-35.0], &[(C, 4.02), (N, 1.0)], 0.0, false, [2.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 400.0, 0.0, 4352.0, 13060.0]),
        ("DeEsser Light", &[-24.0], &[(C, 1.5), (N, 1.0)], 0.0, false, [2.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 400.0, 0.0, 4352.0, 13060.0]),
        ("DeEsser Medium", &[-30.0], &[(C, 2.0), (N, 1.0)], 0.0, false, [2.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 1.0, 400.0, 0.0, 4352.0, 13060.0]),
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
        ("Snare Shell Ring", &[-40.0], &[(C, 4.0), (N, 1.0)], 20.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 5.0, 40.0, 0.0, 20.0, 24000.0]),
        ("Soft Limit -12dB", &[-12.0], &[(C, 120.0), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 8.0, 5.0, 15.0, 1.0, 20.0, 24000.0]),
        ("Soft Limit -24dB", &[-24.0], &[(C, 120.0), (N, 1.0)], 0.0, true, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 16.0, 5.0, 15.0, 1.0, 20.0, 24000.0]),
        ("Stereo Rock Mix", &[-10.0], &[(C, 2.0), (N, 1.0)], 0.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 0.0, 10.0, 0.0, 1.0, 20.0, 24000.0]),
        ("Thunder Drums", &[-39.94], &[(C, 17.14), (E, 1.33)], 20.0, false, [3.0, 0.0, 0.0, 1.0, 300.0, 1.0, 12.0, 30.0, 15.0, 1.0, 20.0, 24000.0]),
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
