//! Noise Reduction with a high Spectral Decay must not restart its gain state at chunk edges:
//! the output of steady noise is the same however the range is cut into chunks.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use wavcraft_core::doc::edit::{ChannelMask, Crossfades};
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, RunContext};
use wavcraft_core::noise::{self, NoisePrint};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

const RATE: u32 = 48_000;
const SIGMA: f32 = 0.05;

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Deterministic white noise (xorshift), standard deviation [`SIGMA`].
fn noise_samples(frames: usize) -> Vec<f32> {
    let mut x = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1u64 << 53) as f64
    };
    (0..frames).map(|_| (f64::from(SIGMA) * 12f64.sqrt() * (next() - 0.5)) as f32).collect()
}

fn run_in_chunks(doc: &DocState, params: &[f64], input: &[f32], chunk: usize) -> Vec<f32> {
    let nr = effects::find("noise_reduction").unwrap();
    let ctx = RunContext { doc, range: 0..input.len() as u64, channels: vec![0], sample_rate: RATE };
    let mut run = nr.begin(params, &ctx).unwrap().unwrap();
    let mut out = vec![0.0f32; input.len()];
    for (i, (x, y)) in input.chunks(chunk).zip(out.chunks_mut(chunk)).enumerate() {
        run.process((i * chunk) as u64, &[x], &mut [y]).unwrap();
    }
    out
}

#[test]
fn high_spectral_decay_is_the_same_for_every_block_size() {
    let dir = TempDir(std::env::temp_dir().join(format!("wavcraft-nr-edges-{}", std::process::id())));
    std::fs::create_dir_all(&dir.0).unwrap();
    let frames = 4 * BLOCK_FRAMES + 1234;
    let x = noise_samples(frames);
    let store = Store::create_with(&dir.0, StoreOptions::default()).unwrap();
    let channel = Channel::from_pieces(x.chunks(BLOCK_FRAMES).map(|b| Piece::whole(store.append(b).unwrap()).unwrap()));
    let doc = DocState::new(store, vec![channel], RATE, SourceFormat::synthetic(RATE, 1)).unwrap();
    // A print half as loud as the noise: many bins rise above the threshold now and then, so
    // the spectral decay holds their gain up across many frames.
    noise::set_current(NoisePrint { sample_rate: RATE, density: vec![vec![SIGMA * 0.45; 2049]], frames: 1 });
    let nr = effects::find("noise_reduction").unwrap();
    let params = effects::parse_params(nr, "reduce_db=40 reduction=100 decay=100 smoothing_time=100").unwrap();
    let whole = run_in_chunks(&doc, &params, &x, frames);

    let cancel = AtomicBool::new(false);
    let edit = effects::apply(nr, &params, &doc, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    let mut applied = vec![0.0f32; frames];
    assert_eq!(edit.state.read(0, 0, &mut applied).unwrap(), frames);

    let rms = |v: &[f32]| (v.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
    for edge in (1..4).map(|i| i * BLOCK_FRAMES) {
        let after = edge..edge + 4096;
        let db = 20.0 * (rms(&applied[after.clone()]) / rms(&whole[after])).log10();
        assert!(db.abs() < 0.01, "level after the edge at {edge} is off by {db:.3} dB");
    }
    for (name, got) in [("applied", applied), ("1000", run_in_chunks(&doc, &params, &x, 1000)), ("30011", run_in_chunks(&doc, &params, &x, 30_011))] {
        let worst = got.iter().zip(&whole).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(worst < 1e-6, "{name}: worst sample difference {worst}");
    }
}
