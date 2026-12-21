//! Sealed pack reclamation when live blocks drop to zero and session folder lifecycle tests.

use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::store::{BLOCK_FRAMES, LOCK_FILE, Store, StoreOptions};

use super::{BLOCK_BYTES, TempDir, bits, block_samples, store};

/// Test 4: when nothing uses pack 2 any more, its file is deleted; the others stay.
#[test]
fn a_sealed_pack_with_no_live_blocks_is_deleted() {
    let dir = TempDir::new("t4");
    let s = store(&dir.0.join("s"), 2 * BLOCK_BYTES, 64 << 20);
    // Two blocks per pack: packs 1, 2 and 3.
    let pieces: Vec<Piece> = (0..6).map(|k| Piece::whole(s.append(&block_samples(k, BLOCK_FRAMES)).unwrap()).unwrap()).collect();
    assert_eq!(pieces.iter().map(|p| p.block().block().pack).collect::<Vec<_>>(), vec![1, 1, 2, 2, 3, 3]);
    // Pack 2's blocks used twice over (pieces of the same block share its handle).
    let mut all = Channel::from_pieces(pieces.iter().cloned());
    all.push(pieces[2].sub(10, 20).unwrap());
    let keep = Channel::from_pieces(pieces.iter().filter(|p| p.block().block().pack != 2).cloned());
    drop(pieces);
    let doc_all = DocState::new(s.clone(), vec![all], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap();
    let doc_keep = DocState::new(s.clone(), vec![keep], 48_000, SourceFormat::synthetic(48_000, 1)).unwrap();
    for p in 1..=3 {
        assert!(s.pack_path(p).exists(), "pack {p}");
    }
    assert_eq!(s.bytes_live(), 6 * BLOCK_BYTES);
    drop(doc_all);
    assert!(!s.pack_path(2).exists(), "pack 2 has no live blocks and is sealed");
    assert!(s.pack_path(1).exists() && s.pack_path(3).exists());
    assert_eq!(s.packs(), vec![1, 3]);
    assert_eq!(s.bytes_live(), 4 * BLOCK_BYTES);
    // Pack 3 is still being written: emptying it does not delete it until it is sealed.
    let tail = doc_keep.channel(0).unwrap().pieces()[2..].to_vec();
    let head = DocState::new(
        s.clone(),
        vec![Channel::from_pieces(doc_keep.channel(0).unwrap().pieces()[..2].to_vec())],
        48_000,
        SourceFormat::synthetic(48_000, 1),
    )
    .unwrap();
    drop(doc_keep);
    drop(tail);
    assert!(s.pack_path(3).exists(), "the pack being written stays");
    let next = s.append(&block_samples(9, BLOCK_FRAMES)).unwrap();
    assert_eq!(next.block().pack, 4);
    assert!(!s.pack_path(3).exists(), "sealed with no live blocks: deleted");
    assert!(s.pack_path(1).exists());
    let mut out = vec![0.0; 10];
    head.read(0, 5, &mut out).unwrap();
    assert_eq!(bits(&out), bits(&block_samples(0, 15)[5..]));
}

/// Test 12: the session folder goes when the store drops, and stays with `keep`.
#[test]
fn the_session_folder_is_removed_on_drop_and_kept_with_keep() {
    let root = TempDir::new("t12");
    let s = Store::create_session(
        Some(&root.0),
        StoreOptions { pack_bytes: 1 << 20, cache_bytes: 1 << 20, keep: false, max_bytes: None, ..StoreOptions::default() },
    )
    .unwrap();
    let dir = s.dir().to_path_buf();
    assert!(dir.starts_with(&root.0) && dir.join(LOCK_FILE).exists());
    // A second store cannot take a folder in use.
    assert!(Store::create(&dir).is_err());
    let h = s.append(&[1.0, 2.0]).unwrap();
    assert!(s.pack_path(1).exists());
    drop(s);
    assert!(dir.exists(), "a live block keeps the store, and its folder, alive");
    drop(h);
    assert!(!dir.exists(), "gone with the last handle");

    let s = Store::create_session(
        Some(&root.0),
        StoreOptions { pack_bytes: 1 << 20, cache_bytes: 1 << 20, keep: false, max_bytes: None, ..StoreOptions::default() },
    )
    .unwrap();
    s.set_keep(true);
    let dir = s.dir().to_path_buf();
    let h = s.append(&[1.0, 2.0]).unwrap();
    drop((s, h));
    assert!(dir.join("pack-0001.f32").exists() && dir.join(LOCK_FILE).exists(), "kept as a crash would leave it");
    assert_eq!(std::fs::metadata(dir.join("pack-0001.f32")).unwrap().len(), 8, "flushed on drop");
}
