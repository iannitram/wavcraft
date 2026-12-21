//! Worker loop that drains the recording ring buffer into a [`TakeWriter`].

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::super::writer::TakeWriter;
use super::{HEADER_INTERVAL, Shared};

/// Drains `shared.ring` into `w` until `shared.stop` is set and the ring is empty, periodically
/// updating the file header and syncing on exit.
pub(super) fn write_loop(mut w: TakeWriter, shared: &Shared, stall: Duration) -> TakeWriter {
    let mut buf: Vec<f32> = Vec::new();
    let max_frames = 8_192;
    let mut last_header = Instant::now();
    let fail = |why: String| {
        if let Ok(mut e) = shared.error.lock() {
            e.get_or_insert(why);
        }
    };
    let began = Instant::now();
    while began.elapsed() < stall && !shared.stop.load(Ordering::Acquire) {
        std::thread::sleep(Duration::from_millis(2));
    }
    loop {
        // Read the stop flag first: whatever is queued before it was set is still drained.
        let stopping = shared.stop.load(Ordering::Acquire);
        buf.clear();
        let n = shared.ring.pop(&mut buf, max_frames);
        if n > 0 {
            let result = w.write_frames(&buf);
            shared.frames.store(w.frames(), Ordering::Relaxed);
            shared.file_bytes.store(w.file_bytes(), Ordering::Relaxed);
            if let Err(e) = result {
                fail(format!("writing the take stopped: {e}"));
                break;
            }
        }
        if last_header.elapsed() >= HEADER_INTERVAL {
            if let Err(e) = w.update_header() {
                fail(format!("updating the take's header failed: {e}"));
                break;
            }
            last_header = Instant::now();
        }
        if n == 0 {
            if stopping {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    match w.update_header() {
        Ok(()) => w.finish_clean(),
        Err(e) => fail(format!("finishing the take's header failed: {e}")),
    }
    w
}
