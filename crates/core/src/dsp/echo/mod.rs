//! Feedback delay (echo) DSP helpers for mono, tailed, and interleaved stereo buffers.

mod mono;
mod stereo;

pub use mono::{MAX_FEEDBACK, MAX_TAIL_SAMPLES, echo, echo_with_tail, ms_to_samples};
pub use stereo::{EchoChannel, echo_stereo_interleaved};

#[cfg(test)]
mod tests;
