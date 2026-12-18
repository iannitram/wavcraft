//! WAV / BWF / RF64 chunk walker and audio stream opener.

use soundcraft_audio_io::{FileFormat, SampleFormat};

use super::bytes::{le_u32, le_u64, tag};
use super::header::{Fmt, WAVE_FORMAT_IEEE_FLOAT, WAVE_FORMAT_PCM, parse_bext, parse_fmt};
use crate::doc::{ChunkInfo, SourceFormat};
use crate::io::{
    Builder, Job, OpenError, PcmKind, check_channel_count, check_rate, malformed, open_symphonia, small_sample_warning, stream_pcm, unsupported,
};
use crate::store::Store;

/// Parse a WAV/RF64/BW64 file's chunks, populate `SourceFormat` metadata, and stream PCM or delegate to Symphonia.
pub(in crate::io) fn open_wav(job: &mut Job<'_>, store: &Store, src: &mut SourceFormat) -> Result<Builder, OpenError> {
    let file_len = job.file_len;
    let first = job.read_at(0, 12)?;
    let is_rf64 = tag(&first, 0).is_some_and(|t| &t != b"RIFF");
    src.format = FileFormat::Wav;
    src.rf64 = is_rf64;
    let mut ds64_data: Option<u64> = None;
    let mut fmt: Option<Fmt> = None;
    // (start, length used, length declared, size field was 0)
    let mut data: Option<(u64, u64, u64, bool)> = None;
    let mut pos: u64 = 12;
    let mut chunks = 0usize;
    loop {
        let header = job.read_at(pos, 8)?;
        let (Some(id), Some(size32)) = (tag(&header, 0), le_u32(&header, 4)) else { break };
        chunks += 1;
        if chunks > 100_000 {
            break;
        }
        let body = pos + 8;
        let remaining = file_len.saturating_sub(body);
        let mut size = u64::from(size32);
        if &id == b"data" && is_rf64 && size32 == u32::MAX {
            size = ds64_data.unwrap_or(remaining);
        }
        let declared = size;
        src.chunks.push(ChunkInfo { id, offset: pos, size: declared });
        if &id == b"data" {
            let zero = size32 == 0 && !is_rf64;
            let len = if zero { remaining } else { declared.min(remaining) };
            if data.is_none() {
                data = Some((body, len, declared, zero));
            }
            if declared > remaining {
                break;
            }
        } else {
            if declared > remaining {
                break;
            }
            match &id {
                b"fmt " => fmt = Some(parse_fmt(&job.read_at(body, declared)?)?),
                b"bext" if declared <= crate::meta::MAX_META_BYTES => {
                    let raw = job.read_at(body, declared)?;
                    src.bwf = parse_bext(&raw);
                    src.meta.bext = crate::meta::Bext::parse(&raw);
                }
                b"_PMX" if src.meta.xmp.is_none() && src.meta.xmp_problem.is_none() => {
                    let read = if declared <= crate::xmp::MAX_XMP_BYTES {
                        crate::xmp::Xmp::parse(&job.read_at(body, declared)?)
                    } else {
                        Err("the packet is larger than 4 MiB".to_string())
                    };
                    match read {
                        Ok(x) => src.meta.xmp = Some(x),
                        Err(e) => {
                            src.warnings.push(format!("the XMP packet could not be read ({e}); it is kept as it is"));
                            src.meta.xmp_problem = Some(e);
                        }
                    }
                }
                b"LIST" if declared <= crate::meta::MAX_META_BYTES && src.meta.info.0.is_empty() => {
                    if let Some(tags) = crate::meta::InfoTags::parse(&job.read_at(body, declared)?) {
                        src.meta.info = tags;
                    }
                }
                b"iXML" if declared <= crate::meta::MAX_META_BYTES => src.meta.ixml = Some(job.read_at(body, declared)?),
                b"ds64" => ds64_data = le_u64(&job.read_at(body, declared.min(64))?, 8),
                _ => {}
            }
        }
        // RIFF chunks are word-aligned (2-byte boundary), so odd-sized chunks carry a 1-byte pad.
        pos = body + declared + (declared & 1);
    }

    let fmt = fmt.ok_or_else(|| malformed("WAV has no fmt chunk"))?;
    if fmt.channels == 0 {
        return Err(malformed("WAV declares zero channels"));
    }
    check_rate(fmt.sample_rate, "WAV")?;
    job.check_expected_rate(fmt.sample_rate)?;
    src.sample_rate = fmt.sample_rate;
    src.channels = fmt.channels;
    let channels = usize::from(fmt.channels);
    src.meta.chnames = crate::meta::mask_names(fmt.channel_mask, channels);
    if let Some(x) = &src.meta.ixml {
        for (slot, n) in src.meta.chnames.iter_mut().zip(crate::meta::ixml_names(x, channels)) {
            if !n.is_empty() {
                *slot = n;
            }
        }
    }
    check_channel_count("WAV", channels)?;
    if fmt.channel_mask != 0 {
        if crate::channels::usable_mask(Some(fmt.channel_mask), channels).is_some() {
            src.channel_mask = Some(fmt.channel_mask);
        } else {
            src.warnings.push(format!(
                "the channel mask {:#x} names {} speakers but the file has {channels} channels: the channels are numbered 1 to {channels}",
                fmt.channel_mask,
                fmt.channel_mask.count_ones()
            ));
        }
    }
    let (kind, sample_format) = match (fmt.tag, fmt.bits) {
        (WAVE_FORMAT_PCM, bits @ 1..=32) => {
            let bytes = usize::from(bits.div_ceil(8));
            let sf = match fmt.valid_bits.min(bits) {
                0..=8 => SampleFormat::Int8,
                9..=16 => SampleFormat::Int16,
                17..=24 => SampleFormat::Int24,
                _ => SampleFormat::Int32,
            };
            (PcmKind::Int { bytes, big_endian: false, unsigned: bytes == 1 }, sf)
        }
        (WAVE_FORMAT_IEEE_FLOAT, 32) => (PcmKind::Float { bytes: 4, big_endian: false }, SampleFormat::Float32),
        (WAVE_FORMAT_IEEE_FLOAT, 64) => (PcmKind::Float { bytes: 8, big_endian: false }, SampleFormat::Float64),
        (WAVE_FORMAT_PCM | WAVE_FORMAT_IEEE_FLOAT, bits) => {
            return Err(unsupported(format!("WAV format {} with {bits} bits per sample", fmt.tag)));
        }
        _ => {
            // ADPCM, A-law, µ-law…: symphonia decodes these, as audio-io hands them over.
            let bwf = src.bwf.take();
            let path = src.path.clone();
            return open_symphonia(&path, Some("wav"), FileFormat::Wav, Some(bwf), job, store, src);
        }
    };
    src.sample_format = sample_format;
    // Only for the PCM and float layouts read here: other codecs (ADPCM…) use block-align for
    // their own packets and went to symphonia above.
    let block = (kind.bytes() * channels) as u64;
    if u64::from(fmt.block_align) != block {
        return Err(malformed(format!(
            "the WAV header's block-align is {} bytes, but {channels} channel(s) of {}-byte samples take {block} bytes a frame",
            fmt.block_align,
            kind.bytes()
        )));
    }
    if let PcmKind::Int { .. } = kind {
        src.warnings.extend(small_sample_warning(fmt.bits));
    }
    let (start, len, declared, zero) = data.ok_or_else(|| malformed("WAV has no data chunk"))?;
    let frames = len / block;
    if zero {
        src.warnings.push(format!("the data chunk's size is 0 (an unfinished recording?): opened the {frames} frames the file holds"));
    } else if declared > len {
        src.warnings.push(format!(
            "the file is shorter than its header says: the data chunk claims {declared} bytes but {len} are there; opened the {frames} whole frames present"
        ));
    }
    stream_pcm(job, store, start, frames, kind, channels)
}
