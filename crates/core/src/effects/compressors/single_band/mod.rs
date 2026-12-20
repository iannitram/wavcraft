//! Single-band Compressor and Tube-modeled Compressor effects.

mod dsp;
mod effects;
mod params;
#[cfg(test)]
mod tests;

pub use effects::{SingleBandCompressor, TubeCompressor};
pub use params::comp;
