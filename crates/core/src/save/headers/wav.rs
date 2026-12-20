//! WAV and RF64 header writer (`RIFF`/`RF64`, `fmt `, and optional `fact`).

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_pcm16_writes_riff_fmt_and_returns_offsets() {
        let mut buf = Vec::new();
        let spec = WavHeaderSpec {
            channels: 2,
            sample_rate: 48_000,
            ty: SampleType::Int16,
            frames: 100,
            extra: 0,
            extensible: None,
            rf64_over: u32::MAX as u64,
        };
        let (data_len, pos) = write_header(&mut buf, spec).unwrap();
        assert_eq!(data_len, 400);
        assert_eq!(pos, 36);
        assert_eq!(buf.len(), 36);
        assert_eq!(&buf[0..4], b"RIFF");
        assert_eq!(&buf[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(buf[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(buf[20..22].try_into().unwrap()), 1);
        assert_eq!(u16::from_le_bytes(buf[22..24].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(buf[24..28].try_into().unwrap()), 48_000);
        assert_eq!(u32::from_le_bytes(buf[28..32].try_into().unwrap()), 192_000);
        assert_eq!(u16::from_le_bytes(buf[32..34].try_into().unwrap()), 4);
        assert_eq!(u16::from_le_bytes(buf[34..36].try_into().unwrap()), 16);
    }

    #[test]
    fn wav_float32_writes_extended_fmt_and_fact() {
        let mut buf = Vec::new();
        let spec = WavHeaderSpec {
            channels: 1,
            sample_rate: 44_100,
            ty: SampleType::Float32,
            frames: 50,
            extra: 0,
            extensible: None,
            rf64_over: u32::MAX as u64,
        };
        let (data_len, pos) = write_header(&mut buf, spec).unwrap();
        assert_eq!(data_len, 200);
        assert_eq!(pos, 50);
        assert_eq!(buf.len(), 50);
        assert_eq!(u32::from_le_bytes(buf[16..20].try_into().unwrap()), 18);
        assert_eq!(u16::from_le_bytes(buf[20..22].try_into().unwrap()), 3);
        assert_eq!(u16::from_le_bytes(buf[36..38].try_into().unwrap()), 0);
        assert_eq!(&buf[38..42], b"fact");
        assert_eq!(u32::from_le_bytes(buf[42..46].try_into().unwrap()), 4);
        assert_eq!(u32::from_le_bytes(buf[46..50].try_into().unwrap()), 50);
    }

    #[test]
    fn wav_extensible_writes_40_byte_fmt_with_mask() {
        let mut buf = Vec::new();
        let spec = WavHeaderSpec {
            channels: 6,
            sample_rate: 48_000,
            ty: SampleType::Int24,
            frames: 10,
            extra: 0,
            extensible: Some(0x3F),
            rf64_over: u32::MAX as u64,
        };
        let (data_len, pos) = write_header(&mut buf, spec).unwrap();
        assert_eq!(data_len, 180);
        assert_eq!(pos, 60);
        assert_eq!(buf.len(), 60);
        assert_eq!(u32::from_le_bytes(buf[16..20].try_into().unwrap()), 40);
        assert_eq!(u16::from_le_bytes(buf[20..22].try_into().unwrap()), 0xFFFE);
        assert_eq!(u16::from_le_bytes(buf[36..38].try_into().unwrap()), 22);
        assert_eq!(u16::from_le_bytes(buf[38..40].try_into().unwrap()), 24);
        assert_eq!(u32::from_le_bytes(buf[40..44].try_into().unwrap()), 0x3F);
        assert_eq!(u16::from_le_bytes(buf[44..46].try_into().unwrap()), 1);
    }

    #[test]
    fn wav_rf64_triggers_above_threshold() {
        let mut buf = Vec::new();
        let spec = WavHeaderSpec { channels: 2, sample_rate: 48_000, ty: SampleType::Int16, frames: 100, extra: 0, extensible: None, rf64_over: 100 };
        let (data_len, pos) = write_header(&mut buf, spec).unwrap();
        assert_eq!(data_len, 400);
        assert_eq!(pos, 72);
        assert_eq!(buf.len(), 72);
        assert_eq!(&buf[0..4], b"RF64");
        assert_eq!(u32::from_le_bytes(buf[4..8].try_into().unwrap()), u32::MAX);
        assert_eq!(&buf[8..16], b"WAVEds64");
        assert_eq!(u32::from_le_bytes(buf[16..20].try_into().unwrap()), 28);
        assert_eq!(u64::from_le_bytes(buf[28..36].try_into().unwrap()), 400);
        assert_eq!(u64::from_le_bytes(buf[36..44].try_into().unwrap()), 100);
        assert_eq!(&buf[48..52], b"fmt ");
    }

    #[test]
    fn wav_rejects_overflowing_length_and_sample_rate() {
        let mut buf = Vec::new();
        let too_long = WavHeaderSpec {
            channels: 2,
            sample_rate: 48_000,
            ty: SampleType::Int16,
            frames: u64::MAX,
            extra: 0,
            extensible: None,
            rf64_over: u32::MAX as u64,
        };
        assert_eq!(write_header(&mut buf, too_long).unwrap_err().kind(), io::ErrorKind::InvalidInput);

        let too_fast = WavHeaderSpec {
            channels: 4,
            sample_rate: u32::MAX,
            ty: SampleType::Int16,
            frames: 1,
            extra: 0,
            extensible: None,
            rf64_over: u32::MAX as u64,
        };
        assert_eq!(write_header(&mut buf, too_fast).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }
}
