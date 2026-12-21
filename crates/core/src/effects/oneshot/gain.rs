//! Gain-based one-shot effects: Amplify, peak analysis, Normalize, headroom, and guarded Amplify.

use std::ops::Range;

use soundcraft_dsp::offline;
use soundcraft_dsp::{db_to_gain, gain_to_db};

use super::never;
use crate::doc::DocState;
use crate::doc::edit::{ChannelMask, Crossfades, Edit, EditError, replace_range};

/// The settings the effects with a number keep between runs (set from the control channel).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectParams {
    /// Amplify: the gain in dB.
    pub amplify_db: f32,
    /// Normalize: the peak to reach, in dBFS.
    pub normalize_db: f32,
}

impl Default for EffectParams {
    /// Default Amplify (+3.0 dB) and Normalize (-1.0 dBFS) settings.
    fn default() -> Self {
        EffectParams { amplify_db: 3.0, normalize_db: -1.0 }
    }
}

/// The highest gain Amplify accepts (what `soundcraft-dsp` itself allows).
pub const MAX_GAIN_DB: f32 = 96.0;

/// Amplify: `db` of gain (negative attenuates). Nothing is clipped; samples may pass full scale.
pub fn amplify(doc: &DocState, range: Range<u64>, channels: ChannelMask, db: f32, xf: Crossfades) -> Result<Edit, EditError> {
    let db = if db.is_finite() { db.min(MAX_GAIN_DB) } else { 0.0 };
    replace_range(doc, range, channels, "Amplify", xf, &never(), |_at, ins, outs| {
        let mut bufs: Vec<Vec<f32>> = ins.iter().map(|i| i.to_vec()).collect();
        offline::gain(&mut bufs, db);
        for (o, b) in outs.iter_mut().zip(&bufs) {
            o.copy_from_slice(b);
        }
        Ok(())
    })
}

/// The loudest sample of `range` over the active channels, in a streaming pass.
pub fn peak(doc: &DocState, range: Range<u64>, channels: ChannelMask) -> Result<f32, EditError> {
    let mut buf = vec![0.0f32; crate::store::BLOCK_FRAMES];
    let mut peak = 0.0f32;
    for c in channels.active(doc.channel_count()) {
        let mut at = range.start;
        while at < range.end {
            let m = (range.end - at).min(buf.len() as u64) as usize;
            let got = doc.read(c, at, &mut buf[..m])?;
            peak = buf[..got].iter().filter(|v| v.is_finite()).fold(peak, |p, v| p.max(v.abs()));
            if got == 0 {
                break;
            }
            at += got as u64;
        }
    }
    Ok(peak)
}

/// Normalize: scale the selection so its loudest sample (over the active channels together)
/// reaches `target_db` dBFS. Silence is left alone: the result is no edit.
pub fn normalize(doc: &DocState, range: Range<u64>, channels: ChannelMask, target_db: f32, xf: Crossfades) -> Result<Edit, EditError> {
    let target = if target_db.is_finite() { target_db.clamp(-144.0, 24.0) } else { 0.0 };
    let p = peak(doc, range.clone(), channels)?;
    if p <= 0.0 {
        return Ok(Edit::noop(doc, "Normalize"));
    }
    let db = gain_to_db(db_to_gain(target) / p).min(MAX_GAIN_DB);
    replace_range(doc, range, channels, "Normalize", xf, &never(), |_at, ins, outs| {
        let mut bufs: Vec<Vec<f32>> = ins.iter().map(|i| i.to_vec()).collect();
        offline::gain(&mut bufs, db);
        for (o, b) in outs.iter_mut().zip(&bufs) {
            o.copy_from_slice(b);
        }
        Ok(())
    })
}

/// Headroom: the largest gain in dB that keeps the loudest sample of `range` (over the active
/// channels together) at or below `ceiling_db` dBFS. `None` for silence (any gain is safe). The
/// result is negative when the range already passes the ceiling, and never above [`MAX_GAIN_DB`].
pub fn headroom_db(doc: &DocState, range: Range<u64>, channels: ChannelMask, ceiling_db: f32) -> Result<Option<f32>, EditError> {
    let ceiling = if ceiling_db.is_finite() { ceiling_db.clamp(-144.0, 24.0) } else { 0.0 };
    let p = peak(doc, range, channels)?;
    if p <= 0.0 {
        return Ok(None);
    }
    let headroom = gain_to_db(db_to_gain(ceiling) / p).min(MAX_GAIN_DB);
    Ok(Some(headroom))
}

/// Amplify with a clip guard: `db` of gain, but never more than the headroom to `ceiling_db`
/// dBFS (a range already past the ceiling gets no boost, and is never attenuated by the guard).
/// Negative `db` always passes through. Returns the edit and the gain in dB actually applied.
pub fn amplify_guarded(
    doc: &DocState,
    range: Range<u64>,
    channels: ChannelMask,
    db: f32,
    ceiling_db: f32,
    xf: Crossfades,
) -> Result<(Edit, f32), EditError> {
    let db = if db.is_finite() { db.min(MAX_GAIN_DB) } else { 0.0 };
    let headroom = headroom_db(doc, range.clone(), channels, ceiling_db)?;
    let applied = match headroom {
        Some(h) => db.min(h.max(0.0)),
        None => db,
    };
    let edit = amplify(doc, range, channels, applied, xf)?;
    Ok((edit, applied))
}
