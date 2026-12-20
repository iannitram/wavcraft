//! The preview worker for an effect dialog (E6.1): a thread that owns its own copy of the
//! document, loops the selection through an effect with
//! [`Preview`](wavcraft_core::effects::preview::Preview) in blocks, and writes the result into a
//! [`MonitorRing`](wavcraft_core::record::MonitorRing) for the output to play. New settings arrive
//! over a channel and take effect at the current position. When the output rate differs from the
//! file rate (E6.4), the blocks are resampled with [`Resampler`](wavcraft_core::resample::Resampler)
//! before they go into the ring. E6.2 starts it from the control channel.

mod converter;
mod handle;
#[cfg(test)]
mod tests;
mod worker;

pub use handle::EffectPreview;
