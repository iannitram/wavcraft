//! Read-ahead ring playback rendering and generation-guarded playhead commit.

use std::sync::atomic::Ordering;

use cpal::Sample as _;
use wavcraft_core::transport;

use super::super::state::Shared;
use super::frame::{MetronomeParams, add_click, write_frame};
use super::monitor::mix_monitor;

/// Fill one device buffer and return its playback snapshot's playing flag. Runs on the audio thread.
pub(in crate::player) fn render<T: cpal::Sample + cpal::FromSample<f32>>(shared: &Shared, out: &mut [T], channels: usize, device_rate: f64) -> bool
where
    f32: cpal::FromSample<T>,
{
    let playing = render_with(shared, out, channels, device_rate, || {}, || {});
    mix_monitor(shared, out, channels);
    playing
}

/// Fill one device buffer from the read-ahead ring and commit the advanced playhead if the
/// generation is still current. Runs on the audio thread using `try_lock` only; returns early
/// with silence when `channels == 0` or `device_rate` is non-positive or non-finite.
pub(in crate::player) fn render_with<T: cpal::Sample + cpal::FromSample<f32>, F: FnOnce(), G: FnOnce()>(
    shared: &Shared,
    out: &mut [T],
    channels: usize,
    device_rate: f64,
    before_commit: F,
    after_check: G,
) -> bool
where
    f32: cpal::FromSample<T>,
{
    let silence = T::from_sample(0.0f32);
    if channels == 0 || !device_rate.is_finite() || device_rate <= 0.0 {
        out.iter_mut().for_each(|s| *s = silence);
        return false;
    }
    let Ok(state) = shared.state.try_lock() else {
        out.iter_mut().for_each(|s| *s = silence);
        return false;
    };
    let playback = *state;
    drop(state);
    out.iter_mut().for_each(|s| *s = silence);
    // A play sounds only once the read-ahead thread has primed the ring for its generation.
    if !playback.playing || shared.muted.load(Ordering::Relaxed) || shared.ready_generation.load(Ordering::Acquire) != playback.generation {
        return playback.playing;
    }
    let file_channels = shared.channels.load(Ordering::Acquire) as usize;
    let rate = shared.rate.load(Ordering::Acquire);
    if file_channels == 0 || rate == 0 {
        return playback.playing;
    }
    let Ok(map) = shared.map.try_lock() else { return playback.playing };
    let Ok(downmix) = shared.downmix.try_lock().map(|d| *d) else { return playback.playing };
    let step = f64::from(rate) / device_rate * playback.speed;
    let clicks_guard = shared.clicks.try_lock().ok();
    let metro = MetronomeParams::new(shared, clicks_guard.as_deref().and_then(Option::as_ref), playback.origin, rate, device_rate);
    let end = playback.end;
    let last = end.ceil().max(0.0) as u64;
    let mut pos = playback.pos.max(0.0);
    let mut lead = playback.lead;
    let mut filled = shared.filled_to.load(Ordering::Acquire);
    let origin = shared.origin.load(Ordering::Acquire);
    let sample = |frame: u64, c: usize| shared.ring.get(Shared::slot(frame, c)).map_or(0.0, |v| f32::from_bits(v.load(Ordering::Relaxed)));
    // The sinc resampler, when one is parked for exactly this (file rate, device rate) pair. A busy
    // lock or a stale pair (a rebuild is on its way) falls back to linear interpolation.
    let parked = shared.resampler.try_lock().ok();
    // The kernel is for normal speed; shuttle and scrub speeds interpolate linearly.
    let sinc = parked
        .as_deref()
        .and_then(|p| p.as_deref())
        .filter(|r| playback.speed == 1.0 && r.in_rate() == rate && f64::from(r.out_rate()) == device_rate && !r.is_identity());
    let fade = transport::GRAIN_FADE_SECS * f64::from(rate);
    // The sinc kernel's end of the play, as a signed frame (an unbounded loop has none).
    let last_k = last.min(i64::MAX as u64) as i64;
    let reach = sinc.map_or(0, |r| r.half_width().ceil() as u64);
    let mut finished = false;
    for frame in out.chunks_mut(channels) {
        if lead > 0.0 {
            // The count-in (C201): clicks only, while the playhead waits at the start.
            add_click(frame, metro.click_at(pos - lead));
            lead -= step;
            continue;
        }
        if pos >= end {
            finished = true;
            break;
        }
        let i = pos as u64;
        // This frame and the next, or what the kernel reaches (unless the play ends first), must be in the ring.
        let need = i.saturating_add(2).saturating_add(reach).min(last);
        if filled < need {
            filled = shared.filled_to.load(Ordering::Acquire);
            if filled < need {
                shared.underruns.fetch_add(1, Ordering::Relaxed);
                break;
            }
        }
        let frac = (pos - i as f64) as f32;
        // A scrub grain fades in and out; the file frame it is at follows from the play order.
        let gain = if playback.grain {
            let at = if playback.rev { playback.from - (pos - playback.from) } else { pos };
            transport::grain_gain(at, playback.plan.start, playback.plan.end, fade)
        } else {
            1.0
        };
        let interp = |c: usize| {
            if let Some(r) = sinc {
                // Frames before this play's start and at or past its end are silence.
                return gain * r.sample_with(pos, |k| if k < origin as i64 || k >= last_k { 0.0 } else { sample(k as u64, c) });
            }
            let a = sample(i, c);
            let b = if i.saturating_add(1) < last { sample(i.saturating_add(1), c) } else { a };
            gain * (a + (b - a) * frac)
        };
        write_frame(frame, channels, file_channels, &map, &downmix, interp);
        add_click(frame, metro.click_at(pos));
        pos += step;
    }
    before_commit();
    let Ok(mut state) = shared.state.try_lock() else { return playback.playing };
    if state.generation == playback.generation {
        // Test seam: keep the state lock held so a concurrent restart applies after this commit.
        after_check();
        if finished {
            state.playing = false;
        }
        state.pos = pos;
        state.lead = lead;
    }
    playback.playing
}
