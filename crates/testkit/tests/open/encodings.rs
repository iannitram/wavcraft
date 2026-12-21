//! Source format block encoding tests, channel mask mismatch handling, and RF64 huge counter checks.

use soundcraft_audio_io::{BitDepth, EncodeOptions, FileFormat};
use wavcraft_core::store::Encoding;
use wavcraft_testkit::{HUGE_FRAMES, huge_counter};

use super::layouts::{hand_wav, hand_wav_with_mask};
use super::{TempDir, awkward, encodings, mp3_frame, stream, write};

/// An extensible file whose speaker mask names 2 speakers but has 1 channel: the mask is dropped
/// with a warning, and the file still opens.
#[test]
fn a_channel_mask_that_does_not_match_the_channel_count_is_dropped() {
    let dir = TempDir::new("mask-mismatch");
    let root = TempDir::new("mask-mismatch-sessions");
    let bytes: Vec<u8> = (0..60_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let p = write(&dir.0.join("mask-mismatch.wav"), &hand_wav_with_mask(1, 8, 1, &bytes, true, 0x3));
    let doc = stream(&p, &root.0).unwrap();
    assert_eq!(doc.source().channel_mask, None);
    assert!(
        doc.source().warnings.iter().any(|w| w.contains("names 2 speakers but the file has 1 channels")),
        "warnings: {:?}",
        doc.source().warnings
    );
    assert_eq!(doc.channel_count(), 1);
}

/// Task 04b test 2: one file per source format, and the encoding its blocks get.
#[test]
fn each_source_format_is_stored_in_its_encoding() {
    let dir = TempDir::new("encodings");
    let root = TempDir::new("encodings-sessions");
    let buf = awkward(2, 70_000);
    let enc = |format, bit_depth| soundcraft_audio_io::encode(&buf, &EncodeOptions { format, bit_depth, dither: false, bwf: None }).unwrap();
    let rf64 =
        soundcraft_audio_io::encode_wav_rf64(&buf, &EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Int24, dither: false, bwf: None })
            .unwrap();
    let bytes: Vec<u8> = (0..60_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
    let mp3: Vec<u8> = (0..40).flat_map(|_| mp3_frame()).collect();
    let cases: Vec<(&str, Vec<u8>, Encoding)> = vec![
        ("u8.wav", hand_wav(1, 8, 2, &bytes, false), Encoding::F32),
        ("i16.wav", enc(FileFormat::Wav, BitDepth::Int16), Encoding::I16),
        ("i24.wav", enc(FileFormat::Wav, BitDepth::Int24), Encoding::I24),
        ("i20-in-24.wav", hand_wav(1, 20, 2, &bytes[..59_994], true), Encoding::I24),
        ("i32.wav", enc(FileFormat::Wav, BitDepth::Int32), Encoding::F32),
        ("f32.wav", enc(FileFormat::Wav, BitDepth::Float32), Encoding::F32),
        ("rf64-24.wav", rf64, Encoding::I24),
        ("i16.aiff", enc(FileFormat::Aiff, BitDepth::Int16), Encoding::I16),
        ("i24.aiff", enc(FileFormat::Aiff, BitDepth::Int24), Encoding::I24),
        ("i32.aiff", enc(FileFormat::Aiff, BitDepth::Int32), Encoding::F32),
        ("f32.aiff", enc(FileFormat::Aiff, BitDepth::Float32), Encoding::F32),
        ("i16.flac", enc(FileFormat::Flac, BitDepth::Int16), Encoding::I16),
        ("i24.flac", enc(FileFormat::Flac, BitDepth::Int24), Encoding::I24),
        ("silence.mp3", mp3, Encoding::F32),
    ];
    for (name, file, want) in cases {
        let p = write(&dir.0.join(name), &file);
        let doc = stream(&p, &root.0).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(encodings(&doc), vec![want], "{name}");
        let frames = doc.len_frames() * doc.channel_count() as u64;
        assert_eq!(doc.disk_bytes_referenced(), frames * want.width(), "{name}: bytes on disk follow the encoding");
    }
}

/// The RF64 writer the huge kit file uses, checked small: forced through the same path by a
/// header test (the real file is 4.3 GB and is opened by the bench, see docs/baseline.md).
#[test]
fn huge_counter_wraps_every_2_24_frames() {
    assert_eq!(huge_counter(0), -(1 << 23));
    assert_eq!(huge_counter((1 << 24) - 1), (1 << 23) - 1);
    assert_eq!(huge_counter(1 << 24), -(1 << 23));
    assert_eq!(HUGE_FRAMES, 720_000_000);
}
