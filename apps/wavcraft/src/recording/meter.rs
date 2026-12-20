//! Per-frame recording telemetry: peak/clip metering, silence hint, disk space, and monitor handoff.

use std::sync::Arc;
use std::time::{Duration, Instant};

use wavcraft_core::record::MonitorRing;
use wavcraft_core::space::free_space;

use super::status::sample_clips;
use super::{Recording, mic_blocked_hint};

impl Recording {
    /// The silence hint for the take running now, given once: `Some` the first time
    /// [`mic_blocked_hint`] applies to it on `os`, then `None` for the rest of that take.
    pub fn take_hint(&mut self, os: &str) -> Option<String> {
        let a = self.active.as_mut()?;
        if a.hint_shown {
            return None;
        }
        let hint = mic_blocked_hint(os, a.recorder.status().frames, a.recorder.format().rate, a.top_peak)?;
        a.hint_shown = true;
        Some(hint)
    }

    /// The monitoring queue and its rate when the output should play it (not with the null sink).
    pub fn monitor_for_output(&self) -> Option<(Arc<MonitorRing>, u32)> {
        let m = self.active.as_ref()?.monitor.as_ref()?;
        (m.audible && m.sink.is_none()).then(|| (m.ring.clone(), m.rate))
    }

    /// The output could not take the monitor: say it is not heard.
    pub fn set_monitor_audible(&mut self, audible: bool) {
        if let Some(m) = self.active.as_mut().and_then(|a| a.monitor.as_mut()) {
            m.audible = audible;
        }
    }

    /// The input latency the device reported for the last take, if it did (C010).
    pub fn last_reported_latency_us(&self) -> Option<u64> {
        self.last_latency_us
    }

    /// Once per frame: the meter, the free space (once a second). Returns the writer's error
    /// when it stopped early (the caller then stops the take).
    pub fn refresh(&mut self) -> Option<String> {
        let a = self.active.as_mut()?;
        let p = a.ring.take_peak();
        a.peak = p.max(a.peak * 0.9);
        a.clipped |= sample_clips(p);
        a.top_peak = a.top_peak.max(p);
        let dropped = a.ring.dropped_frames();
        if dropped > a.logged_dropped && a.warn_at.elapsed() >= Duration::from_secs(1) {
            a.warn_at = Instant::now();
            let ms = dropped * 1000 / u64::from(a.recorder.format().rate.max(1));
            log::warn!(target: "wavcraft", "recording: {dropped} frames (about {ms} ms) lost so far because the disk fell behind; the take is kept");
            a.logged_dropped = dropped;
        }
        if a.free_at.elapsed() >= Duration::from_secs(1) {
            a.free = free_space(&a.dir);
            a.free_at = Instant::now();
        }
        if let Some(why) = a.lost.get() {
            return Some((*why).to_string());
        }
        a.recorder.status().error
    }

    /// The take's meter for the status readout: the newest peak (decaying, as `refresh` keeps it)
    /// and whether the take has clipped, which latches until the take ends. `None` with no take.
    pub fn meter(&self) -> Option<(f32, bool)> {
        self.active.as_ref().map(|a| (a.peak, a.clipped))
    }
}
