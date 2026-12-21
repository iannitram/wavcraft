//! N1.5: the same steps through the real window code (`WaveApp::control_request`, on eframe's
//! headless creation context, as issue366_tests.rs builds it) and through `Headless`, then the
//! two saved files compared sample for sample.
//!
//! Hook-up, in apps/wavcraft/src/app.rs: `#[cfg(test)] #[path = "n1_parity_tests.rs"] mod n1_parity_tests;`

use super::*;

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;

#[path = "n1_parity_tests/parity.rs"]
mod parity;

/// Frames in the source file.
pub(super) const FRAMES: usize = 10_000;

/// The four steps between OPEN and SAVE (six in all). Each answer must start with OK.
pub(super) const STEPS: [&str; 4] = ["SELECT 1000 2000", "ACTION edit.delete", "SELECT 0 500", "EFFECT invert"];

/// A folder for one test, removed when it ends. Declare it before the window.
pub(super) struct Scratch(pub(super) PathBuf);

impl Scratch {
    /// Creates a unique scratch directory for a single test run.
    pub(super) fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-n1-parity-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Two channels of distinct, deterministic 16-bit samples (never -32768, so inverting is exact).
pub(super) fn source_samples() -> Vec<Vec<i32>> {
    let l = (0..FRAMES).map(|i| ((i * 7919) % 20_001) as i32 - 10_000).collect();
    let r = (0..FRAMES).map(|i| ((i * 104_729) % 20_011) as i32 - 10_005).collect();
    vec![l, r]
}

/// A plain PCM WAV, 16-bit, 48 kHz, interleaved.
pub(super) fn write_wav(path: &Path, channels: &[Vec<i32>]) {
    let ch = channels.len() as u16;
    let frames = channels[0].len();
    let data_len = (frames * usize::from(ch) * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&ch.to_le_bytes());
    out.extend_from_slice(&48_000u32.to_le_bytes());
    out.extend_from_slice(&(48_000 * u32::from(ch) * 2).to_le_bytes());
    out.extend_from_slice(&(ch * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for f in 0..frames {
        for c in channels {
            out.extend_from_slice(&(c[f] as i16).to_le_bytes());
        }
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// Every channel of the file at `path`, as 16-bit sample values, read by a fresh `Headless`.
pub(super) fn read_file(sessions: &Path, path: &Path) -> Vec<Vec<i32>> {
    let mut reader = Headless::new(sessions);
    assert_eq!(reader.answer_line(&format!("OPEN {}", path.display())), "OK");
    let doc = reader.document().expect("a document is open");
    (0..doc.channel_count())
        .map(|ch| {
            let mut buf = vec![0f32; doc.len_frames() as usize];
            let n = doc.read(ch, 0, &mut buf).expect("read a channel");
            assert_eq!(n, buf.len(), "a whole channel reads back");
            buf.iter().map(|v| (v * 32_768.0).round() as i32).collect()
        })
        .collect()
}

/// Constructs a headless `WaveApp` isolated in `scratch`.
pub(super) fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// One control line, as the channel's reader would run it.
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// Run frames until nothing is opening, saving or queued.
pub(super) fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.finish_saving(ui.ctx());
            app.pump_open_queue(ui.ctx());
        });
        output.textures_delta.clear();
        if app.opening.is_none() && app.saving.is_none() && app.open_queue.is_empty() && !app.open_after_save {
            return;
        }
        assert!(Instant::now() < deadline, "the window did not settle");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
