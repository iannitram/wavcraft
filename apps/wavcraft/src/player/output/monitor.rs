//! Output muting and live input-monitoring ring attachment.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use wavcraft_core::record::MonitorRing;

use crate::player::Player;

impl Player {
    /// Mute or unmute: while muted nothing starts, and a running play stops (a take is being recorded).
    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
        if muted {
            self.stop();
        }
    }

    /// Whether playback output is currently muted (for example while recording a take).
    pub fn is_muted(&self) -> bool {
        self.shared.muted.load(Ordering::Relaxed)
    }

    /// Hear `ring` (input at `rate` Hz) through the output (C025), or stop hearing it with `None`.
    /// Refused, with the reason, when there is no working output or its rate differs from the
    /// input's (no resampling here); the recording itself is not affected.
    pub fn set_monitor(&mut self, ring: Option<(Arc<MonitorRing>, u32)>) -> Result<(), String> {
        let Some((ring, rate)) = ring else {
            if let Ok(mut slot) = self.shared.monitor.lock() {
                *slot = None;
            }
            return Ok(());
        };
        if !self.has_output() || self.failed() {
            self.reopen();
        }
        if !self.has_output() {
            return Err(format!("input monitoring needs an output device: {}", self.error.as_deref().unwrap_or("none")));
        }
        let out = self.shared.device_rate.load(Ordering::Relaxed);
        if out != rate {
            return Err(format!("input monitoring needs the input and output at the same rate (input {rate} Hz, output {out} Hz)"));
        }
        if let Ok(mut slot) = self.shared.monitor.lock() {
            *slot = Some(ring);
        }
        Ok(())
    }
}
