//! AIFF and AIFF-C header writer (`FORM`, optional `FVER`, `COMM`, and `SSND`).

use std::io::{self, Write};

use crate::save::{AiffKind, SampleType, invalid};

/// The AIFF header up to the first sample; returns the data size. AIFF-C (a `FVER` chunk and a
/// compression type in `COMM`) is written for 32-bit float (`fl32`) and when `kind` asks for it
/// (`NONE`, or `sowt` for little-endian integers). Sizes are 32 bits: a longer file is refused
/// (use WAV, which goes to RF64). `extra` is the bytes of the chunks written after the samples
/// (the `MARK` chunk), counted in the `FORM` size.
pub(in crate::save) fn write_aiff_header(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_encodes_zero_and_standard_rates() {
        assert_eq!(extended(0), [0u8; 10]);
        assert_eq!(extended(44_100), [0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0]);
        assert_eq!(extended(48_000), [0x40, 0x0E, 0xBB, 0x80, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn aiff_pcm16_writes_form_comm_ssnd() {
        let mut buf = Vec::new();
        let data_len = write_aiff_header(&mut buf, 2, 44_100, SampleType::Int16, 100, AiffKind::Aiff, 0).unwrap();
        assert_eq!(data_len, 400);
        assert_eq!(&buf[0..4], b"FORM");
        assert_eq!(&buf[8..12], b"AIFF");
        assert_eq!(&buf[12..16], b"COMM");
        assert_eq!(u32::from_be_bytes(buf[16..20].try_into().unwrap()), 18);
        assert_eq!(i16::from_be_bytes(buf[20..22].try_into().unwrap()), 2);
        assert_eq!(u32::from_be_bytes(buf[22..26].try_into().unwrap()), 100);
        assert_eq!(i16::from_be_bytes(buf[26..28].try_into().unwrap()), 16);
        assert_eq!(&buf[28..38], &extended(44_100));
        assert_eq!(&buf[38..42], b"SSND");
        assert_eq!(u32::from_be_bytes(buf[42..46].try_into().unwrap()), 408);
        assert_eq!(&buf[46..54], &[0u8; 8]);
    }

    #[test]
    fn aifc_float32_writes_fver_and_fl32_compression() {
        let mut buf = Vec::new();
        let data_len = write_aiff_header(&mut buf, 1, 48_000, SampleType::Float32, 10, AiffKind::Aiff, 0).unwrap();
        assert_eq!(data_len, 40);
        assert_eq!(&buf[8..12], b"AIFC");
        assert_eq!(&buf[12..16], b"FVER");
        assert_eq!(u32::from_be_bytes(buf[20..24].try_into().unwrap()), 0xA280_5140);
        assert_eq!(&buf[24..28], b"COMM");
        assert_eq!(&buf[50..54], b"fl32");
        assert_eq!(buf[54], 21);
        assert_eq!(&buf[55..76], b"32-bit floating point");
        assert_eq!(&buf[76..80], b"SSND");
    }

    #[test]
    fn aifc_sowt_and_none_write_expected_compression_tags() {
        let mut none_buf = Vec::new();
        write_aiff_header(&mut none_buf, 2, 48_000, SampleType::Int16, 4, AiffKind::Aifc, 0).unwrap();
        assert_eq!(&none_buf[8..12], b"AIFC");
        assert_eq!(&none_buf[50..54], b"NONE");

        let mut sowt_buf = Vec::new();
        write_aiff_header(&mut sowt_buf, 2, 48_000, SampleType::Int16, 4, AiffKind::AifcSowt, 0).unwrap();
        assert_eq!(&sowt_buf[8..12], b"AIFC");
        assert_eq!(&sowt_buf[50..54], b"sowt");
        assert_eq!(sowt_buf[54], 0);
        assert_eq!(sowt_buf[55], 0);
        assert_eq!(&sowt_buf[56..60], b"SSND");
    }

    #[test]
    fn aiff_rejects_over_4gib() {
        let mut buf = Vec::new();
        let err = write_aiff_header(&mut buf, 2, 48_000, SampleType::Int16, u64::from(u32::MAX), AiffKind::Aiff, 0).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }
}
