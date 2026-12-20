//! Apple CAF container detection and streamed linear PCM/float reader.

use super::super::*;

pub(in crate::io) fn is_caf(b: &[u8]) -> bool {
    tag(b, 0).is_some_and(|t| &t == b"caff") && be_u16(b, 4) == Some(1)
}

/// Apple CAF with linear PCM or float audio (any other codec is handed to symphonia).
pub(in crate::io) fn open_caf(job: &mut Job<'_>, store: &Store, src: &mut SourceFormat) -> Result<Builder, OpenError> {
    src.format = FileFormat::Caf;
    let file_len = job.file_len;
    let mut pos: u64 = 8;
    let mut desc: Option<(f64, u32, u32, u32, u32)> = None; // rate, flags, bytes/packet, channels, bits
    let mut data: Option<(u64, u64)> = None;
    for _ in 0..100_000 {
        let h = job.read_at(pos, 12)?;
        let (Some(id), Some(size)) = (tag(&h, 0), h.get(4..12).and_then(|b| <[u8; 8]>::try_from(b).ok()).map(i64::from_be_bytes)) else { break };
        let body = pos + 12;
        let remaining = file_len.saturating_sub(body);
        // A size of -1 on `data` means "to the end of the file".
        let declared = if size < 0 { remaining } else { size as u64 };
        match &id {
            b"desc" => {
                let d = job.read_at(body, 32)?;
                let (Some(rate), Some(fid), Some(flags), Some(bpp), Some(fpp), Some(ch), Some(bits)) = (
                    d.get(..8).and_then(|b| <[u8; 8]>::try_from(b).ok()).map(f64::from_be_bytes),
                    tag(&d, 8),
                    be_u32(&d, 12),
                    be_u32(&d, 16),
                    be_u32(&d, 20),
                    be_u32(&d, 24),
                    be_u32(&d, 28),
                ) else {
                    return Err(malformed("CAF desc chunk too short"));
                };
                if &fid != b"lpcm" {
                    let path = src.path.clone();
                    return open_symphonia(&path, Some("caf"), FileFormat::Caf, None, job, store, src);
                }
                if fpp != 1 {
                    return Err(unsupported("CAF linear PCM with more than one frame in a packet"));
                }
                desc = Some((rate, flags, bpp, ch, bits));
            }
            b"data" => {
                if declared < 4 {
                    return Err(malformed("CAF data chunk too short"));
                }
                data = Some((body + 4, declared.min(remaining).saturating_sub(4)));
                break;
            }
            _ => {}
        }
        if declared > remaining {
            break;
        }
        pos = body + declared;
    }
    let (rate, flags, bpp, ch, bits) = desc.ok_or_else(|| malformed("CAF has no desc chunk before its data"))?;
    let (start, len) = data.ok_or_else(|| malformed("CAF has no data chunk"))?;
    if !(rate.is_finite() && rate >= 1.0 && rate <= f64::from(MAX_SAMPLE_RATE_HZ)) {
        return Err(malformed(format!("CAF declares a sample rate of {rate} Hz")));
    }
    let sample_rate = rate.round() as u32;
    check_rate(sample_rate, "CAF")?;
    job.check_expected_rate(sample_rate)?;
    let channels = u16::try_from(ch).ok().filter(|&c| c > 0).ok_or_else(|| malformed("CAF declares no channels or too many"))?;
    let little = flags & 2 != 0;
    let (kind, sample_format) = match (flags & 1 != 0, bits) {
        (false, 8) => (PcmKind::Int { bytes: 1, big_endian: !little, unsigned: false }, SampleFormat::Int8),
        (false, 16) => (PcmKind::Int { bytes: 2, big_endian: !little, unsigned: false }, SampleFormat::Int16),
        (false, 24) => (PcmKind::Int { bytes: 3, big_endian: !little, unsigned: false }, SampleFormat::Int24),
        (false, 32) => (PcmKind::Int { bytes: 4, big_endian: !little, unsigned: false }, SampleFormat::Int32),
        (true, 32) => (PcmKind::Float { bytes: 4, big_endian: !little }, SampleFormat::Float32),
        (true, 64) => (PcmKind::Float { bytes: 8, big_endian: !little }, SampleFormat::Float64),
        _ => return Err(unsupported(format!("CAF linear PCM with {bits} bits per sample"))),
    };
    let block = (kind.bytes() * usize::from(channels)) as u64;
    if u64::from(bpp) != block {
        return Err(unsupported(format!("CAF packed frames of {bpp} bytes where {block} are expected (padded samples)")));
    }
    src.sample_rate = sample_rate;
    src.channels = channels;
    src.sample_format = sample_format;
    stream_pcm(job, store, start, len / block, kind, usize::from(channels))
}
