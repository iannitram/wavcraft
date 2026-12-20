//! Unit tests for streamed audio opening, encoding selection, and error handling.

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use super::pcm::{decode_sample, deinterleave};
use super::{OpenError, OpenOptions, PcmKind, SampleFormat, SourceSamples, open, store_encoding};
use crate::store::{Encoding, StoreOptions};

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

/// A 16-bit PCM WAV with `frames` frames of `channels` channels of deterministic samples,
/// including the extremes, and the same samples as f32 the general path decodes them to.
fn wav16(channels: usize, frames: usize) -> (Vec<u8>, Vec<Vec<f32>>) {
    let mut data = Vec::new();
    let mut want = vec![Vec::new(); channels];
    for f in 0..frames {
        for (c, w) in want.iter_mut().enumerate() {
            let v: i16 = match (f + c) % 7 {
                0 => i16::MIN,
                1 => i16::MAX,
                _ => ((f * 31 + c * 977) % 65_536) as u16 as i16,
            };
            data.extend_from_slice(&v.to_le_bytes());
            w.push(decode_sample(&v.to_le_bytes(), PcmKind::Int { bytes: 2, big_endian: false, unsigned: false }));
        }
    }
    let align = (channels * 2) as u16;
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&(channels as u16).to_le_bytes());
    b.extend_from_slice(&48_000u32.to_le_bytes());
    b.extend_from_slice(&(48_000 * u32::from(align)).to_le_bytes());
    b.extend_from_slice(&align.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(data.len() as u32).to_le_bytes());
    b.extend_from_slice(&data);
    (b, want)
}

#[test]
fn sixteen_bit_wav_opens_with_the_same_samples_bit_for_bit() {
    // More than two chunks and a partial last one, for mono, stereo and three channels (the
    // general shape).
    for channels in [1usize, 2, 3] {
        let frames = 2 * super::CHUNK_FRAMES + 12_345;
        let (bytes, want) = wav16(channels, frames);
        let t = TempDir::new(&format!("wav16-{channels}"));
        let path = t.0.join("input.wav");
        assert!(std::fs::write(&path, &bytes).is_ok());
        let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
        let doc = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)).expect("opens");
        assert_eq!(doc.len_frames(), frames as u64);
        for (ch, w) in want.iter().enumerate() {
            let mut got = vec![0.0f32; frames];
            assert_eq!(doc.read(ch, 0, &mut got).expect("reads"), frames);
            assert!(got.iter().zip(w).all(|(a, b)| a.to_bits() == b.to_bits()), "{channels} channels, channel {ch}");
        }
    }
}

/// The blocks the general path (f32 planes, `deinterleave`, `Builder::flush`) makes for a
/// 16-bit WAV's data: per channel, each piece's (length, offset, block frames, encoding).
fn general_path_blocks(bytes: &[u8], channels: usize, frames: usize) -> Vec<Vec<(u32, u32, u32, Encoding)>> {
    let t = TempDir::new(&format!("wav16-ref-{channels}"));
    let store = crate::store::Store::create(&t.0.join("store")).expect("store");
    let kind = PcmKind::Int { bytes: 2, big_endian: false, unsigned: false };
    let mut b = super::Builder::new(&store, channels, Encoding::I16).expect("builder");
    let data = &bytes[44..];
    let mut done = 0;
    while done < frames {
        let n = (frames - done).min(super::CHUNK_FRAMES);
        deinterleave(&data[done * 2 * channels..(done + n) * 2 * channels], kind, &mut b.planes);
        b.flush().expect("flush");
        done += n;
    }
    b.channels
        .iter()
        .map(|c| c.pieces().iter().map(|p| (p.len(), p.offset(), p.block().block().frames, p.block().block().encoding)).collect())
        .collect()
}

#[test]
fn sixteen_bit_wav_blocks_match_the_general_path_piece_for_piece() {
    for channels in [1usize, 2, 3] {
        let frames = 2 * super::CHUNK_FRAMES + 12_345;
        let (bytes, _) = wav16(channels, frames);
        let t = TempDir::new(&format!("wav16-blocks-{channels}"));
        let path = t.0.join("input.wav");
        assert!(std::fs::write(&path, &bytes).is_ok());
        let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
        let doc = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)).expect("opens");
        let want = general_path_blocks(&bytes, channels, frames);
        assert_eq!(doc.channels().len(), channels);
        for (ch, w) in want.iter().enumerate() {
            let got: Vec<_> =
                doc.channels()[ch].pieces().iter().map(|p| (p.len(), p.offset(), p.block().block().frames, p.block().block().encoding)).collect();
            assert_eq!(&got, w, "{channels} channels, channel {ch}: block lengths, offsets or encodings differ");
            assert_eq!(got.len(), 3, "two full chunks and a partial one");
            assert!(got.iter().all(|g| g.3 == Encoding::I16));
        }
    }
}

#[test]
fn sixteen_bit_wav_write_error_reaches_the_caller() {
    // A store whose size limit is passed on the second chunk: the writer thread's append
    // fails, and the caller still sees it as the disk-full error it was.
    let channels = 2;
    let frames = 2 * super::CHUNK_FRAMES + 12_345;
    let (bytes, _) = wav16(channels, frames);
    let t = TempDir::new("wav16-diskfull");
    let path = t.0.join("input.wav");
    assert!(std::fs::write(&path, &bytes).is_ok());
    let one_chunk = (super::CHUNK_FRAMES * channels * 2) as u64;
    let store = StoreOptions { max_bytes: Some(one_chunk + 1), ..StoreOptions::default() };
    let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), store, ..OpenOptions::default() };
    let err = open(&path, &opts, &mut |_| {}, &AtomicBool::new(false)).expect_err("the store's size limit");
    assert!(matches!(err, OpenError::DiskFull { .. }), "got {err:?}");
}

#[test]
fn sixteen_bit_wav_cancel_reaches_the_caller() {
    // The cancel flag is set between chunks, once the writer thread has work: the caller
    // still sees a cancelled open, with the thread stopped.
    let channels = 2;
    let frames = 2 * super::CHUNK_FRAMES + 12_345;
    let (bytes, _) = wav16(channels, frames);
    let t = TempDir::new("wav16-cancel");
    let path = t.0.join("input.wav");
    assert!(std::fs::write(&path, &bytes).is_ok());
    let opts = OpenOptions { sessions_root: Some(t.0.join("sessions")), ..OpenOptions::default() };
    let cancel = AtomicBool::new(false);
    let mut checks = 0u32;
    let err = open(
        &path,
        &opts,
        &mut |_| {
            checks += 1;
            if checks >= 2 {
                cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        },
        &cancel,
    )
    .expect_err("cancelled");
    assert_eq!(err, OpenError::Cancelled);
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
