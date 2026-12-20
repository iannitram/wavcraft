//! Sun/NeXT AU container detection and streamed linear PCM/float reader.

use super::super::*;

pub(in crate::io) fn is_au(b: &[u8]) -> bool {
    tag(b, 0).is_some_and(|t| &t == b".snd")
}

/// Sun/NeXT AU with linear PCM (8, 16, 24, 32 bit) or float (32, 64 bit), big-endian.
pub(in crate::io) fn open_au(job: &mut Job<'_>, store: &Store, src: &mut SourceFormat) -> Result<Builder, OpenError> {
    src.format = FileFormat::Other;
    let file_len = job.file_len;
    let h = job.read_at(0, 24)?;
    let (Some(offset), Some(size), Some(enc), Some(rate), Some(ch)) = (be_u32(&h, 4), be_u32(&h, 8), be_u32(&h, 12), be_u32(&h, 16), be_u32(&h, 20))
    else {
        return Err(malformed("AU header too short"));
    };
    check_rate(rate, "AU")?;
    job.check_expected_rate(rate)?;
    let channels = u16::try_from(ch).ok().filter(|&c| c > 0).ok_or_else(|| malformed("AU declares no channels or too many"))?;
    let (kind, sample_format) = match enc {
        2 => (PcmKind::Int { bytes: 1, big_endian: true, unsigned: false }, SampleFormat::Int8),
        3 => (PcmKind::Int { bytes: 2, big_endian: true, unsigned: false }, SampleFormat::Int16),
        4 => (PcmKind::Int { bytes: 3, big_endian: true, unsigned: false }, SampleFormat::Int24),
        5 => (PcmKind::Int { bytes: 4, big_endian: true, unsigned: false }, SampleFormat::Int32),
        6 => (PcmKind::Float { bytes: 4, big_endian: true }, SampleFormat::Float32),
        7 => (PcmKind::Float { bytes: 8, big_endian: true }, SampleFormat::Float64),
        other => return Err(unsupported(format!("AU encoding {other} (only linear PCM and float are read)"))),
    };
    let start = u64::from(offset);
    if offset < 24 || start > file_len {
        return Err(malformed(format!("AU declares its data at byte {offset}, outside the file")));
    }
    let remaining = file_len - start;
    let len = if size == u32::MAX { remaining } else { u64::from(size).min(remaining) };
    let block = (kind.bytes() * usize::from(channels)) as u64;
    let frames = len / block;
    if size != u32::MAX && u64::from(size) > remaining {
        src.warnings.push(format!("the file is shorter than its header says: {size} bytes of data claimed but {remaining} are there; opened the {frames} whole frames present"));
    }
    src.sample_rate = rate;
    src.channels = channels;
    src.sample_format = sample_format;
    stream_pcm(job, store, start, frames, kind, usize::from(channels))
}
