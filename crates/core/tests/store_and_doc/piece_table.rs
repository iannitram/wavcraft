//! Piece-table boundary location, splitting, multi-hour sparse reads, and channel invariants.

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{TempDir, bits, block_samples, store};

/// Test 6: `locate` at and around every piece boundary, at the end and beyond; and `split_at`.
#[test]
fn locate_and_split_at_piece_boundaries() {
    let dir = TempDir::new("t6");
    let s = store(&dir.0.join("s"), 1 << 30, 64 << 20);
    let lens = [1u32, 5, 65_536, 2, 300];
    let mut ch = Channel::new();
    for (k, n) in lens.iter().enumerate() {
        let b = s.append(&block_samples(k, 65_536)).unwrap();
        ch.push(Piece::new(b, 0, *n).unwrap());
    }
    let mut start = 0u64;
    for (i, n) in lens.iter().enumerate() {
        let end = start + u64::from(*n);
        assert_eq!(ch.locate(start), Some((i, 0)));
        assert_eq!(ch.locate(end - 1), Some((i, n - 1)));
        if start > 0 {
            assert_eq!(ch.locate(start - 1), Some((i - 1, lens[i - 1] - 1)));
        }
        assert_eq!(ch.piece_start(i), Some(start));
        start = end;
    }
    let len = ch.len();
    assert_eq!(len, lens.iter().map(|n| u64::from(*n)).sum::<u64>());
    // Documented: no piece holds the end or anything past it.
    assert_eq!(ch.locate(len), None);
    assert_eq!(ch.locate(len + 1), None);
    assert_eq!(ch.locate(u64::MAX), None);
    // split_at: at a boundary it splits nothing; inside a piece it makes two; at the end it
    // gives the count; past the end, None.
    let before = ch.clone();
    assert_eq!(ch.split_at(6), Some(2));
    assert_eq!(ch.piece_count(), 5);
    assert_eq!(ch.split_at(6 + 1_000), Some(3));
    assert_eq!(ch.piece_count(), 6);
    assert_eq!(ch.locate(6 + 1_000), Some((3, 0)));
    assert_eq!(ch.split_at(len), Some(6));
    assert_eq!(ch.split_at(len + 1), None);
    assert_eq!(ch.len(), len);
    let (mut a, mut b) = (vec![0.0; len as usize], vec![0.0; len as usize]);
    assert_eq!(ch.read(&s, 0, &mut a).unwrap(), len as usize);
    before.read(&s, 0, &mut b).unwrap();
    assert_eq!(bits(&a), bits(&b), "splitting never changes the samples");
    // Reads past the end return what is there.
    let mut out = vec![0.0; 10];
    assert_eq!(ch.read(&s, len - 3, &mut out).unwrap(), 3);
    assert_eq!(ch.read(&s, len, &mut out).unwrap(), 0);
    assert_eq!(ch.read(&s, len + 100, &mut out).unwrap(), 0);
}

/// Test 7: a 3-hour (518,400,000-frame) document of zero-block pieces and one real block near
/// the end reads that block at frame 518,399,000, without allocating the document.
#[test]
fn three_hours_of_frames_read_at_the_far_end() {
    const LEN: u64 = 518_400_000;
    let dir = TempDir::new("t7");
    let s = store(&dir.0.join("s"), 1 << 30, 64 << 20);
    let real = block_samples(7, 1_000);
    let block = s.append(&real).unwrap();
    let at = 518_398_500u64;
    let mut channels = Vec::new();
    for _ in 0..2 {
        let mut ch = Channel::new();
        // In pieces of at most one block's length, as a document of real audio would have.
        let mut left = at;
        while left > 0 {
            let n = left.min(BLOCK_FRAMES as u64) as u32;
            ch.push(Piece::zeros(n).unwrap());
            left -= u64::from(n);
        }
        ch.push(Piece::whole(block.clone()).unwrap());
        ch.push_zeros(LEN - ch.len());
        channels.push(ch);
    }
    let doc = DocState::new(s.clone(), channels, 48_000, SourceFormat::synthetic(48_000, 2)).unwrap();
    assert_eq!(doc.len_frames(), LEN);
    assert!(doc.piece_count(0) > 7_900);
    let mut out = vec![0.0; 500];
    assert_eq!(doc.read(1, 518_399_000, &mut out).unwrap(), 500);
    assert_eq!(bits(&out), bits(&real[500..]));
    // Across the block's start, and the very end of the document.
    let mut out = vec![1.0; 10];
    doc.read(0, at - 5, &mut out).unwrap();
    assert_eq!(bits(&out[5..]), bits(&real[..5]));
    assert!(out[..5].iter().all(|v| *v == 0.0));
    let mut out = vec![1.0; 10];
    assert_eq!(doc.read(0, LEN - 4, &mut out).unwrap(), 4);
    assert!(out[..4].iter().all(|v| *v == 0.0));
    assert_eq!(doc.disk_bytes_referenced(), 4_000, "one real block, counted once; the zero block is free");
    let (mut l, mut r) = (vec![0.0; 100], vec![0.0; 100]);
    assert_eq!(doc.read_frames(518_399_000, &mut [&mut l, &mut r]).unwrap(), 100);
    assert_eq!(bits(&l), bits(&r));
    assert!(doc.read(2, 0, &mut out).is_err(), "no third channel");
}

/// Rule 2: channels of different lengths are refused.
#[test]
fn channels_of_different_lengths_are_refused() {
    let dir = TempDir::new("len");
    let s = store(&dir.0.join("s"), 1 << 30, 64 << 20);
    let mut a = Channel::new();
    a.push_zeros(10);
    let mut b = Channel::new();
    b.push_zeros(11);
    assert!(DocState::new(s.clone(), vec![a, b], 48_000, SourceFormat::synthetic(48_000, 2)).is_err());
    assert!(DocState::new(s, Vec::new(), 48_000, SourceFormat::synthetic(48_000, 0)).is_err());
}
