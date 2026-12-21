//! Doppler shifter, sub-job a (roadmap B089): the path model. A source moves in a straight line
//! past a listener. This module turns that move into per-sample lists that a delay line can use:
//! the distance, the propagation delay and the distance gain. No audio is touched here.
//!
//! Coordinates are metres on a flat plane as `(x, y)`. Every calculation runs in f64 and is cast
//! to f32 once, at the end.

#[cfg(test)]
mod tests;

/// Speed of sound in air, metres per second.
pub const SPEED_OF_SOUND: f32 = 343.0;

/// A straight move of a source past a fixed listener.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Path {
    /// Where the source is at sample 0.
    pub start: (f32, f32),
    /// Where the source stops; it stays there once reached.
    pub end: (f32, f32),
    /// Where the listener stands.
    pub listener: (f32, f32),
    /// How fast the source moves from `start` towards `end`, metres per second.
    pub speed_m_s: f32,
}

/// The distance in metres from the listener to the source at each of `frames` samples.
///
/// Sample `i` is at `i / rate` seconds. The source does not move when the speed is not above 0
/// or not finite, when `rate` is not finite or not above 0, or when `start == end`. When a
/// coordinate is not finite the result is `frames` zeros.
pub fn distances(path: &Path, frames: usize, rate: f32) -> Vec<f32> {
    let coords = [path.start.0, path.start.1, path.end.0, path.end.1, path.listener.0, path.listener.1];
    if coords.iter().any(|c| !c.is_finite()) {
        return vec![0.0; frames];
    }
    let (sx, sy) = (f64::from(path.start.0), f64::from(path.start.1));
    let (ex, ey) = (f64::from(path.end.0), f64::from(path.end.1));
    let (lx, ly) = (f64::from(path.listener.0), f64::from(path.listener.1));
    let (dx, dy) = (ex - sx, ey - sy);
    let length = dx.hypot(dy);
    let moving = length > 0.0 && path.speed_m_s.is_finite() && path.speed_m_s > 0.0 && rate.is_finite() && rate > 0.0;
    (0..frames)
        .map(|index| {
            let fraction = if moving { (f64::from(path.speed_m_s) * index as f64 / f64::from(rate) / length).min(1.0) } else { 0.0 };
            (sx + dx * fraction - lx).hypot(sy + dy * fraction - ly) as f32
        })
        .collect()
}

/// The propagation delay in samples for each distance: `distance / c * rate`.
///
/// An element is 0.0 when it is not finite or not above 0. Every element is 0.0 when `rate` or
/// `c` is not finite or not above 0.
pub fn delays_samples(distances: &[f32], rate: f32, c: f32) -> Vec<f32> {
    let valid = rate.is_finite() && rate > 0.0 && c.is_finite() && c > 0.0;
    distances.iter().map(|&d| if valid && d.is_finite() && d > 0.0 { (f64::from(d) / f64::from(c) * f64::from(rate)) as f32 } else { 0.0 }).collect()
}

/// The gain for each distance: 1.0 up to `ref_m`, then `ref_m / distance` (1/r).
///
/// Every element is 1.0 when `ref_m` is not finite or not above 0. An element that is not finite
/// is 1.0.
pub fn gains(distances: &[f32], ref_m: f32) -> Vec<f32> {
    let valid = ref_m.is_finite() && ref_m > 0.0;
    distances.iter().map(|&d| if valid && d.is_finite() && d > ref_m { (f64::from(ref_m) / f64::from(d)) as f32 } else { 1.0 }).collect()
}
