//! FFT-based convolution and a convolution reverb for mono samples.
//!
//! The FFT is `rustfft` with `f64` internal buffers.
//!
//! Not in this change: IR file loading; EQ.

mod linear;
mod reverb;

#[cfg(test)]
mod tests;

pub use linear::convolve;
pub use reverb::convolution_reverb;
