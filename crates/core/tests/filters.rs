//! Filters and EQ (f27, B056/B057/B060/B117): measured frequency response (a sine in, RMS out),
//! DC removal, filter memory across the 64 K-frame chunks of `replace_range`, and per channel.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use wavcraft_core::actions::{ActionId, Editor, by_name};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects;
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "filters/behavior.rs"]
mod behavior;
#[path = "filters/peq_ext.rs"]
mod peq_ext;
#[path = "filters/response.rs"]
mod response;

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-filters-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let doc = DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap();
    let mut e = Editor::new(History::new(doc, u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}

fn channel(e: &Editor, c: usize) -> Vec<f32> {
    let doc = e.history.current();
    let mut v = vec![f32::NAN; doc.len_frames() as usize];
    assert_eq!(doc.read(c, 0, &mut v).unwrap(), v.len());
    v
}

fn sine(freq: f64, frames: usize) -> Vec<f32> {
    (0..frames).map(|k| (0.5 * (2.0 * PI * freq * k as f64 / f64::from(RATE)).sin()) as f32).collect()
}

fn rms(v: &[f32]) -> f64 {
    (v.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
}

/// Run `id` with `args` over a whole mono sine of `freq` (2 s, so it crosses a chunk join) and
/// return the gain in dB, measured on the last second (after the filter has settled).
fn gain_at(id: &str, args: &str, freq: f64) -> f64 {
    let tmp = TempDir::new(&format!("{id}-{freq}"));
    let input = sine(freq, 2 * RATE as usize);
    let mut e = editor(&tmp.0, std::slice::from_ref(&input));
    run(&mut e, id, args, 0..input.len() as u64);
    let out = channel(&e, 0);
    let tail = RATE as usize..out.len();
    20.0 * (rms(&out[tail.clone()]) / rms(&input[tail])).log10()
}

fn index_of(id: &str) -> u16 {
    match by_name(&format!("effect.{id}")).expect("registered").id {
        ActionId::Effect(i) => i,
        other => panic!("{other:?}"),
    }
}

fn run(e: &mut Editor, id: &str, args: &str, range: std::ops::Range<u64>) {
    let effect = effects::find(id).unwrap();
    let p = effects::parse_params(effect, args).unwrap();
    e.run_effect(index_of(id), p, range).unwrap();
}

fn near(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: measured {got:.3} dB, expected {want:.3} dB (+/- {tol})");
}
