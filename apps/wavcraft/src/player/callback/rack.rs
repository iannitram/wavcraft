//! Effects Rack mailbox handoff and lock-free in-place block processing for the audio callback.

use std::sync::atomic::Ordering;

use cpal::Sample as _;
use wavcraft_core::rack::{MAX_BLOCK, RackConfig, RackProcessor};

use super::super::state::Shared;

/// Build and park the rack for an output. An inactive configuration removes the rack.
pub(in crate::player) fn park_rack(shared: &Shared, config: &RackConfig, channels: usize, rate: u32) -> Result<(), String> {
    let new = if config.is_active() { Some(Box::new(RackProcessor::new(config, channels.min(2), rate)?)) } else { None };
    let mut slot = shared.rack_mailbox.lock().map_err(|e| format!("could not park Effects Rack: {e}"))?;
    *slot = new;
    shared.rack_new.store(true, Ordering::Release);
    Ok(())
}

/// Pick up a rack the UI parked in the mailbox (see [`Shared::rack_mailbox`]). Never blocks.
pub(in crate::player) fn take_rack(shared: &Shared, rack: &mut Option<Box<RackProcessor>>) {
    if shared.rack_new.load(Ordering::Acquire)
        && let Ok(mut parked) = shared.rack_mailbox.try_lock()
    {
        std::mem::swap(&mut *parked, rack);
        shared.rack_new.store(false, Ordering::Release);
    }
}

/// Consume a pending "a play began" flag (#931): reset the running rack once, without locking or
/// allocating. Returns whether this call consumed the flag.
pub(in crate::player) fn take_rack_reset(shared: &Shared, rack: &mut Option<Box<RackProcessor>>) -> bool {
    if !shared.rack_reset.swap(false, Ordering::AcqRel) {
        return false;
    }
    if let Some(r) = rack.as_mut() {
        r.reset();
    }
    true
}

/// Run the rack over one device buffer in place, in chunks of at most [`MAX_BLOCK`] frames. No
/// allocation: the rack's own buffers hold each chunk. Channels beyond the rack's are untouched,
/// and `channels == 0` returns early.
pub(in crate::player) fn run_rack<T>(rack: &mut RackProcessor, out: &mut [T], channels: usize)
where
    T: cpal::Sample + cpal::FromSample<f32>,
    f32: cpal::FromSample<T>,
{
    if channels == 0 {
        return;
    }
    let rack_channels = rack.channels().min(channels);
    for chunk in out.chunks_mut(channels * MAX_BLOCK) {
        let n = chunk.len() / channels;
        for c in 0..rack_channels {
            for (f, slot) in rack.chunk_in(c).iter_mut().take(n).enumerate() {
                *slot = f32::from_sample(chunk[f * channels + c]);
            }
        }
        rack.run_chunk(n);
        for c in 0..rack_channels {
            for (f, v) in rack.chunk_out(c).iter().take(n).enumerate() {
                chunk[f * channels + c] = T::from_sample(*v);
            }
        }
    }
}
