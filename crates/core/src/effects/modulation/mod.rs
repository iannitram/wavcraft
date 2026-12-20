//! Modulation effects: Chorus, Flanger and Phaser.
//!
//! Chorus: the dry sound is scaled by Dry, voices sit evenly across the Stereo Field (at 100 %
//! each outer voice stays on its own side), and each voice reads its own delay line through a
//! smooth cosine-interpolated random walk `D * (0.875 + 0.375 n(t))` at the Delay Rate with a
//! distinct seed per voice, scaled by Wet. Voices take their input from their side (or both sides
//! averaged when Average Left & Right Channel Input is enabled), sit `Spread` apart in delay,
//! feed back into their own line, and are amplitude-modulated by Modulation Depth at Modulation
//! Rate. Add Binaural Cues delays each voice's far side by up to 0.6 ms. Highest Quality uses
//! cubic interpolation instead of linear.
//!
//! Flanger: the dry sound is `1 - Mix`, the delayed copy is inverted by default (Inverted flips
//! its polarity), and feedback alternates sign per repeat without cross-channel bleed. The delay
//! sweeps between Initial and Final Delay Time using a triangle (or sine when Sinusoidal is set)
//! at the Modulation Rate, with the right channel offset by Stereo Phasing degrees. Special
//! Effects adds a second inverted tap at half the delay.

mod chorus_effect;
mod common;
mod flanger_effect;
mod phaser_effect;

pub use chorus_effect::{Chorus, chorus};
pub use flanger_effect::{Flanger, flanger};
pub use phaser_effect::{Phaser, phaser};
