//! L2.4 (locked): the Transcript panel draws the words wrapped in order, highlights the current
//! word, and runs the L2.3 `TRANSCRIPT click` logic when the pointer clicks a word. A click on
//! empty space changes nothing.
//!
//! These drive the real window through `control_request` and headless egui frames (the
//! issue1000_tests.rs pattern), so they compile before the panel is written and fail because the
//! Transcript panel is missing: today its tab is drawn, but its body draws no word, so no word
//! text shape is found.
//!
//! The tests do not fix how the panel lays its text out. A word is found wherever it was drawn: as
//! its own text run, or inside one wrapped paragraph (a single galley), a word's rectangle is
//! worked out from the glyph positions of the text run that holds it. How a word looks (highlight)
//! is read the same way: a filled rectangle under it, or a different colour, background or font.

use super::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wavcraft_core::transcript::{self, Transcript, Word};

#[path = "l2_4_panel_tests/click_and_wrap.rs"]
mod click_and_wrap;
#[path = "l2_4_panel_tests/geometry.rs"]
mod geometry;
#[path = "l2_4_panel_tests/select_and_drag.rs"]
mod select_and_drag;

use geometry::*;

const RATE: u32 = 48_000;
/// 5 s of near silence at 48 kHz: enough for every test fixture's last word.
const FRAMES: u32 = 5 * RATE;
const WINDOW: (f32, f32) = (1280.0, 720.0);

/// A 16-bit, 48 kHz mono WAV of near silence (samples of +-8 of full scale).
fn write_wav(path: &Path) {
    let data_len = FRAMES * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..FRAMES {
        let sample: i16 = if i % 2 == 0 { 8 } else { -8 };
        out.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// The transcript for `names`, one word every 12 000 frames from 48 000, each 6 000 frames long,
/// so each word has a gap before and after it.
fn transcript_of(names: &[&str]) -> Transcript {
    let words = names
        .iter()
        .enumerate()
        .map(|(k, name)| {
            let start = 48_000 + k as u64 * 12_000;
            Word { text: (*name).to_string(), start, end: start + 6_000 }
        })
        .collect();
    Transcript::new(RATE, words)
}

/// A scratch folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-l2-4-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A window with no settings or recent-files file, the standard layout and the default panels.
fn window(dir: &Path) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app.settings.layout_style = settings::LayoutStyle::Standard;
    app.settings.startup_view = settings::StartupView::Waveform;
    app.mtv.show = false;
    app.layout = Layout::default();
    app.panels = PanelSet::default();
    app
}

/// Run frames until the open and any queued opens have finished.
fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(60);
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
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One control line, then frames until the window settles.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    answer
}

/// The window with the near-silence WAV and its sidecar of `names` open, the Transcript panel in
/// front in the right dock.
fn opened(dir: &Path, names: &[&str]) -> WaveApp {
    let wav = dir.join("speech.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &transcript_of(names)).expect("write the sidecar");
    let mut app = window(dir);
    assert_eq!(ask(&mut app, &format!("OPEN {}", wav.display())), "OK");
    settle(&mut app);
    let state = ask(&mut app, "TRANSCRIPT state");
    assert!(state.starts_with(&format!("OK running=0 words={} first=", names.len())), "{state}");
    assert!(app.layout.activate("transcript"), "the Transcript panel is registered");
    app
}
