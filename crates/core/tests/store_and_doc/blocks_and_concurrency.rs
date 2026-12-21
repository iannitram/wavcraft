//! Bit-exact block append/read across pack rollovers and concurrent multi-reader/writer stress.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use wavcraft_core::store::{BLOCK_FRAMES, BlockHandle, Store};

use super::{BLOCK_BYTES, TempDir, bits, block_samples, read_all, sample_at, store};

/// Blocks appended so far, with the test number each was made from.
type SharedBlocks = Arc<Mutex<Vec<(usize, Arc<BlockHandle>)>>>;

/// Test 1: blocks of 1, 65,535 and 65,536 frames across pack rollovers, read back cold and warm.
#[test]
fn blocks_read_back_bit_exact_across_pack_rollovers_cold_and_warm() {
    let dir = TempDir::new("t1");
    // Room for one full block plus a little: every third block starts a new pack.
    let s = store(&dir.0.join("s"), BLOCK_BYTES + 1_000, 64 << 20);
    let sizes = [1usize, 65_535, 65_536, 1, 65_536, 65_535, 65_536];
    let blocks: Vec<(Arc<BlockHandle>, Vec<f32>)> = sizes
        .iter()
        .enumerate()
        .map(|(k, &n)| {
            let samples = block_samples(k, n);
            // Readable as soon as append returns, before any flush.
            let h = s.append(&samples).unwrap();
            assert_eq!(bits(&read_all(&s, &h)), bits(&samples), "block {k} straight after append");
            (h, samples)
        })
        .collect();
    let packs: Vec<u32> = blocks.iter().map(|(h, _)| h.block().pack).collect();
    assert!(packs.windows(2).all(|w| w[0] <= w[1]));
    assert!(*packs.last().unwrap() >= 4, "several rollovers: {packs:?}");
    assert_eq!(s.packs().len(), *packs.last().unwrap() as usize);
    for round in ["cold", "warm"] {
        if round == "cold" {
            s.clear_cache();
        }
        for (k, (h, want)) in blocks.iter().enumerate() {
            assert_eq!(bits(&read_all(&s, h)), bits(want), "block {k} {round}");
            // A part of a block, from an offset.
            if want.len() > 10 {
                let mut part = vec![0.0; 7];
                s.read(h.block(), 3, &mut part).unwrap();
                assert_eq!(bits(&part), bits(&want[3..10]));
            }
        }
        if round == "cold" {
            assert!(s.cache_stats().misses >= sizes.len() as u64);
        } else {
            assert!(s.cache_stats().hits >= sizes.len() as u64);
        }
    }
    // Reads past a block's end are errors, not panics; the zero block reads zeros.
    let mut too_long = vec![0.0; 2];
    assert!(s.read(blocks[0].0.block(), 0, &mut too_long).is_err());
    let mut z = vec![1.0; 100];
    s.read(Store::zero().block(), 1_000_000, &mut z).unwrap();
    assert!(z.iter().all(|v| *v == 0.0));
    assert!(s.append(&[]).is_err());
    assert!(s.append(&vec![0.0; BLOCK_FRAMES + 1]).is_err());
    assert_eq!(s.bytes_live(), sizes.iter().map(|n| *n as u64 * 4).sum::<u64>());
}

/// Test 3: 8 reader threads on random blocks while one thread appends; no wrong read, no deadlock.
#[test]
fn eight_readers_and_one_writer_at_once() {
    let dir = TempDir::new("t3");
    // A small cache and small packs, so reads miss, evict, and cross pack rollovers.
    let s = store(&dir.0.join("s"), 8 * BLOCK_BYTES, 16 * BLOCK_BYTES);
    let blocks: SharedBlocks = Arc::new(Mutex::new(Vec::new()));
    for k in 0..8 {
        let h = s.append(&block_samples(k, 4_096 + k)).unwrap();
        blocks.lock().unwrap().push((k, h));
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (done_tx, done_rx) = mpsc::channel();
    let mut threads = Vec::new();
    for t in 0..8u64 {
        let (s, blocks, stop, done_tx) = (s.clone(), blocks.clone(), stop.clone(), done_tx.clone());
        threads.push(std::thread::spawn(move || {
            let mut x = 0x2545_F491_4F6C_DD1D ^ (t + 1);
            let mut reads = 0u64;
            while !stop.load(Ordering::Relaxed) || reads < 200 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let (k, h) = {
                    let list = blocks.lock().unwrap();
                    let (k, h) = &list[(x % list.len() as u64) as usize];
                    (*k, h.clone())
                };
                let frames = h.frames() as usize;
                let off = (x >> 20) as usize % frames;
                let n = ((x >> 40) as usize % 2_000).min(frames - off).max(1);
                let mut out = vec![0.0; n];
                s.read(h.block(), off as u32, &mut out).unwrap();
                let want: Vec<f32> = (off..off + n).map(|i| sample_at(k, i)).collect();
                assert_eq!(bits(&out), bits(&want), "block {k} at {off}");
                reads += 1;
            }
            done_tx.send(reads).unwrap();
        }));
    }
    let writer = {
        let (s, blocks) = (s.clone(), blocks.clone());
        std::thread::spawn(move || {
            for k in 8..400 {
                let h = s.append(&block_samples(k, 1 + (k * 977) % BLOCK_FRAMES)).unwrap();
                blocks.lock().unwrap().push((k, h));
            }
        })
    };
    writer.join().unwrap();
    stop.store(true, Ordering::Relaxed);
    let mut total = 0;
    for _ in 0..8 {
        total += done_rx.recv_timeout(Duration::from_secs(120)).expect("a reader hung (deadlock?)");
    }
    for t in threads {
        t.join().unwrap();
    }
    assert!(total >= 1_600);
    assert!(s.packs().len() > 3, "the writer crossed pack rollovers while readers read");
}
