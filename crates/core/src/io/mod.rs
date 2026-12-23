//! Streamed open: a file goes into a new session store a chunk at a time, never whole into RAM.
//!
//! - **WAV / BWF / RF64** (PCM 8/16/24/32-bit, float 32/64, `WAVE_FORMAT_EXTENSIBLE`) and
//!   **AIFF / AIFF-C** (`NONE`, `twos`, `sowt`, `fl32`, `fl64`): our own chunk parser, then the
//!   data in 64 K-frame chunks, converted to `f32` exactly as `soundcraft-audio-io` converts
//!   (its decoder is the reference; a test compares every sample of every kit file), one block
//!   per channel per chunk.
//! - **Everything else** (MP3, FLAC, Ogg, AAC/ALAC, CAF, ADPCM WAV, …): `symphonia`, packet by
//!   packet, set up as `audio-io` sets it up, so both decode alike.
//!
//! The rules of the chunk parser follow `audio-io`'s on purpose (the same lenient reading of
//! truncated files, a data size of 0, RF64's `ds64`), so a file opens to the same samples either
//! way. What was wrong with a file that still opened is listed in
//! [`SourceFormat::warnings`](crate::doc::SourceFormat).

pub mod channel_mask;

mod aiff;
mod builder;
mod containers;
mod error;
mod open;
mod pcm;
mod symphonia;
mod wav;

#[cfg(test)]
mod tests;

use soundcraft_audio_io::{FileFormat, SampleFormat};

use crate::doc::SourceFormat;
use crate::store::Store;

pub use builder::{SourceSamples, store_encoding};
pub use containers::{RAW_MAX_CHANNELS, RAW_MAX_RATE_HZ, RawEncoding, RawSpec};
pub use error::{MAX_SAMPLE_RATE_HZ, OpenError};
pub use open::{OpenOptions, open, open_into, open_raw};

pub(crate) use aiff::{extended_to_f64, is_aiff};
pub(crate) use error::{check_rate, malformed, unsupported};
pub(crate) use symphonia::{check_container, counted_frames, format_from_codec, sample_format_of, sym_err};
pub(crate) use wav::{Fmt, WAVE_FORMAT_IEEE_FLOAT, WAVE_FORMAT_PCM, be_u16, be_u32, fixed_str, is_wav, le_u32, le_u64, parse_fmt, tag};

use aiff::{open_aiff, read_aiff_markers};
use builder::{Builder, CHUNK_FRAMES, MAX_SCRATCH_BYTES, sessions_folder, write_error};
use error::{check_channel_count, small_sample_warning};
use open::Job;
use pcm::{PcmKind, stream_pcm};
use symphonia::open_symphonia;
use wav::{open_wav, read_wav_markers};
