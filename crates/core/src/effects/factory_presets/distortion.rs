//! Distortion factory presets. The curves were measured in Audition 2025: my own test signals run
//! through each preset, and the point positions as its dialog shows them.

use super::super::Effect;
use super::super::distortion::{COUNT, CURVE_SMOOTHING, POINTS, RANGE, TIME_SMOOTHING};

/// A preset: name, dB Range, Positive and Negative Curve Smoothing, Time Smoothing, and the
/// (input dB, output dB) points of the Positive and the Negative curve.
type Preset = (&'static str, [f64; 4], [&'static [(f64, f64)]; 2]);

#[rustfmt::skip]
const PRESETS: &[Preset] = &[
    ("GreenRoom-Angus", [-60.0, 52.0, 42.0, 55.46], [
        &[(-60.0, -48.72), (-49.52, -31.6), (-31.62, -27.94), (-24.52, -16.83), (-18.32, -11.0), (0.0, -6.24)],
        &[(-60.0, -60.0), (-52.78, -38.63), (-36.77, -12.85), (-26.42, -13.63), (-6.94, -13.25), (0.0, -25.44)],
    ]),
    ("Infinite Distortion", [-110.0, 0.0, 0.0, 2.0], [
        &[(-110.0, -110.0), (-109.45, 0.0), (-96.62, 0.0), (-96.28, -110.0), (-88.92, -110.0), (-88.38, 0.0), (-79.72, 0.0), (-79.2, -110.0), (-66.32, -110.0), (-66.06, 0.0), (-59.53, 0.0), (-59.04, -110.0), (-50.53, -110.0), (-48.95, 0.0), (-31.66, 0.0), (-31.19, -110.0), (-16.37, -110.0), (-15.82, 0.0), (0.0, 0.0)],
        &[(-110.0, -110.0), (-54.1, -110.0), (-52.63, 0.0), (0.0, 0.0)],
    ]),
    ("Knickerbocker-Angus", [-84.0, 35.0, 22.0, 24.38], [
        &[(-84.0, -84.0), (-74.71, -44.68), (-53.29, -20.6), (-30.16, -13.13), (-28.27, -8.99), (0.0, 0.0)],
        &[(-84.0, -84.0), (-71.21, -25.77), (-49.47, -27.25), (-33.55, -27.44), (0.0, -7.43)],
    ]),
    ("Maximum Pain", [-120.0, 0.0, 0.0, 0.0], [
        &[(-120.0, -120.0), (-119.4, 0.0), (-95.45, 0.0), (0.0, 0.0)],
        &[(-120.0, -120.0), (-119.42, 0.0), (-95.45, 0.0), (0.0, 0.0)],
    ]),
    ("Pick Skraper", [-85.0, 20.0, 32.0, 10.83], [
        &[(-85.0, -85.0), (-74.19, -74.84), (-61.36, -68.96), (-47.24, -38.4), (-32.86, -17.51), (0.0, -9.16)],
        &[(-85.0, -70.87), (-57.78, -63.95), (-31.89, -9.48), (0.0, -27.57)],
    ]),
    ("RingMode Bitsmasher", [-83.0, 23.0, 37.0, 3.06], [
        &[(-83.0, -75.65), (-68.64, -16.04), (-46.85, -13.32), (-25.65, -4.11), (0.0, -48.18)],
        &[(-83.0, -53.82), (-80.08, -69.04), (-60.34, -51.06), (-57.36, -9.58), (-26.66, -7.49), (0.0, -41.62)],
    ]),
    ("Snakeskin", [-64.0, 25.0, 15.0, 7.62], [
        &[(-64.0, -64.0), (-41.4, -40.13), (-29.44, -18.7), (-12.66, -10.12), (-4.84, -6.65), (0.0, -10.95)],
        &[(-64.0, -54.74), (-44.58, -41.01), (-32.92, -27.56), (-28.5, -14.03), (0.0, -6.11)],
    ]),
    ("Swamp Thing", [-86.0, 33.0, 30.0, 19.25], [
        &[(-86.0, -86.0), (-31.49, -19.5), (0.0, 0.0)],
        &[(-86.0, -86.0), (-50.13, -65.61), (0.0, 0.0)],
    ]),
    ("Tape Drive", [-61.0, 0.0, 30.0, 79.26], [
        &[(-61.0, -61.0), (-35.48, -6.36), (0.0, 0.0)],
        &[(-61.0, -61.0), (-56.01, -34.32), (0.0, 0.0)],
    ]),
    ("Ultimate Failure", [-30.0, 81.0, 12.0, 100.0], [
        &[(-30.0, -30.0), (0.0, -30.0), (0.0, 0.0)],
        &[(-30.0, -30.0), (-29.85, 0.0), (0.0, 0.0)],
    ]),
];

/// Append the Distortion presets to `out`.
pub(super) fn distortion(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    for (name, [range, positive, negative, time], curves) in PRESETS {
        let mut v: Vec<f64> = e.parameters().iter().map(|d| d.default).collect();
        v[RANGE] = *range;
        v[CURVE_SMOOTHING[0]] = *positive;
        v[CURVE_SMOOTHING[1]] = *negative;
        v[TIME_SMOOTHING] = *time;
        for (side, points) in curves.iter().enumerate() {
            v[COUNT[side]] = points.len() as f64;
            for (k, (input, output)) in points.iter().enumerate() {
                v[POINTS[side] + 2 * k] = *input;
                v[POINTS[side] + 2 * k + 1] = *output;
            }
        }
        out.push((name, v));
    }
}
