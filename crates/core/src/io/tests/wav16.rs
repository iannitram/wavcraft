//! Unit tests for 16-bit PCM WAV streaming, block parity, disk-full, and cancel.

use std::sync::atomic::AtomicBool;

use super::super::pcm::{decode_sample, deinterleave};
use super::super::{Builder, CHUNK_FRAMES, OpenError, OpenOptions, PcmKind, open};
use super::TempDir;
use crate::store::{Encoding, StoreOptions};

/// Deterministic 16-bit PCM WAV bytes and their expected decoded `f32` samples.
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
        let frames = 2 * CHUNK_FRAMES + 12_345;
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
    let mut b = Builder::new(&store, channels, Encoding::I16).expect("builder");
    let data = &bytes[44..];
    let mut done = 0;
    while done < frames {
        let n = (frames - done).min(CHUNK_FRAMES);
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
        let frames = 2 * CHUNK_FRAMES + 12_345;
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
    let frames = 2 * CHUNK_FRAMES + 12_345;
    let (bytes, _) = wav16(channels, frames);
    let t = TempDir::new("wav16-diskfull");
    let path = t.0.join("input.wav");
    assert!(std::fs::write(&path, &bytes).is_ok());
    let one_chunk = (CHUNK_FRAMES * channels * 2) as u64;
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
    let frames = 2 * CHUNK_FRAMES + 12_345;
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
