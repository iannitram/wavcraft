//! AIFF / AIFF-C chunk parser, 80-bit extended float decoding, and marker reader.

use soundcraft_audio_io::{FileFormat, SampleFormat};

use super::{
    Builder, Job, MAX_SAMPLE_RATE_HZ, OpenError, PcmKind, be_u16, be_u32, check_channel_count, malformed, open_symphonia, small_sample_warning,
    stream_pcm, tag, unsupported,
};
use crate::doc::{ChunkInfo, SourceFormat};
use crate::markers::Markers;
use crate::store::Store;

const MAX_SAMPLE_RATE: f64 = MAX_SAMPLE_RATE_HZ as f64;

/// Return `true` if `b` begins with a `FORM` header carrying an `AIFF` or `AIFC` form type.
pub(crate) fn is_aiff(b: &[u8]) -> bool {
    tag(b, 0).is_some_and(|t| &t == b"FORM") && tag(b, 8).is_some_and(|t| &t == b"AIFF" || &t == b"AIFC")
}

/// An 80-bit IEEE 754 extended float.
pub(crate) fn extended_to_f64(b: &[u8]) -> Option<f64> {
    let se = be_u16(b, 0)?;
    let hi = u64::from(be_u32(b, 2)?);
    let lo = u64::from(be_u32(b, 6)?);
    let mant = (hi << 32) | lo;
    if mant == 0 {
        return Some(0.0);
    }
    let exp = i32::from(se & 0x7FFF);
    if exp == 0x7FFF {
        return None;
    }
    // IEEE 754 80-bit extended uses exponent bias 16383 and an explicit integer bit at bit 63.
    let v = mant as f64 * 2f64.powi(exp - 16383 - 63);
    Some(if se & 0x8000 != 0 { -v } else { v })
}

/// The markers an AIFF file carries (A184): its `MARK` chunk. None if it has none or it is damaged.
pub(super) fn read_aiff_markers(job: &mut Job<'_>, src: &SourceFormat, frames: u64) -> Markers {
    let file_len = job.file_len;
    let Some(c) =
        src.chunks.iter().find(|c| &c.id == b"MARK" && c.size <= (16 << 20) && c.offset.saturating_add(8).saturating_add(c.size) <= file_len)
    else {
        return Markers::new();
    };
    match job.read_at(c.offset + 8, c.size) {
        Ok(body) => Markers::from_aiff_mark(&body, frames),
        Err(_) => Markers::new(),
    }
}

/// Parse an AIFF/AIFF-C file's `COMM` and `SSND` chunks and stream PCM or delegate compressed codecs to Symphonia.
pub(super) fn open_aiff(job: &mut Job<'_>, store: &Store, src: &mut SourceFormat) -> Result<Builder, OpenError> {
    let file_len = job.file_len;
    let first = job.read_at(0, 12)?;
    let is_aifc = tag(&first, 8).is_some_and(|t| &t == b"AIFC");
    src.format = FileFormat::Aiff;
    let mut comm: Option<(i16, u32, i16, f64, [u8; 4])> = None;
    // (start, length, declared body length)
    let mut ssnd: Option<(u64, u64, u64)> = None;
    let mut pos: u64 = 12;
    let mut chunks = 0usize;
    loop {
        let header = job.read_at(pos, 8)?;
        let (Some(id), Some(size32)) = (tag(&header, 0), be_u32(&header, 4)) else { break };
        chunks += 1;
        if chunks > 100_000 {
            break;
        }
        let body = pos + 8;
        let remaining = file_len.saturating_sub(body);
        let declared = u64::from(size32);
        let len = declared.min(remaining);
        src.chunks.push(ChunkInfo { id, offset: pos, size: declared });
        match &id {
            b"COMM" => {
                let c = job.read_at(body, len.min(4096))?;
                let short = || malformed("COMM chunk too short");
                let channels = be_u16(&c, 0).ok_or_else(short)? as i16;
                let frames = be_u32(&c, 2).ok_or_else(short)?;
                let bits = be_u16(&c, 6).ok_or_else(short)? as i16;
                let rate = extended_to_f64(c.get(8..18).ok_or_else(short)?).ok_or_else(|| malformed("invalid sample rate"))?;
                let compression = if is_aifc { tag(&c, 18).ok_or_else(short)? } else { *b"NONE" };
                comm = Some((channels, frames, bits, rate, compression));
            }
            b"SSND" if ssnd.is_none() => {
                let c = job.read_at(body, len.min(4))?;
                let offset = u64::from(be_u32(&c, 0).unwrap_or(0));
                let start = (body + 8).saturating_add(offset).min(file_len);
                let data_len = len.saturating_sub(8).saturating_sub(offset);
                ssnd = Some((start, data_len, declared.saturating_sub(8).saturating_sub(offset)));
            }
            _ => {}
        }
        if declared > remaining {
            break;
        }
        pos = body + declared + (declared & 1);
    }

    let (channels, comm_frames, bits, rate, compression) = comm.ok_or_else(|| malformed("AIFF has no COMM chunk"))?;
    if channels <= 0 {
        return Err(malformed("AIFF declares zero or negative channels"));
    }
    check_channel_count("AIFF", channels as usize)?;
    if !(1.0..=MAX_SAMPLE_RATE).contains(&rate) {
        return Err(malformed(format!("AIFF sample rate {rate} out of range")));
    }
    job.check_expected_rate(rate.round() as u32)?;
    src.sample_rate = rate.round() as u32;
    src.channels = channels as u16;
    let int_kind = |big_endian: bool| -> Result<(PcmKind, SampleFormat), OpenError> {
        if !(1..=32).contains(&bits) {
            return Err(unsupported(format!("AIFF sample size {bits}")));
        }
        let bytes = (bits as usize).div_ceil(8);
        let sf = match bits {
            1..=8 => SampleFormat::Int8,
            9..=16 => SampleFormat::Int16,
            17..=24 => SampleFormat::Int24,
            _ => SampleFormat::Int32,
        };
        Ok((PcmKind::Int { bytes, big_endian, unsigned: false }, sf))
    };
    let (kind, sample_format) = match &compression {
        b"NONE" | b"twos" => int_kind(true)?,
        b"sowt" => int_kind(false)?,
        b"fl32" | b"FL32" => (PcmKind::Float { bytes: 4, big_endian: true }, SampleFormat::Float32),
        b"fl64" | b"FL64" => (PcmKind::Float { bytes: 8, big_endian: true }, SampleFormat::Float64),
        _ => {
            let path = src.path.clone();
            return open_symphonia(&path, Some("aiff"), FileFormat::Aiff, None, job, store, src);
        }
    };
    src.sample_format = sample_format;
    if let PcmKind::Int { .. } = kind {
        src.warnings.extend(small_sample_warning(bits as u16));
    }
    let (start, data_len, declared) = ssnd.unwrap_or((file_len, 0, 0));
    let block = (kind.bytes() * channels as usize).max(1) as u64;
    let frames = u64::from(comm_frames).min(data_len / block);
    if frames < u64::from(comm_frames) {
        src.warnings.push(format!(
            "the file is shorter than its header says: {comm_frames} frames declared, {frames} present{}",
            if declared > data_len { " (the sound data is cut off)" } else { "" }
        ));
    }
    stream_pcm(job, store, start, frames, kind, channels as usize)
}
