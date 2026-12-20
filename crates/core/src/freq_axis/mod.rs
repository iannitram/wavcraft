//! The spectral display's frequency axis: which band is shown (`min_hz`..`max_hz`), on a linear
//! or a logarithmic scale, and the maths to scroll it, zoom it, map a frequency to a picture row
//! and place the ruler's ticks. Pure arithmetic, no UI.
//!
//! The picture itself is drawn by [`crate::spectrogram`] from the same band (it reads only the
//! FFT bins the band covers, and its overview cache does not depend on the band), so moving or
//! zooming the axis never re-reads the file's audio beyond the columns on screen.

mod axis;
mod scale;
#[cfg(test)]
mod tests;
mod ticks;

pub use axis::FreqAxis;
pub use scale::{DEFAULT_LOG_MIN_HZ, MIN_LINEAR_SPAN_HZ, MIN_LOG_HZ, MIN_LOG_RATIO, PARTIAL_KNEE_HZ, Scale};
pub use ticks::{Tick, format_hz};
