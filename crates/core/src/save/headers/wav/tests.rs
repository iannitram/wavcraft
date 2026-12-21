//! Unit tests for WAV and RF64 header writing.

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
