//! Unit tests for streamed audio opening, encoding selection, and error handling.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use super::{OpenOptions, SampleFormat, SourceSamples, open, store_encoding};
use crate::store::Encoding;

mod wav16;

const FULL: &[u8] = include_bytes!("../../tests/fixtures/q367-full.flac");
const TRUNCATED: &[u8] = include_bytes!("../../tests/fixtures/q367-truncated.flac");

/// A folder in the system's temp directory, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-io-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Opens `bytes` as a FLAC file; returns its frame count and warnings.
fn open_flac(name: &str, bytes: &[u8]) -> (u64, Vec<String>) {
    let t = TempDir::new(name);
    let path = t.0.join("input.flac");
    assert!(std::fs::write(&path, bytes).is_ok());
    let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
    let result = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false));
    assert!(result.is_ok());
    match result {
        Ok(doc) => (doc.len_frames(), doc.source().warnings.clone()),
        Err(_) => (0, Vec::new()),
    }
}

/// Opens `bytes` as a PCM WAV file; returns its frame count and warnings.
fn open_wav(name: &str, bytes: &[u8]) -> (u64, Vec<String>) {
    let t = TempDir::new(name);
    let path = t.0.join("input.wav");
    assert!(std::fs::write(&path, bytes).is_ok());
    let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
    let result = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false));
    assert!(result.is_ok());
    match result {
        Ok(doc) => (doc.len_frames(), doc.source().warnings.clone()),
        Err(_) => (0, Vec::new()),
    }
}

#[test]
fn the_channel_limit_is_32_and_names_the_count() {
    assert!(super::check_channel_count("WAV", 32).is_ok());
    let e = super::check_channel_count("WAV", 33).unwrap_err();
    assert!(e.to_string().contains("33 channels"), "{e}");
}

#[test]
fn q367_truncated_flac_warns_and_opens_fewer_frames() {
    let (frames, warnings) = open_flac("truncated", TRUNCATED);
    assert!(warnings.iter().any(|w| w.contains("truncated")), "warnings: {warnings:?}");
    assert!(frames > 0);
    assert!(frames < 44100, "frames: {frames}");
    // Complete frames decoded by the flac CLI (independent decoder).
    assert_eq!(frames, 16384);
}

#[test]
fn q367_intact_flac_opens_fully_without_truncation_warning() {
    let (frames, warnings) = open_flac("intact", FULL);
    assert_eq!(frames, 44100);
    assert!(!warnings.iter().any(|w| w.contains("truncated")), "warnings: {warnings:?}");
}

#[test]
fn q367_non_flac_count_mismatch_does_not_warn() {
    let channels = 2u16;
    let bits = 16u16;
    let sample_rate = 44_100u32;
    let block_align = channels * (bits / 8);
    let samples = vec![0u8; 32];
    let expected_data_len = samples.len() as u32 * 2;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + expected_data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&bits.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&expected_data_len.to_le_bytes());
    bytes.extend_from_slice(&samples);

    let actual_frames = samples.len() / usize::from(block_align);
    let (frames, warnings) = open_wav("non-flac-count-mismatch", &bytes);
    assert_eq!(frames, actual_frames as u64);
    assert!(!warnings.iter().any(|w| w.contains("truncated")), "warnings: {warnings:?}");
}

/// Test 2's table: which encoding each kind of source is stored in.
#[test]
fn each_source_gets_its_encoding() {
    use Encoding::*;
    use SampleFormat as S;
    let pcm = |bytes, float| SourceSamples::Pcm { bytes, float };
    let dec = |flac, sample_format| SourceSamples::Decoded { flac, sample_format };
    let table = [
        (pcm(1, false), F32, "8-bit WAV"),
        (pcm(2, false), I16, "16-bit WAV/AIFF (and 9 to 16 valid bits)"),
        (pcm(3, false), I24, "24-bit WAV/AIFF/RF64 (and 17 to 24 valid bits, e.g. 20)"),
        (pcm(4, false), F32, "32-bit integer"),
        (pcm(4, true), F32, "32-bit float"),
        (pcm(8, true), F32, "64-bit float"),
        (dec(true, S::Int8), F32, "8-bit FLAC"),
        (dec(true, S::Int16), I16, "16-bit FLAC"),
        (dec(true, S::Int24), I24, "24-bit FLAC"),
        (dec(true, S::Int32), F32, "32-bit FLAC"),
        (dec(false, S::Compressed), F32, "MP3, AAC, Vorbis, ADPCM"),
        (dec(false, S::Int16), F32, "16-bit ALAC or other symphonia PCM"),
        (dec(false, S::Float32), F32, "float through symphonia"),
    ];
    for (source, want, what) in table {
        assert_eq!(store_encoding(source), want, "{what}");
    }
}
