//! App-level tests for C4.4 (spectral band effect routing), C4.7 (GESTURE lasso + masked effect
//! routing) and I1.3 (Effects Rack default right-zone layout and `PANEL close rack`).

#[path = "c4_spectral_app_tests/spectral_effects.rs"]
mod spectral_effects;

pub(super) use super::*;
pub(super) use std::time::{Duration, Instant};
pub(super) use wavcraft_core::{AudioBuffer, Document};

pub(super) const RATE: u32 = 48_000;
pub(super) const FRAMES: usize = 240_000;

/// A scratch directory removed when the test completes.
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    /// Create a fresh scratch directory for the given test name.
    pub(super) fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-c4-i1-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    /// Remove the temporary scratch directory on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Construct a headless `WaveApp` backed by the given scratch directory.
pub(super) fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Execute one control line against `app`.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// Generate deterministic pink noise of length `frames`.
pub(super) fn pink(frames: usize, seed: u64) -> Vec<f32> {
    let mut x = seed.max(1);
    let (mut b0, mut b1, mut b2) = (0.0f64, 0.0f64, 0.0f64);
    (0..frames)
        .map(|_| {
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            let v = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
            let w = (v >> 11) as f64 / (1u64 << 52) as f64 - 1.0;
            b0 = 0.99765 * b0 + w * 0.0990460;
            b1 = 0.96300 * b1 + w * 0.2965164;
            b2 = 0.57000 * b2 + w * 0.5700000;
            ((b0 + b1 + b2 + w * 0.1848) * 0.25) as f32
        })
        .collect()
}

/// Build a 1 kHz sine tone summed with scaled pink noise.
pub(super) fn tone_in_pink() -> Vec<f32> {
    let mut noise = pink(FRAMES, 1);
    let rms = (noise.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / FRAMES as f64).sqrt();
    let k = 0.031623 / rms;
    for (i, v) in noise.iter_mut().enumerate() {
        let sine = 0.251189 * (std::f64::consts::TAU * 1000.0 * i as f64 / f64::from(RATE)).sin();
        *v = (f64::from(*v) * k + sine) as f32;
    }
    noise
}

/// Load `samples` as a mono document into `app` and wait for rebuild completion.
pub(super) fn load_tone(app: &mut WaveApp, samples: Vec<f32>) {
    let ctx = app.ctx.clone();
    let state = Document::from_buffer(AudioBuffer { sample_rate: RATE, channels: vec![samples] }).expect("doc").state;
    app.add_document(state, &ctx);
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.rebuilding.is_some() && Instant::now() < deadline {
        app.finish_rebuild();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(app.rebuilding.is_none());
}

/// Read all samples from channel 0 of the active document.
pub(super) fn read_all(app: &WaveApp) -> Vec<f32> {
    let doc = app.editor.as_ref().expect("editor").history.current();
    let mut out = vec![0.0f32; doc.len_frames() as usize];
    assert_eq!(doc.read(0, 0, &mut out).expect("read"), out.len());
    out
}
