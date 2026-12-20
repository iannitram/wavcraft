//! WAV / BWF / RF64 chunk parser, header helpers, and marker reader.

mod bytes;
mod header;
mod markers;
mod open;

pub(crate) use bytes::{be_u16, be_u32, fixed_str, le_u32, le_u64, tag};
pub(crate) use header::{Fmt, WAVE_FORMAT_IEEE_FLOAT, WAVE_FORMAT_PCM, is_wav, parse_fmt};
pub(super) use markers::read_wav_markers;
pub(super) use open::open_wav;
