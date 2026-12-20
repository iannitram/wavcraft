//! Conversion quality encoding and sinc resampler rebuilding.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wavcraft_core::resample::{Quality, Resampler};

use super::ring::RING_MARGIN;
use super::shared::Shared;

pub(in crate::player) fn quality_code(q: Quality) -> u8 {
    u8::from(q == Quality::High)
}

/// Build the resampler for the current document rate, device rate and quality, and park it for the
/// callback. None when no conversion is needed or the kernel is wider than the ring's margin.
pub(in crate::player) fn rebuild_resampler(shared: &Shared) {
    let (doc, device) = (shared.rate.load(Ordering::Acquire), shared.device_rate.load(Ordering::Acquire));
    let new = (doc != 0 && device != 0 && doc != device)
        .then(|| Resampler::new(doc, device, shared.quality()))
        .filter(|r| r.half_width() + 1.0 < RING_MARGIN as f64)
        .map(Arc::new);
    let old = std::mem::replace(&mut *shared.resampler.lock().unwrap_or_else(|e| e.into_inner()), new);
    drop(old);
}
