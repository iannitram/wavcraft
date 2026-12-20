//! Scientific analogue-prototype filters realised as bilinear-transform biquad cascades.
//!
//! Butterworth, Chebyshev I, Chebyshev II, and Bessel lowpass and highpass filters are
//! implemented. Bessel orders 1..=8 use tabulated normalised poles; Bessel orders 0 and 9
//! and above return `SciFilterError`. Bandpass, bandstop, and elliptic filters
//! are deferred because they are not part of the feature-log row. An invalid sample rate or
//! cutoff still returns an empty design, and `process_filter` consequently returns the dry
//! input. NaN parameters are
//! treated as invalid for the design (ripple and attenuation NaNs use safe defaults).
//! For Butterworth, Chebyshev I, and Chebyshev II, order zero gives an empty design, so
//! `process_filter` returns the input unchanged. Bessel order zero is an error (see above).

mod design;
mod process;
mod prototype;
mod types;

#[cfg(test)]
mod tests;

pub use design::design_filter;
pub use process::{magnitude_response_db, process_filter};
pub use types::{BiquadSection, FilterFamily, ResponseType, SciFilterError};

#[cfg(test)]
use prototype::bessel_poles;
