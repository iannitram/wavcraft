//! Sequential read, random read, and huge-file counter checks for `wavcraft-store-bench`.

use std::process::ExitCode;
use std::time::Instant;

use wavcraft_core::DocState;
use wavcraft_testkit::{HUGE_FRAMES, Rng, huge_counter};

use crate::{fail, gb, memory};

const CHUNK: usize = 65_536;
const RANDOM_READS: usize = 10_000;
const RANDOM_LEN: usize = 4_096;

/// Measures two full sequential 64K-frame passes with the block cache cleared before each pass.
pub(crate) fn run_sequential(doc: &DocState) -> Result<(), ExitCode> {
    let (frames, channels) = (doc.len_frames(), doc.channel_count());
    let mut buf = vec![0.0f32; CHUNK];
    for run in ["first (block cache cleared)", "second (block cache cleared again)"] {
        doc.store().clear_cache();
        let t = Instant::now();
        let mut sum = 0.0f64;
        for ch in 0..channels {
            let mut at = 0u64;
            while at < frames {
                let n = match doc.read(ch, at, &mut buf) {
                    Ok(n) => n,
                    Err(e) => return Err(fail(&format!("read: {e}"))),
                };
                sum += buf.iter().take(n).map(|v| f64::from(*v)).sum::<f64>();
                at += n as u64;
            }
        }
        let s = t.elapsed().as_secs_f64();
        println!(
            "sequential read, {run}: {:.0} ms ({:.2} GB/s of f32; checksum {:.3}); working set {}",
            s * 1000.0,
            (frames * channels as u64 * 4) as f64 / 1e9 / s.max(1e-9),
            std::hint::black_box(sum),
            gb(memory::read().now)
        );
    }
    Ok(())
}

/// Measures 10,000 random 4,096-frame reads and prints latency percentiles and cache hit counts.
pub(crate) fn run_random(doc: &DocState, cache_mb: u64) -> Result<(), ExitCode> {
    let (frames, channels) = (doc.len_frames(), doc.channel_count());
    let mut rng = Rng::new(3, "store-bench");
    let mut out = vec![0.0f32; RANDOM_LEN];
    let mut times = Vec::with_capacity(RANDOM_READS);
    let before = doc.store().cache_stats();
    for _ in 0..RANDOM_READS {
        let ch = rng.below(channels as u64) as usize;
        let start = rng.below(frames.saturating_sub(RANDOM_LEN as u64).max(1));
        let t = Instant::now();
        if let Err(e) = doc.read(ch, start, &mut out) {
            return Err(fail(&format!("random read: {e}")));
        }
        times.push(t.elapsed().as_secs_f64() * 1e6);
        std::hint::black_box(&out);
    }
    times.sort_by(f64::total_cmp);
    let pick = |q: f64| times.get(((times.len() - 1) as f64 * q) as usize).copied().unwrap_or(0.0);
    let st = doc.store().cache_stats();
    println!(
        "{RANDOM_READS} random {RANDOM_LEN}-frame reads, cache {cache_mb} MB: median {:.1} us, p90 {:.1} us, p99 {:.1} us, worst {:.1} us; hits {} misses {}",
        pick(0.5),
        pick(0.9),
        pick(0.99),
        pick(1.0),
        st.hits - before.hits,
        st.misses - before.misses
    );
    println!("cache: {st:?}");
    Ok(())
}

/// Checks the huge kit file's frame length and embedded sample counter at four positions.
pub(crate) fn verify_huge(doc: &DocState) {
    let frames = doc.len_frames();
    println!("expected {HUGE_FRAMES} frames: {}", if frames == HUGE_FRAMES { "right" } else { "WRONG" });
    let mut bad = 0;
    for at in [0, 1 << 24, frames / 2, frames.saturating_sub(1_000)] {
        let mut v = vec![0.0f32; 1_000];
        let n = doc.read(1, at, &mut v).unwrap_or(0);
        bad += v.iter().take(n).enumerate().filter(|(i, x)| **x * 8_388_608.0 != huge_counter(at + *i as u64) as f32).count();
    }
    println!("counter check at four places incl. the last 1,000 frames: {bad} wrong samples");
}
