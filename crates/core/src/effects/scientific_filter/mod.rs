//! Scientific Filter, as Audition's: Bessel, Butterworth, Chebychev or Elliptical response,
//! LowPass, HighPass, BandPass or BandStop, set either by Order or by Transition Bandwidth with
//! Stop Attenuation and Pass Ripple, plus an output Gain. Controls, ranges and presets were read
//! from Audition 2025's dialog (2026-12-09).
//!
//! The design is the textbook one: an analog prototype low-pass at 1 rad/s (Butterworth poles
//! on the unit circle, Chebyshev type I poles on an ellipse, Bessel poles from the reverse Bessel
//! polynomial scaled to -3 dB at 1 rad/s), a frequency transform to the mode, the bilinear
//! transform with prewarped edges, then second-order sections. The Elliptical type uses the
//! Chebyshev poles (equal ripple in the pass band) without the stop-band zeros.
//!
//! With Transition Bandwidth the order is the smallest that reaches Stop Attenuation that far
//! past the edge with Pass Ripple in the pass band; band modes count both skirts, as Audition's
//! greyed Order field shows (twice the prototype order).

mod design;
mod prototypes;
mod runner;
#[cfg(test)]
mod tests;

pub use design::Design;
pub use runner::ScientificFilter;

pub const TYPE: usize = 0;
pub const MODE: usize = 1;
pub const CUTOFF: usize = 2;
pub const HIGH_CUTOFF: usize = 3;
pub const BY_TRANSITION: usize = 4;
pub const ORDER: usize = 5;
pub const TRANSITION: usize = 6;
pub const STOP_ATTN: usize = 7;
pub const PASS_RIPPLE: usize = 8;
pub const GAIN: usize = 9;
/// Band modes' second transition, Audition's "High width": the skirt above High Cutoff.
pub const HIGH_WIDTH: usize = 10;
