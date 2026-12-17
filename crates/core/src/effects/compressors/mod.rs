//! Audition's Amplitude and Compression processors that WavCraft lacked: Hard Limiter,
//! Single-band Compressor, Tube-modeled Compressor, Multiband Compressor and Dynamics Processing.
//! The controls, their ranges and the factory presets were read from Audition 2025's dialogs
//! (2026-12-09); the processing follows Audition's published descriptions of each control.
//!
//! Common shape: a level detector feeds a static curve (input dB to output dB), the difference
//! is the gain in dB, and that gain moves towards its target at the attack time when it falls
//! and the release time when it rises. Times are one-pole time constants.
//!
//! Lookahead (Hard Limiter, Dynamics Processing) delays the audio inside a stream. The offline
//! run ([`Ahead`]) reads that many frames past each chunk from the document, so the processed
//! range stays aligned with the original.

mod common;
mod dynamics_processing;
mod hard_limiter;
mod multiband_comp;
mod single_band;

pub(super) use common::{Ahead, Latent, Live};
pub use dynamics_processing::{Curve, DynamicsProcessing, dynproc};
pub use hard_limiter::{HardLimiter, limiter};
pub use multiband_comp::{MultibandCompressor, multiband};
pub use single_band::{SingleBandCompressor, TubeCompressor, comp};
