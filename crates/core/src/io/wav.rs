//! WAV / BWF / RF64 chunk parser, header helpers, and marker reader.

use soundcraft_audio_io::{BwfInfo, FileFormat, SampleFormat};

use super::{
    Builder, Job, OpenError, PcmKind, check_channel_count, check_rate, malformed, open_symphonia, small_sample_warning, stream_pcm, unsupported,
};
use crate::doc::{ChunkInfo, SourceFormat};
use crate::markers::Markers;
use crate::store::Store;

pub(crate) const WAVE_FORMAT_PCM: u16 = 1;
pub(crate) const WAVE_FORMAT_IEEE_FLOAT: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

/// Read a 4-byte ASCII chunk identifier (FourCC) starting at `pos`, or `None` if out of bounds.
pub(crate) fn tag(b: &[u8], pos: usize) -> Option<[u8; 4]> {
    b.get(pos..pos.checked_add(4)?)?.try_into().ok()
}

/// Read a little-endian `u16` at byte offset `pos`, or `None` if out of bounds.
fn le_u16(b: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(pos..pos.checked_add(2)?)?.try_into().ok()?))
}

/// Read a little-endian `u32` at byte offset `pos`, or `None` if out of bounds.
pub(crate) fn le_u32(b: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(pos..pos.checked_add(4)?)?.try_into().ok()?))
}

/// Read a little-endian `u64` at byte offset `pos`, or `None` if out of bounds.
pub(crate) fn le_u64(b: &[u8], pos: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(pos..pos.checked_add(8)?)?.try_into().ok()?))
}

/// Read a big-endian `u16` at byte offset `pos`, or `None` if out of bounds.
pub(crate) fn be_u16(b: &[u8], pos: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(pos..pos.checked_add(2)?)?.try_into().ok()?))
}

/// Read a big-endian `u32` at byte offset `pos`, or `None` if out of bounds.
pub(crate) fn be_u32(b: &[u8], pos: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(pos..pos.checked_add(4)?)?.try_into().ok()?))
}

/// Return `true` if `b` begins with a RIFF, RF64, or BW64 header carrying a `WAVE` form type.
pub(crate) fn is_wav(b: &[u8]) -> bool {
    matches!(tag(b, 0), Some(t) if &t == b"RIFF" || &t == b"RF64" || &t == b"BW64") && tag(b, 8).is_some_and(|t| &t == b"WAVE")
}

pub(crate) struct Fmt {
    pub(crate) tag: u16,
    pub(crate) channels: u16,
    pub(crate) sample_rate: u32,
    pub(crate) bits: u16,
    pub(crate) valid_bits: u16,
    /// `dwChannelMask` of a `WAVE_FORMAT_EXTENSIBLE` header (0 or absent: unlabelled).
    pub(crate) channel_mask: u32,
    /// Bytes a frame takes, as the header says (checked against the format before use).
    pub(crate) block_align: u16,
}

/// Parse a WAV `fmt ` chunk body, unwrapping `WAVE_FORMAT_EXTENSIBLE` sub-format and channel mask fields.
pub(crate) fn parse_fmt(c: &[u8]) -> Result<Fmt, OpenError> {
    let short = || malformed("fmt chunk too short");
    let mut fmt = Fmt {
        tag: le_u16(c, 0).ok_or_else(short)?,
        channels: le_u16(c, 2).ok_or_else(short)?,
        sample_rate: le_u32(c, 4).ok_or_else(short)?,
        bits: le_u16(c, 14).unwrap_or(0),
        valid_bits: 0,
        channel_mask: 0,
        block_align: le_u16(c, 12).ok_or_else(short)?,
    };
    fmt.valid_bits = fmt.bits;
    if fmt.tag == WAVE_FORMAT_EXTENSIBLE {
        match (le_u16(c, 18), le_u16(c, 24)) {
            (Some(valid), Some(sub)) => {
                if valid != 0 {
                    fmt.valid_bits = valid;
                }
                fmt.tag = sub;
                fmt.channel_mask = le_u32(c, 20).unwrap_or(0);
            }
            _ => return Err(malformed("WAVE_FORMAT_EXTENSIBLE fmt chunk too short")),
        }
    }
    Ok(fmt)
}

/// Decode a NUL-terminated or space-padded fixed-width UTF-8/ASCII metadata field.
pub(crate) fn fixed_str(b: &[u8]) -> String {
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(b.get(..end).unwrap_or_default()).trim_end().to_string()
}

/// Parse a Broadcast Wave Format `bext` chunk (at least 346 bytes) into `BwfInfo`.
fn parse_bext(c: &[u8]) -> Option<BwfInfo> {
    if c.len() < 346 {
        return None;
    }
    let lo = u64::from(le_u32(c, 338)?);
    let hi = u64::from(le_u32(c, 342)?);
    Some(BwfInfo {
        description: fixed_str(c.get(0..256)?),
        originator: fixed_str(c.get(256..288)?),
        originator_reference: fixed_str(c.get(288..320)?),
        origination_date: fixed_str(c.get(320..330)?),
        origination_time: fixed_str(c.get(330..338)?),
        time_reference: (hi << 32) | lo,
    })
}

/// The markers a WAV file carries (A183): its `cue ` chunk and `LIST`/`adtl` chunks. A file
/// without them, or with damaged ones, gives none; the audio opens either way.
pub(super) fn read_wav_markers(job: &mut Job<'_>, src: &SourceFormat, frames: u64) -> Markers {
    const MAX_CHUNK: u64 = 16 << 20;
    let file_len = job.file_len;
    let fits = |c: &&ChunkInfo| c.size <= MAX_CHUNK && c.offset.saturating_add(8).saturating_add(c.size) <= file_len;
    let wanted: Vec<(ChunkInfo, bool)> =
        src.chunks.iter().filter(|c| &c.id == b"cue " || &c.id == b"LIST").filter(fits).map(|c| (c.clone(), &c.id == b"cue ")).collect();
    let mut cue = Vec::new();
    let mut lists = Vec::new();
    for (c, is_cue) in wanted {
        let Ok(body) = job.read_at(c.offset + 8, c.size) else { continue };
        if is_cue && cue.is_empty() {
            cue = body;
        } else if !is_cue {
            lists.push(body);
        }
    }
    let lists: Vec<&[u8]> = lists.iter().map(Vec::as_slice).collect();
    Markers::from_wav_chunks(&cue, &lists, frames)
}

/// Parse a WAV/RF64/BW64 file's chunks, populate `SourceFormat` metadata, and stream PCM or delegate to Symphonia.
pub(super) fn open_wav(job: &mut Job<'_>, store: &Store, src: &mut SourceFormat) -> Result<Builder, OpenError> {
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
