//! The shared STFT analysis / overlap-add resynthesis engine (B011). One Hann window at 50 % or
//! 75 % overlap, a configurable FFT size, and a stateless chunk interface: the frame grid is
//! fixed to a caller-chosen origin in document frames, so any chunk of the output depends only on
//! the input within one FFT length of it. A caller that streams a document in chunks (a
//! [`crate::effects::Run`] that reads its own context, see [`read_padded`]) therefore gets exactly the output a single pass
//! over the whole range would give, with the overlap correct across every chunk boundary.
//!
//! Resynthesis windows again with the same Hann window and divides by the exact overlap sum of
//! the squared window, so an unmodified spectrum reproduces the input to float rounding.
//! Used by noise reduction; FFT Filter, Sound Remover and the other spectral tools build on it.

mod blend;
mod engine;
mod io;

pub use blend::blend_in_band;
pub use engine::{MAX_FFT, MIN_FFT, Placement, Stft};
pub use io::read_padded;

#[cfg(test)]
mod tests;
