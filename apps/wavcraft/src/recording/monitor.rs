//! Software input monitoring for a running take (C025) and its null-sink drain thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use wavcraft_core::record::MonitorRing;

/// Software input monitoring for the take that is running (C025).
pub(super) struct Mon {
    pub(super) ring: Arc<MonitorRing>,
    pub(super) rate: u32,
    /// False when the output could not take it (`set_monitor_audible`).
    pub(super) audible: bool,
    /// With `WAVCRAFT_MONITOR_SINK=null`, a thread that drains the queue instead of the output
    /// device, so a scripted run hears nothing.
    pub(super) sink: Option<NullSink>,
}

/// Drains a [`MonitorRing`] in real time into nowhere.
pub(super) struct NullSink {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl NullSink {
    pub(super) fn spawn(ring: Arc<MonitorRing>) -> NullSink {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = std::thread::spawn(move || {
            let mut buf = vec![0.0f32; ring.capacity_frames() * ring.channels()];
            while !flag.load(Ordering::Relaxed) {
                let n = ring.waiting_frames();
                if n > 0 {
                    ring.pop_into(&mut buf[..n * ring.channels()]);
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        NullSink { stop, handle: Some(handle) }
    }
}

impl Drop for NullSink {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// What monitoring did during a take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct MonStats {
    pub(super) on: bool,
    pub(super) played: u64,
    pub(super) overflow: u64,
    pub(super) underrun: u64,
}

impl MonStats {
    pub(super) fn of(m: &Mon) -> MonStats {
        MonStats { on: m.audible, played: m.ring.played_frames(), overflow: m.ring.overflow_frames(), underrun: m.ring.underrun_frames() }
    }

    pub(super) fn fields(&self) -> String {
        format!(" mon={} mon_played={} mon_overflow={} mon_underrun={}", u8::from(self.on), self.played, self.overflow, self.underrun)
    }
}
