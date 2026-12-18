//! Codec-to-format, sample-format, and error mapping for symphonia streams.

use soundcraft_audio_io::{FileFormat, SampleFormat};
use symphonia::core::codecs::{self as sc, CodecParameters, CodecType};
use symphonia::core::errors::Error as SymError;

use super::super::{OpenError, malformed, unsupported};

/// Infer a `FileFormat` from the probed Symphonia codec when header detection returned `FileFormat::Other`.
pub(crate) fn format_from_codec(codec: CodecType, detected: FileFormat) -> FileFormat {
    if detected != FileFormat::Other {
        return detected;
    }
    match codec {
        c if c == sc::CODEC_TYPE_FLAC => FileFormat::Flac,
        c if c == sc::CODEC_TYPE_MP3 || c == sc::CODEC_TYPE_MP2 || c == sc::CODEC_TYPE_MP1 => FileFormat::Mp3,
        c if c == sc::CODEC_TYPE_AAC => FileFormat::Aac,
        c if c == sc::CODEC_TYPE_ALAC => FileFormat::Alac,
        c if c == sc::CODEC_TYPE_VORBIS => FileFormat::Ogg,
        _ => FileFormat::Other,
    }
}

/// Map Symphonia `CodecParameters` to a WavCraft `SampleFormat`, treating lossy codecs as `Compressed`.
pub(crate) fn sample_format_of(p: &CodecParameters) -> SampleFormat {
    let c = p.codec;
    if c == sc::CODEC_TYPE_PCM_F32LE || c == sc::CODEC_TYPE_PCM_F32BE {
        return SampleFormat::Float32;
    }
    if c == sc::CODEC_TYPE_PCM_F64LE || c == sc::CODEC_TYPE_PCM_F64BE {
        return SampleFormat::Float64;
    }
    let lossy = [
        sc::CODEC_TYPE_MP1,
        sc::CODEC_TYPE_MP2,
        sc::CODEC_TYPE_MP3,
        sc::CODEC_TYPE_AAC,
        sc::CODEC_TYPE_VORBIS,
        sc::CODEC_TYPE_OPUS,
        sc::CODEC_TYPE_ADPCM_MS,
        sc::CODEC_TYPE_ADPCM_IMA_WAV,
        sc::CODEC_TYPE_ADPCM_IMA_QT,
        sc::CODEC_TYPE_ADPCM_G722,
        sc::CODEC_TYPE_ADPCM_G726,
        sc::CODEC_TYPE_ADPCM_G726LE,
        sc::CODEC_TYPE_PCM_ALAW,
        sc::CODEC_TYPE_PCM_MULAW,
    ];
    match (!lossy.contains(&c), p.bits_per_sample) {
        (true, Some(1..=8)) => SampleFormat::Int8,
        (true, Some(9..=16)) => SampleFormat::Int16,
        (true, Some(17..=24)) => SampleFormat::Int24,
        (true, Some(25..=32)) => SampleFormat::Int32,
        _ => SampleFormat::Compressed,
    }
}

/// Convert a Symphonia error into a descriptive `OpenError`.
pub(crate) fn sym_err(e: SymError) -> OpenError {
    match e {
        SymError::Unsupported(m) => unsupported(m),
        SymError::LimitError(m) => OpenError::Decode(format!("audio too large: {m}")),
        other => malformed(other),
    }
}
