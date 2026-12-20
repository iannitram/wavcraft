//! Vertical waveform zoom, amplitude scale units and ruler tick generation.

mod scale;
mod ticks;
mod zoom;

#[cfg(test)]
mod tests;

pub use scale::AmpScale;
pub use ticks::Tick;
pub use zoom::AmpZoom;
