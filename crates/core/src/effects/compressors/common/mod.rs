//! Shared DSP building blocks for compressors and lookahead dynamics effects: dB conversion,
//! one-pole smoothers, envelope followers, lookahead runners, static compression curve, and
//! Linkwitz-Riley / RBJ biquad filters.

mod biquad;
mod dynamics;
mod latent;

pub(super) use biquad::{BUTTER_Q, Biquad, Split};
pub(super) use dynamics::{Envelope, FLOOR_DB, Smooth, coef, compress_db, from_db, get, to_db};
pub(super) use latent::delay_line;
pub(in crate::effects) use latent::{Ahead, Latent, Live};
