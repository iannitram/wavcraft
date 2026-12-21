//! Tests for plain PCM container header writers (Wave64, CAF, AU).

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
    let cases =
        [(SampleType::Int16, 3u32), (SampleType::Int24, 4u32), (SampleType::Int32, 5u32), (SampleType::Float32, 6u32), (SampleType::Float64, 7u32)];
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
