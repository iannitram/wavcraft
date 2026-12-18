//! Real-time silent transport for headless runs without an audio device.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use soundcraft_mix::{MixEngine, main_channels};
use soundcraft_model::time::Samples;

use super::PlaybackSession;

/// The block the silent transport renders at a time (frames).
pub const SILENT_BLOCK: usize = 512;

struct Shared {
    position: AtomicI64,
    playing: AtomicBool,
    /// Set by `play`: the start position and a fresh clock reference.
    restart: AtomicBool,
    /// Set by `update_session`: hot-swap the session snapshot without resetting the playhead clock.
    swap_live: AtomicBool,
    quit: AtomicBool,
}

/// A transport with no audio device: see the module docs.
pub struct SilentPlayer {
    shared: Arc<Shared>,
    snapshot: Arc<Mutex<Arc<PlaybackSession>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl SilentPlayer {
    /// Create a `SilentPlayer` backed by `ps` and spawn its real-time background clock thread.
    pub fn new(ps: Arc<PlaybackSession>) -> SilentPlayer {
        let shared = Arc::new(Shared {
            position: AtomicI64::new(0),
            playing: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            swap_live: AtomicBool::new(false),
            quit: AtomicBool::new(false),
        });
        let snapshot = Arc::new(Mutex::new(ps));
        let (sh, sn) = (Arc::clone(&shared), Arc::clone(&snapshot));
        let thread = std::thread::Builder::new().name("wavcraft-silent-clock".into()).spawn(move || run(&sh, &sn)).ok();
        SilentPlayer { shared, snapshot, thread }
    }

    /// Replace the session being played (takes effect at the next `play`).
    pub fn set_session(&self, ps: Arc<PlaybackSession>) {
        *self.snapshot.lock().unwrap_or_else(PoisonError::into_inner) = ps;
    }

    /// Hot-swap the session snapshot immediately while playing without resetting the playhead.
    pub fn update_session(&self, ps: Arc<PlaybackSession>) {
        *self.snapshot.lock().unwrap_or_else(PoisonError::into_inner) = ps;
        self.shared.swap_live.store(true, Ordering::SeqCst);
    }

    /// Start or restart real-time silent playback from `from` (clamped to non-negative session frames).
    pub fn play(&self, from: Samples) {
        self.shared.position.store(from.max(0), Ordering::SeqCst);
        self.shared.restart.store(true, Ordering::SeqCst);
        self.shared.playing.store(true, Ordering::SeqCst);
    }

    /// Pause silent playback, freezing the playhead at its current frame.
    pub fn stop(&self) {
        self.shared.playing.store(false, Ordering::SeqCst);
    }

    /// Return the current playhead position in session frames.
    pub fn position(&self) -> Samples {
        self.shared.position.load(Ordering::SeqCst)
    }

    /// Return `true` while the silent transport is actively advancing.
    pub fn is_playing(&self) -> bool {
        self.shared.playing.load(Ordering::SeqCst)
    }
}

impl Drop for SilentPlayer {
    /// Signal the background clock thread to exit and join it cleanly.
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Background render loop for [`SilentPlayer`]: steps the mix engine at real-time pace without
/// opening an audio device or marking this mutex-locking thread as a real-time audio thread.
fn run(sh: &Shared, snapshot: &Mutex<Arc<PlaybackSession>>) {
    let mut ps = Arc::clone(&snapshot.lock().unwrap_or_else(PoisonError::into_inner));
    let mut engine_rate = ps.rate();
    let mut engine = MixEngine::new(engine_rate as f32, SILENT_BLOCK);
    let mut out: Vec<Vec<f32>> = vec![vec![0.0; SILENT_BLOCK]; main_channels(&ps.session).max(2)];
    let (mut origin, mut t0, mut done) = (0_i64, Instant::now(), 0_i64);
    while !sh.quit.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(5));
        if !sh.playing.load(Ordering::SeqCst) {
            continue;
        }
        if sh.restart.swap(false, Ordering::SeqCst) {
            sh.swap_live.store(false, Ordering::SeqCst);
            ps = Arc::clone(&snapshot.lock().unwrap_or_else(PoisonError::into_inner));
            let rate = ps.rate();
            if rate != engine_rate {
                engine = MixEngine::new(rate as f32, SILENT_BLOCK);
                engine_rate = rate;
            }
            let ch = main_channels(&ps.session).max(2);
            if out.len() != ch {
                out.resize_with(ch, || vec![0.0; SILENT_BLOCK]);
            }
            for plane in &mut out {
                plane.fill(0.0);
            }
            origin = sh.position.load(Ordering::SeqCst);
            t0 = Instant::now();
            done = 0;
        } else if sh.swap_live.swap(false, Ordering::SeqCst) {
            ps = Arc::clone(&snapshot.lock().unwrap_or_else(PoisonError::into_inner));
            let rate = ps.rate();
            if rate != engine_rate {
                engine = MixEngine::new(rate as f32, SILENT_BLOCK);
                engine_rate = rate;
            }
            let ch = main_channels(&ps.session).max(2);
            if out.len() != ch {
                out.resize_with(ch, || vec![0.0; SILENT_BLOCK]);
            }
        }
        let due = (t0.elapsed().as_secs_f64() * f64::from(ps.rate())) as i64;
        while done + (SILENT_BLOCK as i64) <= due && sh.playing.load(Ordering::SeqCst) {
            engine.render(&ps.session, origin + done, SILENT_BLOCK, &mut out);
            done += SILENT_BLOCK as i64;
            sh.position.store(origin + done, Ordering::SeqCst);
        }
    }
}
