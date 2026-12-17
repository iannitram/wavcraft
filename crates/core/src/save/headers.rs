//! Header writers for WAV/RF64, AIFF/AIFF-C, Sony Wave64, Apple CAF, and Sun/NeXT AU.

use std::io::{self, Write};

use super::{AiffKind, SampleType, invalid};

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

/// The AIFF header up to the first sample; returns the data size. AIFF-C (a `FVER` chunk and a
/// compression type in `COMM`) is written for 32-bit float (`fl32`) and when `kind` asks for it
/// (`NONE`, or `sowt` for little-endian integers). Sizes are 32 bits: a longer file is refused
/// (use WAV, which goes to RF64). `extra` is the bytes of the chunks written after the samples
/// (the `MARK` chunk), counted in the `FORM` size.
pub(super) fn write_aiff_header(
    out: &mut impl Write,
    channels: i16,
    sample_rate: u32,
    ty: SampleType,
    frames: u64,
    kind: AiffKind,
    extra: u64,
) -> io::Result<u64> {
    let bytes = ty.bytes() as u64;
    let data_len = frames.checked_mul(channels as u64).and_then(|s| s.checked_mul(bytes)).ok_or_else(|| invalid("AIFF too long"))?;
    let (comp, name): (Option<&[u8; 4]>, &[u8]) = match (ty, kind) {
        (SampleType::Float32, _) => (Some(b"fl32"), b"32-bit floating point"),
        (_, AiffKind::Aiff) => (None, b""),
        (_, AiffKind::Aifc) => (Some(b"NONE"), b"not compressed"),
        (_, AiffKind::AifcSowt) => (Some(b"sowt"), b""),
    };
    let aifc = comp.is_some();
    let written = 1 + name.len() as u32; // count byte + text, padded to an even length
    let pstring = written + (written & 1);
    let comm_len: u32 = if aifc { 18 + 4 + pstring } else { 18 };
    let ssnd_len = 8 + data_len;
    let form_len = 4 + if aifc { 12 } else { 0 } + (8 + u64::from(comm_len)) + 8 + ssnd_len + (data_len & 1) + extra;
    let form_len = u32::try_from(form_len).map_err(|_| invalid("too long for AIFF (4 GiB limit): save as WAV or FLAC"))?;
    let frames32 = u32::try_from(frames).map_err(|_| invalid("too long for AIFF"))?;
    out.write_all(b"FORM")?;
    out.write_all(&form_len.to_be_bytes())?;
    out.write_all(if aifc { b"AIFC" } else { b"AIFF" })?;
    if aifc {
        out.write_all(b"FVER")?;
        out.write_all(&4u32.to_be_bytes())?;
        out.write_all(&0xA280_5140u32.to_be_bytes())?;
    }
    out.write_all(b"COMM")?;
    out.write_all(&comm_len.to_be_bytes())?;
    out.write_all(&channels.to_be_bytes())?;
    out.write_all(&frames32.to_be_bytes())?;
    out.write_all(&(bytes as i16 * 8).to_be_bytes())?;
    out.write_all(&extended(sample_rate))?;
    if let Some(comp) = comp {
        out.write_all(comp)?;
        out.write_all(&[name.len() as u8])?;
        out.write_all(name)?;
        if written & 1 == 1 {
            out.write_all(&[0])?;
        }
    }
    out.write_all(b"SSND")?;
    out.write_all(&(u32::try_from(ssnd_len).map_err(|_| invalid("too long for AIFF"))?).to_be_bytes())?;
    out.write_all(&[0; 8])?; // data offset and block size
    Ok(data_len)
}

/// A whole number as an 80-bit IEEE 754 extended float (AIFF's sample rate).
fn extended(rate: u32) -> [u8; 10] {
    let mut b = [0u8; 10];
    if rate == 0 {
        return b;
    }
    let lz = u64::from(rate).leading_zeros();
    let exp = 16383 + (63 - lz) as u16;
    b[..2].copy_from_slice(&exp.to_be_bytes());
    b[2..].copy_from_slice(&(u64::from(rate) << lz).to_be_bytes());
    b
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

/// Data size in bytes.
fn data_bytes(channels: u16, ty: SampleType, frames: u64) -> io::Result<u64> {
    frames.checked_mul(u64::from(channels)).and_then(|s| s.checked_mul(ty.bytes() as u64)).ok_or_else(|| invalid("file too long"))
}

/// Sony Wave64 header: the `riff` and `wave` GUIDs, a `fmt ` chunk (16 or 18 bytes of
/// WAVEFORMATEX) and the `data` chunk's header. Chunk sizes are 64-bit and include the chunk's
/// own 24-byte header; chunks are padded to 8 bytes (the padding is not in the size).
pub(super) fn write_w64_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
    let data_len = data_bytes(channels, ty, frames)?;
    let float = ty.is_float();
    let fmt_body: u64 = if float { 18 } else { 16 };
    let fmt_size = 24 + fmt_body;
    let fmt_padded = fmt_size.div_ceil(8) * 8;
    let data_size = 24 + data_len;
    let total = 40 + fmt_padded + data_size.div_ceil(8) * 8;
    out.write_all(&W64_RIFF)?;
    out.write_all(&total.to_le_bytes())?;
    out.write_all(&W64_WAVE)?;
    out.write_all(&W64_FMT)?;
    out.write_all(&fmt_size.to_le_bytes())?;
    let bytes = ty.bytes() as u16;
    let block_align = channels.checked_mul(bytes).ok_or_else(|| invalid("too many channels"))?;
    out.write_all(&(if float { 3u16 } else { 1u16 }).to_le_bytes())?;
    out.write_all(&channels.to_le_bytes())?;
    out.write_all(&sample_rate.to_le_bytes())?;
    let byte_rate = sample_rate.checked_mul(u32::from(block_align)).ok_or_else(|| invalid("sample rate too high"))?;
    out.write_all(&byte_rate.to_le_bytes())?;
    out.write_all(&block_align.to_le_bytes())?;
    out.write_all(&(bytes * 8).to_le_bytes())?;
    if float {
        out.write_all(&0u16.to_le_bytes())?;
    }
    out.write_all(&vec![0u8; (fmt_padded - fmt_size) as usize])?;
    out.write_all(&W64_DATA)?;
    out.write_all(&data_size.to_le_bytes())?;
    Ok(data_len)
}

pub(crate) const W64_RIFF: [u8; 16] = [0x72, 0x69, 0x66, 0x66, 0x2E, 0x91, 0xCF, 0x11, 0xA5, 0xD6, 0x28, 0xDB, 0x04, 0xC1, 0x00, 0x00];
pub(crate) const W64_WAVE: [u8; 16] = [0x77, 0x61, 0x76, 0x65, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];
pub(crate) const W64_FMT: [u8; 16] = [0x66, 0x6D, 0x74, 0x20, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];
pub(crate) const W64_DATA: [u8; 16] = [0x64, 0x61, 0x74, 0x61, 0xF3, 0xAC, 0xD3, 0x11, 0x8C, 0xD1, 0x00, 0xC0, 0x4F, 0x8E, 0xDB, 0x8A];

/// Apple CAF header: `caff`, a `desc` chunk (linear PCM, big-endian, packed) and the `data`
/// chunk's header with its 4-byte edit count. Sizes are signed 64-bit big-endian.
pub(super) fn write_caf_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
    let data_len = data_bytes(channels, ty, frames)?;
    let bytes = ty.bytes() as u32;
    out.write_all(b"caff")?;
    out.write_all(&1u16.to_be_bytes())?;
    out.write_all(&0u16.to_be_bytes())?;
    out.write_all(b"desc")?;
    out.write_all(&32i64.to_be_bytes())?;
    out.write_all(&f64::from(sample_rate).to_be_bytes())?;
    out.write_all(b"lpcm")?;
    // Flags: bit 0 float, bit 1 little-endian (not set: big-endian samples).
    out.write_all(&u32::from(ty.is_float()).to_be_bytes())?;
    out.write_all(&(bytes * u32::from(channels)).to_be_bytes())?;
    out.write_all(&1u32.to_be_bytes())?;
    out.write_all(&u32::from(channels).to_be_bytes())?;
    out.write_all(&(bytes * 8).to_be_bytes())?;
    out.write_all(b"data")?;
    let size = i64::try_from(data_len + 4).map_err(|_| invalid("file too long"))?;
    out.write_all(&size.to_be_bytes())?;
    out.write_all(&0u32.to_be_bytes())?;
    Ok(data_len)
}

/// Sun/NeXT AU header (24 bytes, big-endian). The data size is 32-bit: longer is refused.
pub(super) fn write_au_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
    let data_len = data_bytes(channels, ty, frames)?;
    let size = u32::try_from(data_len).ok().filter(|&n| n != u32::MAX).ok_or_else(|| invalid("too long for an AU file (4 GiB at most)"))?;
    let encoding: u32 = match ty {
        SampleType::Int16 => 3,
        SampleType::Int24 => 4,
        SampleType::Int32 => 5,
        SampleType::Float32 => 6,
        SampleType::Float64 => 7,
    };
    out.write_all(b".snd")?;
    out.write_all(&24u32.to_be_bytes())?;
    out.write_all(&size.to_be_bytes())?;
    out.write_all(&encoding.to_be_bytes())?;
    out.write_all(&sample_rate.to_be_bytes())?;
    out.write_all(&u32::from(channels).to_be_bytes())?;
    Ok(data_len)
}
