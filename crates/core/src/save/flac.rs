//! FLAC stream encoding, encoder configuration, and RFC 9639 parameter validation.

use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};

use craft_audio::flac::{Encoder as FlacEncoder, STREAMINFO_OFFSET};

use crate::dither::Ditherer;
use crate::doc::DocState;

use super::FlacEncoderConfig;
use super::api::Hooks;
use super::formats::{Part, SampleType};
use super::pcm::{invalid, stream_samples};
use super::tags;

/// Encode `part` as a FLAC stream into `out`, patching STREAMINFO once finished.
pub(super) fn write_flac_stream(
    out: &mut BufWriter<File>,
    doc: &DocState,
    ty: SampleType,
    part: &Part,
    progress: &mut dyn FnMut(f64),
    hooks: Hooks,
) -> io::Result<()> {
    let frames = part.frames.end - part.frames.start;
    let channels = part.channels.len();
    let bits = if ty == SampleType::Int16 { 16 } else { 24 };
    let ch8 = check_flac_params(channels, doc.sample_rate(), bits, frames)?;
    let cfg = flac_config(doc.sample_rate(), ch8, bits as u8);
    let block_size = usize::from(cfg.block_size);
    let mut enc = FlacEncoder::new(cfg).map_err(|e| invalid(&e.to_string()))?;
    let whole = part.frames.start == 0 && part.frames.end == doc.len_frames() && part.channels.iter().copied().eq(0..doc.channel_count());
    let kept = if whole && hooks.metadata { tags::flac_blocks(doc) } else { None };
    write_metadata(out, &enc.header(&[]), kept)?;
    let mut dithers: Vec<Ditherer> = (0..channels).map(|ch| Ditherer::new(&hooks.dither.unwrap_or(doc.source().dither), ch)).collect();
    let mut planar = vec![Vec::with_capacity(block_size); channels];
    stream_samples(doc, part, progress, hooks, |bufs, n| {
        for start in (0..n).step_by(block_size) {
            let end = (start + block_size).min(n);
            for ((b, d), p) in bufs.iter().zip(dithers.iter_mut()).zip(planar.iter_mut()) {
                p.clear();
                p.extend(b[start..end].iter().map(|&x| d.quantize(x, bits)));
            }
            let refs: Vec<&[i32]> = planar.iter().map(Vec::as_slice).collect();
            let bytes = enc.encode(&refs).map_err(|e| invalid(&e.to_string()))?;
            out.write_all(&bytes)?;
        }
        Ok(())
    })?;
    out.write_all(&enc.finish())?;
    out.flush()?;
    out.seek(SeekFrom::Start(STREAMINFO_OFFSET))?;
    out.write_all(&enc.streaminfo())?;
    Ok(())
}

/// The length of `fLaC` and the STREAMINFO block, which `header` starts with.
const STREAMINFO_END: usize = 42;

/// Write the encoder's `header`, then the source's comment and picture blocks. The encoder's own
/// (empty) comment block, which ends its header, goes in only when the source has none.
fn write_metadata(out: &mut BufWriter<File>, header: &[u8], kept: Option<tags::Kept>) -> io::Result<()> {
    let Some(mut kept) = kept else { return out.write_all(header) };
    let Some((stream_info, own_comments)) = header.split_at_checked(STREAMINFO_END) else { return Err(invalid("the FLAC header is too short")) };
    out.write_all(stream_info)?;
    if !kept.has(tags::FLAC_COMMENTS)
        && let Some((kind, body)) = own_comments.split_first()
    {
        // No longer the last block.
        out.write_all(&[kind & 0x7f])?;
        out.write_all(body)?;
    }
    kept.copy_to(out)
}

pub(super) fn flac_config(sample_rate: u32, channels: u8, bits: u8) -> FlacEncoderConfig {
    let mut cfg = FlacEncoderConfig::new(sample_rate, channels, bits);
    // Level 0 skips LPC and stereo search (~3x faster than default level 5, closest to the old encoder).
    cfg.level = 0;
    cfg
}

/// Validates FLAC stream parameters against RFC 9639 / decoder limits before encoding.
pub(super) fn check_flac_params(channels: usize, sample_rate: u32, bits: u32, frames: u64) -> io::Result<u8> {
    if channels == 0 || channels > 8 {
        return Err(invalid(&format!("FLAC supports 1 to 8 channels, not {channels}")));
    }
    if sample_rate == 0 || sample_rate > 655_350 {
        return Err(invalid(&format!("FLAC cannot store a sample rate of {sample_rate} Hz")));
    }
    if !matches!(bits, 16 | 24) {
        return Err(invalid("FLAC is written as 16 or 24 bit"));
    }
    if frames >= 1u64 << 36 {
        return Err(invalid("too many frames for FLAC"));
    }
    Ok(channels as u8)
}
