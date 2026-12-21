//! WAV and RF64 header writer (`RIFF`/`RF64`, `fmt `, and optional `fact`).

#[cfg(test)]
mod tests;

use std::io::{self, Write};

use crate::save::{SampleType, invalid};

/// Parameters for writing a WAV or RF64 header (`RIFF`/`RF64`, `fmt `, and optional `fact`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct WavHeaderSpec {
    pub channels: u16,
    pub sample_rate: u32,
    pub ty: SampleType,
    pub frames: u64,
    pub extra: u64,
    pub extensible: Option<u32>,
    pub rf64_over: u64,
}

/// The RIFF (or, above `spec.rf64_over`, RF64) header, `fmt ` and (float) `fact`; returns the data
/// size and the file offset the next chunk starts at. `spec.extra` is the bytes of every other chunk
/// (headers and pads included) that follow; the `data` chunk is counted here.
pub(crate) fn write_header(out: &mut impl Write, spec: WavHeaderSpec) -> io::Result<(u64, u64)> {
    let WavHeaderSpec { channels, sample_rate, ty, frames, extra, extensible, rf64_over } = spec;
    let bytes = ty.bytes() as u64;
    let data_len = frames.checked_mul(u64::from(channels)).and_then(|s| s.checked_mul(bytes)).ok_or_else(|| invalid("WAV too long"))?;
    let float = ty.is_float();
    let fmt_len: u32 = if extensible.is_some() {
        40
    } else if float {
        18
    } else {
        16
    };
    let fact = if float { 12 } else { 0 };
    let riff_len = 4 + (8 + u64::from(fmt_len)) + fact + 8 + data_len + (data_len & 1) + extra;
    let rf64 = riff_len > rf64_over;
    let block_align = channels.checked_mul(bytes as u16).ok_or_else(|| invalid("too many channels"))?;
    if rf64 {
        // ds64 (EBU Tech 3306): RIFF size, data size, sample count (frames), table length.
        out.write_all(b"RF64")?;
        out.write_all(&u32::MAX.to_le_bytes())?;
        out.write_all(b"WAVEds64")?;
        out.write_all(&28u32.to_le_bytes())?;
        out.write_all(&(riff_len + 36).to_le_bytes())?;
        out.write_all(&data_len.to_le_bytes())?;
        out.write_all(&frames.to_le_bytes())?;
        out.write_all(&0u32.to_le_bytes())?;
        out.write_all(b"fmt ")?;
    } else {
        out.write_all(b"RIFF")?;
        out.write_all(&(riff_len as u32).to_le_bytes())?;
        out.write_all(b"WAVEfmt ")?;
    }
    out.write_all(&fmt_len.to_le_bytes())?;
    let format_tag: u16 = if float { 3 } else { 1 };
    out.write_all(&(if extensible.is_some() { 0xFFFEu16 } else { format_tag }).to_le_bytes())?;
    out.write_all(&channels.to_le_bytes())?;
    out.write_all(&sample_rate.to_le_bytes())?;
    let byte_rate = sample_rate.checked_mul(u32::from(block_align)).ok_or_else(|| invalid("sample rate too high"))?;
    out.write_all(&byte_rate.to_le_bytes())?;
    out.write_all(&block_align.to_le_bytes())?;
    out.write_all(&(bytes as u16 * 8).to_le_bytes())?;
    if let Some(mask) = extensible {
        // cbSize 22: valid bits, speaker mask, and the sub-format GUID (the format tag, then
        // the fixed tail of the KSDATAFORMAT_SUBTYPE GUIDs).
        out.write_all(&22u16.to_le_bytes())?;
        out.write_all(&(bytes as u16 * 8).to_le_bytes())?;
        out.write_all(&mask.to_le_bytes())?;
        out.write_all(&format_tag.to_le_bytes())?;
        out.write_all(&[0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71])?;
    } else if float {
        out.write_all(&0u16.to_le_bytes())?;
    }
    if float {
        out.write_all(b"fact")?;
        out.write_all(&4u32.to_le_bytes())?;
        out.write_all(&u32::try_from(frames).unwrap_or(u32::MAX).to_le_bytes())?;
    }
    let pos = if rf64 { 12 + 36 } else { 12 } + 8 + u64::from(fmt_len) + fact;
    Ok((data_len, pos))
}
