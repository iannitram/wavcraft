//! Streaming synthetic timing benchmark for Noise Reduction.

use std::f64::consts::TAU;
use std::path::Path;

use crate::rng::{DEFAULT_SEED, Rng};

use super::{NrSettings, nr_effect};

/// Builds a synthetic stereo 48 kHz file of 3600 s times `scale`, runs Noise Reduction at `s` on
/// all of it, and returns the seconds the run took. Building the file is not timed. The file is
/// written block by block (never whole in RAM) into a `nr-time` folder under `dir`, which the
/// caller removes. `scale` must be finite, at most 100, and give at least 4 s of audio.
pub fn nr_time(scale: f64, s: &NrSettings, dir: &Path) -> Result<f64, String> {
    use wavcraft_core::actions::Editor;
    use wavcraft_core::doc::history::History;
    use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
    use wavcraft_core::noise;
    use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

    if !scale.is_finite() || scale > 100.0 {
        return Err("the scale must be a finite number, at most 100".to_string());
    }
    let frames = (3600.0 * 48_000.0 * scale).round() as u64;
    if frames < 192_000 {
        return Err("the scale is too small: the file must be at least 4 s".to_string());
    }
    let store = Store::create_with(&dir.join("nr-time"), StoreOptions::default()).map_err(|e| e.to_string())?;
    let (mut left_rng, mut right_rng) = (Rng::new(DEFAULT_SEED, "nr-time-l"), Rng::new(DEFAULT_SEED, "nr-time-r"));
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut at = 0u64;
    while at < frames {
        let n = (frames - at).min(BLOCK_FRAMES as u64) as usize;
        let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for k in 0..n {
            let i = at + k as u64;
            let burst = if i >= 96_000 && ((i / 24_000) & 1) == 0 { 0.3 * (TAU * 1000.0 * i as f64 / 48_000.0).sin() } else { 0.0 };
            l.push((0.0367 * left_rng.signed() + burst) as f32);
            r.push((0.0367 * right_rng.signed() + burst) as f32);
        }
        left.push(Piece::whole(store.append(&l).map_err(|e| e.to_string())?).ok_or("empty block")?);
        right.push(Piece::whole(store.append(&r).map_err(|e| e.to_string())?).ok_or("empty block")?);
        at += n as u64;
    }
    let channels = vec![Channel::from_pieces(left), Channel::from_pieces(right)];
    let doc = DocState::new(store, channels, 48_000, SourceFormat::synthetic(48_000, 2)).map_err(|e| e.to_string())?;
    noise::set_current(noise::capture(&doc, 0..96_000)?);
    let (index, params) = nr_effect(s)?;
    let mut editor = Editor::new(History::new(doc, u64::MAX));
    let start = std::time::Instant::now();
    editor.run_effect(index, params, 0..0).map_err(|e| e.to_string())?;
    Ok(start.elapsed().as_secs_f64())
}
