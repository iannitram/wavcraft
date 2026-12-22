//! RF64 large-WAV header switching, metadata chunk inclusion (A262), and cancellation (A263).

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::atomic::AtomicBool;

use wavcraft_core::save::{ExtraChunk, SampleType, SaveError, SaveOptions, save_wav, save_wav_rf64_over, save_wav_with, temp_files};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{TempDir, bits, content, doc_from, exact, float_data, reopen};

#[test]
fn f35_a_wav_above_the_threshold_is_rf64_and_reads_back() {
    let t = TempDir::new("rf64");
    for (ty, data) in
        [(SampleType::Int24, exact(24, BLOCK_FRAMES + 11)), (SampleType::Float32, float_data(BLOCK_FRAMES + 11)), (SampleType::Int16, exact(16, 7))]
    {
        let doc = doc_from(&t.0.join(format!("{ty:?}-store")), &data);
        let big = t.0.join(format!("{ty:?}-big.wav"));
        save_wav_rf64_over(&doc, &big, ty, 1000).unwrap();
        let bytes = std::fs::read(&big).unwrap();
        let rf64 = bytes.len() > 1000;
        assert_eq!(&bytes[..4], if rf64 { b"RF64" } else { b"RIFF" }, "{ty:?}");
        if rf64 {
            assert_eq!(&bytes[4..8], &u32::MAX.to_le_bytes());
            assert_eq!(&bytes[12..16], b"ds64");
            let (riff, data_len, frames) = (
                u64::from_le_bytes(bytes[20..28].try_into().unwrap()),
                u64::from_le_bytes(bytes[28..36].try_into().unwrap()),
                u64::from_le_bytes(bytes[36..44].try_into().unwrap()),
            );
            assert_eq!(riff, bytes.len() as u64 - 8, "ds64 RIFF size");
            assert_eq!(frames, data[0].len() as u64);
            assert_eq!(
                data_len,
                frames
                    * 2
                    * if ty == SampleType::Int24 {
                        3
                    } else if ty == SampleType::Int16 {
                        2
                    } else {
                        4
                    }
            );
        }
        let back = reopen(&big, &t.0.join("s"));
        assert_eq!(bits(&content(&back)), bits(&data), "{ty:?}");
        // The same save under the real threshold is a plain RIFF.
        let small = t.0.join(format!("{ty:?}-small.wav"));
        save_wav(&doc, &small, ty, &mut |_| {}).unwrap();
        assert_eq!(&std::fs::read(&small).unwrap()[..4], b"RIFF");
    }
}

/// The chunk ids of a RIFF/WAVE file, in order.
fn chunk_ids(bytes: &[u8]) -> Vec<String> {
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8, "RIFF size is the file");
    let (mut at, mut ids) = (12, Vec::new());
    while at + 8 <= bytes.len() {
        ids.push(String::from_utf8_lossy(&bytes[at..at + 4]).into_owned());
        let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        at += 8 + len + (len & 1);
    }
    assert_eq!(at, bytes.len(), "chunks tile the file");
    ids
}

/// Build an odd-length synthetic extra RIFF chunk for metadata tests.
fn test_chunks() -> Vec<ExtraChunk> {
    vec![ExtraChunk { id: *b"TEST", data: b"odd".to_vec() }]
}

#[test]
fn a262_metadata_off_writes_only_format_and_data_chunks() {
    let t = TempDir::new("meta");
    let doc = doc_from(&t.0.join("store"), &exact(16, 1000));
    for (include, want) in [(true, vec!["fmt ", "data", "TEST"]), (false, vec!["fmt ", "data"])] {
        let target = t.0.join(format!("m{include}.wav"));
        let opts = SaveOptions { include_metadata: include, extra_chunks: test_chunks(), ..SaveOptions::default() };
        save_wav_with(&doc, &target, SampleType::Int16, &opts, &mut |_| {}).unwrap();
        assert_eq!(chunk_ids(&std::fs::read(&target).unwrap()), want, "include_metadata={include}");
        // The audio is the same either way.
        assert_eq!(bits(&content(&reopen(&target, &t.0.join("s")))), bits(&content(&doc)));
    }
}

#[test]
fn a263_cancel_keeps_the_original_and_leaves_no_temp_file() {
    let t = TempDir::new("cancel");
    let doc = doc_from(&t.0.join("store"), &exact(16, 4 * BLOCK_FRAMES));
    let target = t.0.join("keep.wav");
    std::fs::write(&target, b"the original bytes").unwrap();
    let cancel = AtomicBool::new(false);
    let opts = SaveOptions { include_metadata: true, cancel: Some(&cancel), ..SaveOptions::default() };
    let mut blocks = 0;
    let err = save_wav_with(&doc, &target, SampleType::Int16, &opts, &mut |_| {
        blocks += 1;
        if blocks == 2 {
            cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
    assert!(matches!(err, Err(SaveError::Cancelled)), "{err:?}");
    assert_eq!(blocks, 2, "stopped at the next block");
    assert_eq!(std::fs::read(&target).unwrap(), b"the original bytes");
    assert!(temp_files(&target).is_empty());
}
