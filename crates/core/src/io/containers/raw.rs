//! Headerless raw PCM/float import types and streamed reader ([`RawSpec`], [`RawEncoding`]).

use super::super::*;

/// The most channels a raw import accepts.
pub const RAW_MAX_CHANNELS: u16 = 32;
/// The highest rate a raw import accepts (Hz); the person says what the data is.
pub const RAW_MAX_RATE_HZ: u32 = 10_000_000;

/// How the samples of a headerless file are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawEncoding {
    U8,
    S8,
    S16,
    S24,
    S32,
    F32,
    F64,
}

/// What a headerless file holds, as the person gives it (File > Import > Raw Data).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawSpec {
    pub sample_rate: u32,
    pub channels: u16,
    pub encoding: RawEncoding,
    pub big_endian: bool,
    /// Bytes to skip at the start of the file.
    pub offset: u64,
}

impl RawEncoding {
    /// Parse "u8", "s8", "s16", "s24", "s32", "f32", "f64", each optionally followed by `le` or
    /// `be` ("s16le"). Returns the encoding and the byte order when the text names one.
    pub fn parse(text: &str) -> Option<(RawEncoding, Option<bool>)> {
        let t = text.trim().to_ascii_lowercase();
        let (base, order) = if let Some(b) = t.strip_suffix("le") {
            (b, Some(false))
        } else if let Some(b) = t.strip_suffix("be") {
            (b, Some(true))
        } else {
            (t.as_str(), None)
        };
        let enc = match base {
            "u8" => RawEncoding::U8,
            "s8" => RawEncoding::S8,
            "s16" => RawEncoding::S16,
            "s24" => RawEncoding::S24,
            "s32" => RawEncoding::S32,
            "f32" => RawEncoding::F32,
            "f64" => RawEncoding::F64,
            _ => return None,
        };
        Some((enc, order))
    }

    fn kind(self, big_endian: bool) -> (PcmKind, SampleFormat) {
        match self {
            RawEncoding::U8 => (PcmKind::Int { bytes: 1, big_endian, unsigned: true }, SampleFormat::Int8),
            RawEncoding::S8 => (PcmKind::Int { bytes: 1, big_endian, unsigned: false }, SampleFormat::Int8),
            RawEncoding::S16 => (PcmKind::Int { bytes: 2, big_endian, unsigned: false }, SampleFormat::Int16),
            RawEncoding::S24 => (PcmKind::Int { bytes: 3, big_endian, unsigned: false }, SampleFormat::Int24),
            RawEncoding::S32 => (PcmKind::Int { bytes: 4, big_endian, unsigned: false }, SampleFormat::Int32),
            RawEncoding::F32 => (PcmKind::Float { bytes: 4, big_endian }, SampleFormat::Float32),
            RawEncoding::F64 => (PcmKind::Float { bytes: 8, big_endian }, SampleFormat::Float64),
        }
    }
}

/// Headerless data as `spec` describes it, streamed in from `spec.offset`.
pub(in crate::io) fn open_raw(job: &mut Job<'_>, store: &Store, src: &mut SourceFormat, spec: &RawSpec) -> Result<Builder, OpenError> {
    if spec.sample_rate == 0 || spec.sample_rate > RAW_MAX_RATE_HZ {
        return Err(malformed(format!("a raw import takes a sample rate from 1 Hz to {RAW_MAX_RATE_HZ} Hz, not {}", spec.sample_rate)));
    }
    if spec.channels == 0 || spec.channels > RAW_MAX_CHANNELS {
        return Err(malformed(format!("a raw import takes 1 to {RAW_MAX_CHANNELS} channels, not {}", spec.channels)));
    }
    let (kind, sample_format) = spec.encoding.kind(spec.big_endian);
    if spec.offset > job.file_len {
        return Err(malformed(format!("the start offset {} is past the end of the file ({} bytes)", spec.offset, job.file_len)));
    }
    let block = (kind.bytes() * usize::from(spec.channels)) as u64;
    let avail = job.file_len - spec.offset;
    let frames = avail / block;
    if frames == 0 {
        return Err(OpenError::Empty);
    }
    if !avail.is_multiple_of(block) {
        src.warnings.push(format!("{} trailing byte(s) do not make a whole frame and were ignored", avail % block));
    }
    src.format = FileFormat::Other;
    src.sample_rate = spec.sample_rate;
    src.channels = spec.channels;
    src.sample_format = sample_format;
    stream_pcm(job, store, spec.offset, frames, kind, usize::from(spec.channels))
}
