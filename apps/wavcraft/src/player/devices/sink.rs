//! Silent real-time test sink (`WAVCRAFT_NO_AUDIO=1`) for driving playback without a sound card.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use wavcraft_core::rack::RackProcessor;

use super::super::callback::device_callback;
use super::super::state::Shared;

/// True under `WAVCRAFT_NO_AUDIO=1`: no sound card, a silent real-time sink instead.
pub(in super::super) fn no_audio() -> bool {
    std::env::var("WAVCRAFT_NO_AUDIO").is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false"))
}

/// The name of the silent test sink after `changes` simulated device changes: the first open is
/// "test sink (no audio)", and each change after it adds its count (f48, #997).
pub(in super::super) fn test_sink_name(changes: u32) -> String {
    match changes {
        0 => "test sink (no audio)".to_string(),
        n => format!("test sink (no audio) {n}"),
    }
}

pub(in super::super) const SINK_CHANNELS: usize = 2;
/// Frames the sink asks the callback for at a time (10 ms at 48 kHz).
pub(in super::super) const SINK_BUFFER: usize = 480;

/// A thread that plays the part of the audio device: it runs the same callback at real-time speed
/// into nowhere. The rate is 48 kHz unless `WAVCRAFT_NO_AUDIO_RATE` says otherwise.
pub(in super::super) struct Sink {
    pub(in super::super) rate: u32,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Sink {
    pub(in super::super) fn start(shared: &Arc<Shared>) -> Sink {
        let rate = std::env::var("WAVCRAFT_NO_AUDIO_RATE")
            .ok()
            .and_then(|v| v.trim().parse::<u32>().ok())
            .filter(|r| (8_000..=768_000).contains(r))
            .unwrap_or(48_000);
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, shared) = (Arc::clone(&stop), Arc::clone(shared));
        let thread = std::thread::Builder::new()
            .name("wavcraft-test-sink".to_string())
            .spawn(move || {
                let mut rack: Option<Box<RackProcessor>> = None;
                let mut out = vec![0.0f32; SINK_BUFFER * SINK_CHANNELS];
                let period = Duration::from_secs_f64(SINK_BUFFER as f64 / f64::from(rate));
                let mut next = Instant::now();
                while !flag.load(Ordering::Relaxed) {
                    device_callback(&shared, &mut out, SINK_CHANNELS, f64::from(rate), &mut rack);
                    next += period;
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                }
            })
            .ok();
        Sink { rate, stop, thread }
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
