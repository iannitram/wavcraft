//! Per-frame channel routing, multichannel fold-down and metronome click mixing.

use std::sync::atomic::Ordering;

use cpal::Sample as _;
use wavcraft_core::chanmap::ChannelMap;

use super::super::state::{ClickSounds, Downmix, Shared};

/// Snapshot of the metronome grid (C201) for one audio callback buffer.
/// Stateless: the click sounding at a grid position follows from the position itself, so a seek,
/// a loop or a new play needs no reset. The grid is play-order frames from `origin`; during a
/// count-in `pos - lead` runs over the lead-in's beats.
pub(super) struct MetronomeParams<'a> {
    clicks: Option<&'a ClickSounds>,
    origin: f64,
    beat: f64,
    numerator: u64,
    volume: f32,
    rate: u32,
    device_rate: f64,
}

impl<'a> MetronomeParams<'a> {
    pub(super) fn new(shared: &Shared, clicks: Option<&'a ClickSounds>, origin: f64, rate: u32, device_rate: f64) -> Self {
        let beat = f64::from_bits(shared.metro_beat_secs.load(Ordering::Relaxed)) * f64::from(rate);
        let numerator = u64::from(shared.metro_numerator.load(Ordering::Relaxed).max(1));
        let volume = f32::from_bits(shared.metro_volume.load(Ordering::Relaxed));
        let clicks = clicks.filter(|_| shared.metro_on.load(Ordering::Relaxed) && beat > 0.0);
        Self { clicks, origin, beat, numerator, volume, rate, device_rate }
    }

    pub(super) fn click_at(&self, v: f64) -> f32 {
        let Some(c) = self.clicks else { return 0.0 };
        let since = v - self.origin;
        if since < 0.0 {
            return 0.0;
        }
        let n = (since / self.beat).floor();
        let into = (since - n * self.beat).max(0.0) * self.device_rate / f64::from(self.rate);
        let sound = if (n as u64).is_multiple_of(self.numerator) { &c.accent } else { &c.normal };
        sound.get(into as usize).map_or(0.0, |s| s * self.volume)
    }
}

/// Add a click (see [`MetronomeParams::click_at`]) to the first two channels of one device frame,
/// the same on both. Never allocates.
pub(super) fn add_click<T: cpal::Sample + cpal::FromSample<f32>>(frame: &mut [T], click: f32)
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

/// Write one interpolated frame to the output device channels using the active channel map,
/// multichannel downmix table, or stereo/mono fold-down.
pub(super) fn write_frame<T, F>(frame: &mut [T], channels: usize, file_channels: usize, map: &ChannelMap, downmix: &Downmix, interp: F)
where
    T: cpal::Sample + cpal::FromSample<f32>,
    F: Fn(usize) -> f32,
{
    if !map.is_default() {
        // An explicit map: each device channel plays the document channels mapped to it
        // (summed), and nothing else.
        for (c, slot) in frame.iter_mut().enumerate() {
            let sum: f32 = map.sources(c).filter(|src| *src < file_channels).map(&interp).sum();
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
        let sum: f32 = (0..file_channels).map(&interp).sum();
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
}
