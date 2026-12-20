//! Header writers for WAV/RF64, AIFF/AIFF-C, Sony Wave64, Apple CAF, and Sun/NeXT AU.

mod aiff;
mod plain;
mod wav;

pub(super) use self::aiff::write_aiff_header;
pub(crate) use self::plain::{W64_DATA, W64_FMT, W64_RIFF, W64_WAVE};
pub(super) use self::plain::{write_au_header, write_caf_header, write_w64_header};
pub(crate) use self::wav::{WavHeaderSpec, write_header};
