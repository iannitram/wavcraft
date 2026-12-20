//! Stretch to fit a duration (roadmap B112): work out the stretch ratio that turns a selection
//! of `current` frames into a chosen target length, check it against the limits
//! [`timepitch::stretch_pitch`](super::stretch_pitch) supports, and apply it to a sample buffer
//! through that function.
//!
//! Ratio = target length / current length. `stretch_pitch` accepts 0.1 to 10 ([`SUPPORTED`]).
//! The stretch rounds its output length to the nearest frame (`offline::scaled_len`), so the
//! result has exactly the target's frame count; [`TOLERANCE_FRAMES`] is the documented slack.
//! Core only: no dialog or menu.

use std::sync::atomic::AtomicBool;

use super::stretch_pitch;
use crate::doc::edit::{Crossfades, EditError};
use crate::doc::{Channel, DocState, Piece, SourceFormat};
use crate::store::BLOCK_FRAMES;
use crate::store::Store;

mod types;

pub use types::{FitError, FitLimits, SUPPORTED, TOLERANCE_FRAMES, Target};

/// The target as a whole frame count at `sample_rate`.
pub fn target_frames(target: Target, sample_rate: u32) -> Result<u64, FitError> {
    match target {
        Target::Frames(frames) => {
            if frames == 0 {
                return Err(FitError::BadTarget("target is zero".to_string()));
            }
            Ok(frames)
        }
        Target::Seconds(seconds) => {
            if seconds.is_nan() || seconds.is_infinite() || seconds <= 0.0 {
                return Err(FitError::BadTarget(format!("invalid seconds: {seconds}")));
            }
            if sample_rate == 0 {
                return Err(FitError::BadTarget("sample rate is zero".to_string()));
            }
            let f = (seconds * f64::from(sample_rate)).round();
            if f < 1.0 || f >= u64::MAX as f64 {
                return Err(FitError::BadTarget(format!("target rounds to invalid frames for seconds: {seconds}")));
            }
            Ok(f as u64)
        }
    }
}

/// The stretch ratio (target / current) for a selection of `current_frames`, checked against
/// `limits` (narrowed to [`SUPPORTED`]).
pub fn fit_ratio(current_frames: u64, target: Target, sample_rate: u32, limits: FitLimits) -> Result<f64, FitError> {
    if current_frames == 0 {
        return Err(FitError::ZeroCurrent);
    }
    if !(limits.min.is_finite() && limits.max.is_finite() && limits.min > 0.0 && limits.min <= limits.max) {
        return Err(FitError::InvalidLimits);
    }
    let frames = target_frames(target, sample_rate)?;
    let lo = limits.min.max(SUPPORTED.min);
    let hi = limits.max.min(SUPPORTED.max);
    if lo > hi {
        return Err(FitError::InvalidLimits);
    }
    let ratio = frames as f64 / current_frames as f64;
    if ratio < lo || ratio > hi {
        return Err(FitError::OutOfRange { ratio, min: lo, max: hi });
    }
    Ok(ratio)
}

/// Stretch `samples` (one `Vec` per channel, all one length) to the target duration through
/// `stretch_pitch` (pitch kept). `store` holds the scratch blocks. The result has the target's
/// frame count within [`TOLERANCE_FRAMES`].
pub fn stretch_to_duration(
    store: &Store,
    sample_rate: u32,
    samples: &[Vec<f32>],
    target: Target,
    limits: FitLimits,
    cancel: &AtomicBool,
) -> Result<Vec<Vec<f32>>, FitError> {
    if samples.is_empty() {
        return Err(FitError::BadInput("no channels".to_string()));
    }
    let len = samples[0].len();
    for channel in samples.iter() {
        if channel.len() != len {
            return Err(FitError::BadInput("channels have different lengths".to_string()));
        }
    }
    let ratio = fit_ratio(len as u64, target, sample_rate, limits)?;

    let mut chans: Vec<Channel> = Vec::new();
    for c in samples {
        let mut ch = Channel::new();
        for part in c.chunks(BLOCK_FRAMES) {
            let block = store.append(part).map_err(|e| FitError::Stretch(e.to_string()))?;
            if let Some(p) = Piece::whole(block) {
                ch.push_merged(p);
            }
        }
        chans.push(ch);
    }

    let n = u16::try_from(samples.len()).unwrap_or(u16::MAX);
    let doc =
        DocState::new(store.clone(), chans, sample_rate, SourceFormat::synthetic(sample_rate, n)).map_err(|e| FitError::Stretch(e.to_string()))?;

    let edit = match stretch_pitch(&doc, 0..len as u64, ratio, 0.0, Crossfades::NONE, cancel) {
        Ok(e) => e,
        Err(EditError::Cancelled) => return Err(FitError::Cancelled),
        Err(e) => return Err(FitError::Stretch(e.to_string())),
    };

    let mut out = Vec::new();
    for c in 0..edit.state.channel_count() {
        let mut v = vec![0.0f32; edit.state.len_frames() as usize];
        let got = edit.state.read(c, 0, &mut v).map_err(|e| FitError::Stretch(e.to_string()))?;
        v.truncate(got);
        out.push(v);
    }

    Ok(out)
}
