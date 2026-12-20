//! Null-sink drain thread for headless software input monitoring (`WAVCRAFT_MONITOR_SINK=null`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use wavcraft_core::record::MonitorRing;

/// Drains a [`MonitorRing`] in real time into nowhere.
pub(in crate::recording) struct NullSink {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl NullSink {
    pub(in crate::recording) fn spawn(ring: Arc<MonitorRing>) -> NullSink {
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
