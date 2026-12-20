//! Channel mask utilities for WAV file channel layout conversion.
//!
//! This module provides functions to convert between channel masks and
//! speaker layouts for WAV files. The bit ordering follows the
//! WAVEFORMATEXTENSIBLE standard where bit n represents speaker n.

mod layout;
mod speaker;
#[cfg(test)]
mod tests;

pub use layout::{ChannelLayout, layout_from_mask, mask_from_layout};
pub use speaker::{Speaker, channel_count, mask_from_speakers, speakers_from_mask};
