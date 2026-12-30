//! Tests for mixed-encoding pack rollovers, byte accounting, and pack deletion.

use super::*;

/// Test 4: F32, I16 and I24 blocks interleaved in the same packs across rollovers, read back
/// straight away, cold, warm and in parts: bit-exact.
#[test]
fn mixed_encodings_share_packs_across_rollovers() {
    let dir = TempDir::new("mixed");
    // Packs of 300 KB: a few blocks each, rolling over at different byte sizes.
    let s = store(&dir.0.join("s"), 300_000, 1 << 20);
    let sizes = [1usize, 65_536, 65_535, 1_000, 40_000, 65_536, 7, 30_000, 65_536];
    let mut blocks = Vec::new();
    for (k, &frames) in sizes.iter().enumerate() {
        for (j, &e) in ENCODINGS.iter().enumerate() {
            let want = content(k * 3 + j, e, frames);
            let h = append(&s, e, &want);
            assert_eq!(bits(&read_all(&s, &h)), bits(&want), "straight after append");
            assert_eq!(h.block().disk_bytes(), frames as u64 * e.width());
            blocks.push((h, want));
        }
    }
    let packs: Vec<u32> = blocks.iter().map(|(h, _)| h.block().pack).collect();
    assert!(packs.last().copied().unwrap_or(0) >= 4, "several rollovers: {packs:?}");
    // Each pack is as long as the blocks in it, at their own widths.
    s.flush().unwrap();
    for p in s.packs() {
        let want: u64 = blocks.iter().filter(|(h, _)| h.block().pack == p).map(|(h, _)| h.block().disk_bytes()).sum();
        assert_eq!(std::fs::metadata(s.pack_path(p)).unwrap().len(), want, "pack {p}");
    }
    for pass in ["cold", "warm"] {
        if pass == "cold" {
            s.clear_cache();
        }
        for (h, want) in blocks.iter().rev() {
            assert_eq!(bits(&read_all(&s, h)), bits(want), "{pass} {:?}", h.block());
            let f = h.frames();
            if f > 10 {
                let mut part = vec![0.0; (f / 2) as usize];
                s.read(h.block(), f / 3, &mut part).unwrap();
                assert_eq!(bits(&part), bits(&want[(f / 3) as usize..(f / 3 + f / 2) as usize]), "{pass} part");
            }
        }
    }
}

/// Test 6: `disk_bytes_referenced`, `bytes_live` and `bytes_on_disk` count each block at its own
/// width, and packs are deleted when their last block goes, as before.
#[test]
fn byte_counts_and_pack_deletion_with_mixed_encodings() {
    let dir = TempDir::new("counts");
    let frames = 65_536usize;
    // One f32 block (256 KiB) + one I16 (128 KiB) + one I24 (192 KiB) per pack: 576 KiB.
    let s = store(&dir.0.join("s"), 576 << 10, 1 << 20);
    let mut pieces = Vec::new();
    for k in 0..9 {
        let e = ENCODINGS[k % 3];
        pieces.push(Piece::whole(append(&s, e, &content(k, e, frames))).unwrap());
    }
    assert_eq!(pieces.iter().map(|p| p.block().block().pack).collect::<Vec<_>>(), vec![1, 1, 1, 2, 2, 2, 3, 3, 3]);
    let per_pack = (frames as u64) * (4 + 2 + 3);
    assert_eq!(s.bytes_live(), 3 * per_pack);
    assert_eq!(s.bytes_on_disk(), 3 * per_pack);

    // A document that uses every block, one of them twice, and one that uses only packs 1 and 3.
    let mut all = Channel::from_pieces(pieces.iter().cloned());
    all.push(pieces[5].sub(0, 100).unwrap());
    let some = Channel::from_pieces(pieces.iter().filter(|p| p.block().block().pack != 2).cloned());
    let doc_all = DocState::new(s.clone(), vec![all], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap();
    let doc_some = DocState::new(s.clone(), vec![some], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap();
    assert_eq!(doc_all.disk_bytes_referenced(), 3 * per_pack, "each block once, at its width");
    assert_eq!(doc_some.disk_bytes_referenced(), 2 * per_pack);
    drop(pieces);
    drop(doc_all);
    assert_eq!(s.packs(), vec![1, 3], "pack 2 had no live blocks left and was sealed: deleted");
    assert_eq!(s.bytes_live(), 2 * per_pack);
    assert_eq!(s.bytes_on_disk(), 2 * per_pack);
    // An I16 block's handle alone keeps its pack.
    let keep = doc_some.channel(0).unwrap().pieces()[1].clone();
    assert_eq!(keep.block().encoding(), Encoding::I16);
    drop(doc_some);
    assert_eq!(s.packs(), vec![1, 3], "pack 3 is still being written");
    assert_eq!(s.bytes_live(), frames as u64 * 2);
    let mut out = vec![0.0; 50];
    s.read(keep.block().block(), 10, &mut out).unwrap();
    assert_eq!(bits(&out), bits(&content(1, Encoding::I16, 60)[10..]));
    drop(keep);
    assert_eq!(s.bytes_live(), 0);
    assert_eq!(s.packs(), vec![3]);
}
