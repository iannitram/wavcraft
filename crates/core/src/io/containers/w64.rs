//! Sony Wave64 container detection and streamed PCM/float reader.

use super::super::*;
use crate::save::{W64_DATA, W64_FMT, W64_RIFF, W64_WAVE};

pub(in crate::io) fn is_w64(b: &[u8]) -> bool {
    b.get(..16) == Some(&W64_RIFF[..]) && b.get(24..40) == Some(&W64_WAVE[..])
}

/// The PCM layout of a WAV-style `fmt` for the containers that carry one (Wave64).
fn wav_kind(fmt: &Fmt, what: &str) -> Result<(PcmKind, SampleFormat), OpenError> {
    match (fmt.tag, fmt.bits) {
        (WAVE_FORMAT_PCM, bits @ 1..=32) => {
            let bytes = usize::from(bits.div_ceil(8));
            let sf = match fmt.valid_bits.min(bits) {
                0..=8 => SampleFormat::Int8,
                9..=16 => SampleFormat::Int16,
                17..=24 => SampleFormat::Int24,
                _ => SampleFormat::Int32,
            };
            Ok((PcmKind::Int { bytes, big_endian: false, unsigned: bytes == 1 }, sf))
        }
        (WAVE_FORMAT_IEEE_FLOAT, 32) => Ok((PcmKind::Float { bytes: 4, big_endian: false }, SampleFormat::Float32)),
        (WAVE_FORMAT_IEEE_FLOAT, 64) => Ok((PcmKind::Float { bytes: 8, big_endian: false }, SampleFormat::Float64)),
        _ => Err(unsupported(format!("{what} format {} with {} bits per sample (only PCM and float are read)", fmt.tag, fmt.bits))),
    }
}

/// Sony Wave64: 16-byte GUIDs, 64-bit chunk sizes that include the chunk's 24-byte header,
/// chunks padded to 8 bytes.
pub(in crate::io) fn open_w64(job: &mut Job<'_>, store: &Store, src: &mut SourceFormat) -> Result<Builder, OpenError> {
    src.format = FileFormat::Other;
    let file_len = job.file_len;
    let mut pos: u64 = 40;
    let mut fmt: Option<Fmt> = None;
    let mut data: Option<(u64, u64, u64)> = None; // (start, length used, declared)
    for _ in 0..100_000 {
        let h = job.read_at(pos, 24)?;
        let (Some(guid), Some(size)) = (h.get(..16), le_u64(&h, 16)) else { break };
        if size < 24 {
            return Err(malformed("a Wave64 chunk declares a size under its own 24-byte header"));
        }
        let body = pos + 24;
        let declared = size - 24;
        let remaining = file_len.saturating_sub(body);
        if guid == W64_DATA {
            data = Some((body, declared.min(remaining), declared));
            break;
        }
        if declared > remaining {
            break;
        }
        if guid == W64_FMT {
            fmt = Some(parse_fmt(&job.read_at(body, declared.min(64))?)?);
        }
        pos = size.checked_add(7).map(|s| s & !7).and_then(|s| pos.checked_add(s)).ok_or_else(|| malformed("Wave64 chunk size overflows"))?;
    }
    let fmt = fmt.ok_or_else(|| malformed("Wave64 has no fmt chunk before its data"))?;
    let (start, len, declared) = data.ok_or_else(|| malformed("Wave64 has no data chunk"))?;
    if fmt.channels == 0 {
        return Err(malformed("Wave64 declares zero channels"));
    }
    check_rate(fmt.sample_rate, "Wave64")?;
    job.check_expected_rate(fmt.sample_rate)?;
    src.sample_rate = fmt.sample_rate;
    src.channels = fmt.channels;
    let channels = usize::from(fmt.channels);
    let (kind, sample_format) = wav_kind(&fmt, "Wave64")?;
    src.sample_format = sample_format;
    let block = (kind.bytes() * channels) as u64;
    if u64::from(fmt.block_align) != block {
        return Err(malformed(format!("the Wave64 block-align is {} bytes, but {channels} channel(s) take {block} bytes a frame", fmt.block_align)));
    }
    let frames = len / block;
    if declared > len {
        src.warnings.push(format!("the file is shorter than its header says: the data chunk claims {declared} bytes but {len} are there; opened the {frames} whole frames present"));
    }
    stream_pcm(job, store, start, frames, kind, channels)
}
