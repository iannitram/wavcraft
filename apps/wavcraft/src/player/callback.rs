//! Real-time audio callback rendering, Effects Rack mailbox/processing, monitoring mix and level metering.

use std::sync::atomic::Ordering;

use cpal::Sample as _;
use wavcraft_core::rack::{MAX_BLOCK, RackConfig, RackProcessor};
use wavcraft_core::transport;

use super::state::Shared;

/// Add a click (see `click_at` in `render_with`) to the first two channels of one device frame, the
/// same on both. Never allocates.
fn add_click<T: cpal::Sample + cpal::FromSample<f32>>(frame: &mut [T], click: f32)
where
    f32: cpal::FromSample<T>,
{
    if click == 0.0 {
        return;
    }
    for slot in frame.iter_mut().take(2) {
        let mixed = cpal::Sample::to_sample::<f32>(*slot) + click;
        *slot = T::from_sample(mixed.clamp(-1.0, 1.0));
    }
}

/// One device buffer: render what plays, then run the Effects Rack over it. Runs on the audio thread
/// (the cpal callback, or the test sink's stand-in for it).
pub(super) fn device_callback<T>(shared: &Shared, out: &mut [T], channels: usize, device_rate: f64, rack: &mut Option<Box<RackProcessor>>)
where
    T: cpal::Sample + cpal::FromSample<f32>,
    f32: cpal::FromSample<T>,
{
    let was_playing = render(shared, out, channels, device_rate);
    take_rack(shared, rack);
    take_rack_reset(shared, rack);
    if let (true, Some(r)) = (was_playing, rack.as_mut()) {
        run_rack(r, out, channels);
    }
    // Levels follows the Effects Rack output: what you hear, like Audition.
    record_output_levels(shared, out, channels);
}

/// Record peaks and energy from the first two device channels into `shared.levels` (a mono device
/// feeds both meters). Ignores incomplete trailing frames and returns early when `channels == 0`.
pub(super) fn record_output_levels<T: cpal::Sample + cpal::FromSample<f32>>(shared: &Shared, out: &[T], channels: usize)
where
    f32: cpal::FromSample<T>,
{
    if channels == 0 {
        return;
    }
    let mut peak = [0.0f32; 2];
    let mut sum = [0.0f64; 2];
    let mut frames = 0u32;
    for frame in out.chunks_exact(channels) {
        let left = f32::from_sample(frame[0]);
        let right = if channels > 1 { f32::from_sample(frame[1]) } else { left };
        peak[0] = peak[0].max(left.abs());
        peak[1] = peak[1].max(right.abs());
        sum[0] += f64::from(left) * f64::from(left);
        sum[1] += f64::from(right) * f64::from(right);
        frames = frames.saturating_add(1);
    }
    shared.levels.record(0, peak[0]);
    shared.levels.record(1, peak[1]);
    shared.levels.record_energy(0, sum[0] as f32, frames);
    shared.levels.record_energy(1, sum[1] as f32, frames);
}

/// Build and park the rack for an output. An inactive configuration removes the rack.
pub(super) fn park_rack(shared: &Shared, config: &RackConfig, channels: usize, rate: u32) -> Result<(), String> {
    let new = if config.is_active() { Some(Box::new(RackProcessor::new(config, channels.min(2), rate)?)) } else { None };
    let mut slot = shared.rack_mailbox.lock().map_err(|e| format!("could not park Effects Rack: {e}"))?;
    *slot = new;
    shared.rack_new.store(true, Ordering::Release);
    Ok(())
}

/// Pick up a rack the UI parked in the mailbox (see [`Shared::rack_mailbox`]). Never blocks.
pub(super) fn take_rack(shared: &Shared, rack: &mut Option<Box<RackProcessor>>) {
    if shared.rack_new.load(Ordering::Acquire)
        && let Ok(mut parked) = shared.rack_mailbox.try_lock()
    {
        std::mem::swap(&mut *parked, rack);
        shared.rack_new.store(false, Ordering::Release);
    }
}

/// Consume a pending "a play began" flag (#931): reset the running rack once, without locking or
/// allocating. Returns whether this call consumed the flag.
pub(super) fn take_rack_reset(shared: &Shared, rack: &mut Option<Box<RackProcessor>>) -> bool {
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
pub(super) fn run_rack<T>(rack: &mut RackProcessor, out: &mut [T], channels: usize)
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

/// Fill one device buffer and return its playback snapshot's playing flag. Runs on the audio thread.
pub(super) fn render<T: cpal::Sample + cpal::FromSample<f32>>(shared: &Shared, out: &mut [T], channels: usize, device_rate: f64) -> bool
where
    f32: cpal::FromSample<T>,
{
    let playing = render_with(shared, out, channels, device_rate, || {}, || {});
    mix_monitor(shared, out, channels);
    playing
}

/// What output channel `c` of `out_channels` hears of one input frame: a mono input on every
/// output channel, otherwise channel for channel (a one-channel output gets the average).
pub(super) fn monitor_sample(input: &[f32], c: usize, out_channels: usize) -> f32 {
    match input.len() {
        0 => 0.0,
        1 => input[0],
        n if out_channels == 1 => input.iter().sum::<f32>() / n as f32,
        _ => input.get(c).copied().unwrap_or(0.0),
    }
}

/// Add the monitored input (C025) to `out`, which already holds the file's playback. Takes the
/// frames the ring has; the rest of the buffer hears silence from it. Never blocks, stack space only.
fn mix_monitor<T: cpal::Sample + cpal::FromSample<f32>>(shared: &Shared, out: &mut [T], channels: usize)
where
    f32: cpal::FromSample<T>,
{
    let Ok(guard) = shared.monitor.try_lock() else { return };
    let Some(ring) = guard.as_ref() else { return };
    let in_ch = ring.channels();
    let mut tmp = [0.0f32; 2048];
    if in_ch == 0 || in_ch > tmp.len() || channels == 0 {
        return;
    }
    let per_chunk = (tmp.len() / in_ch).max(1);
    for chunk in out.chunks_mut(per_chunk * channels) {
        let frames = chunk.len() / channels;
        let got = ring.pop_into(&mut tmp[..frames * in_ch]);
        for (f, frame) in chunk.chunks_mut(channels).take(got).enumerate() {
            let input = &tmp[f * in_ch..(f + 1) * in_ch];
            for (c, sample) in frame.iter_mut().enumerate() {
                let mixed = cpal::Sample::to_sample::<f32>(*sample) + monitor_sample(input, c, channels);
                *sample = T::from_sample(mixed.clamp(-1.0, 1.0));
            }
        }
    }
}

/// Fill one device buffer from the read-ahead ring and commit the advanced playhead if the
/// generation is still current. Runs on the audio thread using `try_lock` only; returns early
/// with silence when `channels == 0` or `device_rate` is non-positive or non-finite.
pub(super) fn render_with<T: cpal::Sample + cpal::FromSample<f32>, F: FnOnce(), G: FnOnce()>(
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
    // The metronome (C201): a click on each beat of the document's tempo, mixed into the output here
    // and nowhere else. Stateless: the click sounding at a grid position follows from the position
    // itself, so a seek, a loop or a new play needs no reset. The grid is play-order frames from
    // `playback.origin`; during a count-in `pos - lead` runs over the lead-in's beats.
    let clicks_guard = shared.clicks.try_lock().ok();
    let beat = f64::from_bits(shared.metro_beat_secs.load(Ordering::Relaxed)) * f64::from(rate);
    let numerator = u64::from(shared.metro_numerator.load(Ordering::Relaxed).max(1));
    let volume = f32::from_bits(shared.metro_volume.load(Ordering::Relaxed));
    let metro = match clicks_guard.as_deref().and_then(|c| c.as_ref()) {
        Some(c) if shared.metro_on.load(Ordering::Relaxed) && beat > 0.0 => Some(c),
        _ => None,
    };
    let click_at = |v: f64| -> f32 {
        let Some(c) = metro else { return 0.0 };
        let since = v - playback.origin;
        if since < 0.0 {
            return 0.0;
        }
        let n = (since / beat).floor();
        let into = (since - n * beat).max(0.0) * device_rate / f64::from(rate);
        let sound = if (n as u64).is_multiple_of(numerator) { &c.accent } else { &c.normal };
        sound.get(into as usize).map_or(0.0, |s| s * volume)
    };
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
            add_click(frame, click_at(pos - lead));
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
        if !map.is_default() {
            // An explicit map: each device channel plays the document channels mapped to it
            // (summed), and nothing else.
            for (c, slot) in frame.iter_mut().enumerate() {
                let sum: f32 = map.sources(c).filter(|src| *src < file_channels).map(interp).sum();
                *slot = T::from_sample(sum);
            }
        } else if file_channels > 2 {
            // Many channels fold to left and right by the layout's table (core::channels): 5.1 and
            // 7.1 properly, anything else its first two channels. The ring holds at most
            // RING_CHANNELS channels (`file_channels` is capped to it), so those are what fold.
            let (mut left, mut right) = (0.0f32, 0.0f32);
            for (c, g) in downmix.gains.iter().enumerate().take(file_channels) {
                if g[0] != 0.0 || g[1] != 0.0 {
                    let v = interp(c);
                    left += v * g[0];
                    right += v * g[1];
                }
            }
            if channels == 1 {
                if let Some(slot) = frame.first_mut() {
                    *slot = T::from_sample((left + right) * 0.5);
                }
            } else {
                for (c, slot) in frame.iter_mut().take(2).enumerate() {
                    *slot = T::from_sample(if c == 0 { left } else { right });
                }
            }
        } else if channels == 1 && file_channels > 1 {
            // A one-channel device gets the average of the file's channels, not just the left
            // one (a host-left, guest-right recording would lose the guest).
            let sum: f32 = (0..file_channels).map(interp).sum();
            if let Some(slot) = frame.first_mut() {
                *slot = T::from_sample(sum / file_channels as f32);
            }
        } else {
            for (c, slot) in frame.iter_mut().enumerate() {
                // Mono plays on both speakers; a stereo file leaves any further device channels silent.
                let source = if file_channels == 1 { 0 } else { c };
                if source >= file_channels || c >= file_channels.max(2) {
                    continue;
                }
                *slot = T::from_sample(interp(source));
            }
        }
        add_click(frame, click_at(pos));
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
