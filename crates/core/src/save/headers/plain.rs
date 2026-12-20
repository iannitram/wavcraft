//! Header writers for plain PCM containers: Sony Wave64, Apple CAF, and Sun/NeXT AU.

use std::io::{self, Write};

use crate::save::{SampleType, invalid};

/// Data size in bytes.
fn data_bytes(channels: u16, ty: SampleType, frames: u64) -> io::Result<u64> {
    frames.checked_mul(u64::from(channels)).and_then(|s| s.checked_mul(ty.bytes() as u64)).ok_or_else(|| invalid("file too long"))
}

/// Sony Wave64 header: the `riff` and `wave` GUIDs, a `fmt ` chunk (16 or 18 bytes of
/// WAVEFORMATEX) and the `data` chunk's header. Chunk sizes are 64-bit and include the chunk's
/// own 24-byte header; chunks are padded to 8 bytes (the padding is not in the size).
pub(in crate::save) fn write_w64_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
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
pub(in crate::save) fn write_caf_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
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
pub(in crate::save) fn write_au_header(out: &mut impl Write, channels: u16, sample_rate: u32, ty: SampleType, frames: u64) -> io::Result<u64> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w64_pcm16_and_float32_write_guids_and_aligned_fmt() {
        let mut pcm = Vec::new();
        let data_len = write_w64_header(&mut pcm, 2, 48_000, SampleType::Int16, 10).unwrap();
        assert_eq!(data_len, 40);
        assert_eq!(&pcm[0..16], &W64_RIFF);
        assert_eq!(u64::from_le_bytes(pcm[16..24].try_into().unwrap()), 40 + 40 + 64);
        assert_eq!(&pcm[24..40], &W64_WAVE);
        assert_eq!(&pcm[40..56], &W64_FMT);
        assert_eq!(u64::from_le_bytes(pcm[56..64].try_into().unwrap()), 40);
        assert_eq!(&pcm[80..96], &W64_DATA);
        assert_eq!(u64::from_le_bytes(pcm[96..104].try_into().unwrap()), 64);

        let mut flt = Vec::new();
        let flt_len = write_w64_header(&mut flt, 1, 44_100, SampleType::Float32, 5).unwrap();
        assert_eq!(flt_len, 20);
        assert_eq!(u64::from_le_bytes(flt[56..64].try_into().unwrap()), 42);
        // fmt chunk of 42 bytes is padded to 48 bytes before the data GUID.
        assert_eq!(&flt[88..104], &W64_DATA);
        assert_eq!(u64::from_le_bytes(flt[104..112].try_into().unwrap()), 44);
    }

    #[test]
    fn caf_writes_caff_desc_and_data_chunks() {
        let mut buf = Vec::new();
        let data_len = write_caf_header(&mut buf, 2, 48_000, SampleType::Float32, 10).unwrap();
        assert_eq!(data_len, 80);
        assert_eq!(&buf[0..4], b"caff");
        assert_eq!(u16::from_be_bytes(buf[4..6].try_into().unwrap()), 1);
        assert_eq!(u16::from_be_bytes(buf[6..8].try_into().unwrap()), 0);
        assert_eq!(&buf[8..12], b"desc");
        assert_eq!(i64::from_be_bytes(buf[12..20].try_into().unwrap()), 32);
        assert_eq!(f64::from_be_bytes(buf[20..28].try_into().unwrap()), 48_000.0);
        assert_eq!(&buf[28..32], b"lpcm");
        assert_eq!(u32::from_be_bytes(buf[32..36].try_into().unwrap()), 1);
        assert_eq!(&buf[52..56], b"data");
        assert_eq!(i64::from_be_bytes(buf[56..64].try_into().unwrap()), 84);
        assert_eq!(u32::from_be_bytes(buf[64..68].try_into().unwrap()), 0);
    }

    #[test]
    fn au_writes_24_byte_header_and_encoding_codes() {
        let cases = [
            (SampleType::Int16, 3u32),
            (SampleType::Int24, 4u32),
            (SampleType::Int32, 5u32),
            (SampleType::Float32, 6u32),
            (SampleType::Float64, 7u32),
        ];
        for (ty, expected_code) in cases {
            let mut buf = Vec::new();
            let data_len = write_au_header(&mut buf, 2, 44_100, ty, 4).unwrap();
            assert_eq!(data_len, 8 * ty.bytes() as u64);
            assert_eq!(buf.len(), 24);
            assert_eq!(&buf[0..4], b".snd");
            assert_eq!(u32::from_be_bytes(buf[4..8].try_into().unwrap()), 24);
            assert_eq!(u32::from_be_bytes(buf[8..12].try_into().unwrap()), data_len as u32);
            assert_eq!(u32::from_be_bytes(buf[12..16].try_into().unwrap()), expected_code);
            assert_eq!(u32::from_be_bytes(buf[16..20].try_into().unwrap()), 44_100);
            assert_eq!(u32::from_be_bytes(buf[20..24].try_into().unwrap()), 2);
        }
    }

    #[test]
    fn au_rejects_over_4gib_data() {
        let mut buf = Vec::new();
        let err = write_au_header(&mut buf, 2, 48_000, SampleType::Int16, u64::from(u32::MAX)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }
}
