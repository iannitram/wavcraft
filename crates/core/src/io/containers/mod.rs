//! Readers for the containers WavCraft reads itself besides WAV and AIFF (item f91): Sony Wave64,
//! Apple CAF (linear PCM and float; other CAF codecs go to symphonia), Sun/NeXT AU (PCM and
//! float), and headerless raw data described by the person ([`RawSpec`]). All of them stream
//! through `stream_pcm`, a chunk at a time, with the same conversion as WAV, so samples are exact.

mod au;
mod caf;
mod raw;
mod w64;

pub(super) use au::{is_au, open_au};
pub(super) use caf::{is_caf, open_caf};
pub(super) use raw::open_raw;
pub use raw::{RAW_MAX_CHANNELS, RAW_MAX_RATE_HZ, RawEncoding, RawSpec};
pub(super) use w64::{is_w64, open_w64};
