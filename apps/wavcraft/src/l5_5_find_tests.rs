//! L5.5 (#1667): the Transcript panel's search — a search box opened by Ctrl+F, matches
//! highlighted, and next and previous moving the cursor to the match's first word; and the
//! control command `TRANSCRIPT find <text>`, which reports the match count.
//!
//! Driven through the real window's `control_request` and headless egui frames, the way
//! l2_4_panel_tests.rs does, so they compile before the search is written and fail because it
//! is missing: today `TRANSCRIPT find` answers the usage `ERR` line, `KEY Ctrl+F`, `KEY Ctrl+G`
//! and `KEY Ctrl+Shift+G` answer `ERR ... is not available now`, and the panel highlights no
//! match.
//!
//! The fixture is the issue's Verify one: "the" at word starts 48000, 240000 and 480000, plus
//! "cat" and "dog", which do not match "the", so a highlight test can tell match from
//! non-match, and "the dog" is a two-word match for the first-word test.

use super::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wavcraft_core::transcript::{self, Transcript, Word};

/// Sample rate shared by all transcript-search test fixtures.
pub(super) const RATE: u32 = 48_000;
/// 12 s of near silence at 48 kHz: enough for every test fixture's last word (frame 492000).
pub(super) const FRAMES: u32 = 12 * RATE;
/// Headless window size used when rendering the Transcript panel.
pub(super) const WINDOW: (f32, f32) = (1280.0, 720.0);

/// The fixture's words: "the" at the issue's Verify word starts, each 12000 frames long, and two
/// words that do not match the query.
pub(super) fn fixture() -> Transcript {
    let word = |text: &str, start: u64| Word { text: (*text).to_string(), start, end: start + 12_000 };
    Transcript::new(RATE, vec![word("the", 48_000), word("cat", 108_000), word("the", 240_000), word("dog", 300_000), word("the", 480_000)])
}

/// A 16-bit, 48 kHz mono WAV of near silence (samples of +-8 of full scale), `FRAMES` long.
pub(super) fn write_wav(path: &Path) {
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

/// A scratch folder for one test.
pub(super) fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-l5-5-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// A window with no settings or recent-files file, the standard layout and the default panels.
pub(super) fn window(dir: &Path) -> WaveApp {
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
pub(super) fn settle(app: &mut WaveApp) {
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
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    answer
}

/// The fixture open, the Transcript panel in front in the right dock.
pub(super) fn opened(dir: &Path) -> WaveApp {
    let wav = dir.join("speech.wav");
    write_wav(&wav);
    transcript::save_beside(&wav, &fixture()).expect("write the sidecar");
    let mut app = window(dir);
    assert_eq!(ask(&mut app, &format!("OPEN {}", wav.display())), "OK");
    settle(&mut app);
    let state = ask(&mut app, "TRANSCRIPT state");
    assert!(state.starts_with("OK running=0 words=5 first=48000-60000"), "{state}");
    assert!(app.layout.activate("transcript"), "the Transcript panel is registered");
    app
}

/// True when `answer` holds the space-separated token `token` (so `matches=3` is not
/// `matches=30`).
pub(super) fn has_token(answer: &str, token: &str) -> bool {
    answer.split_whitespace().any(|t| t == token)
}

#[path = "l5_5_find_tests/cursor_tests.rs"]
mod cursor_tests;
#[path = "l5_5_find_tests/highlight_tests.rs"]
mod highlight_tests;
#[path = "l5_5_find_tests/panel_queries.rs"]
mod panel_queries;
