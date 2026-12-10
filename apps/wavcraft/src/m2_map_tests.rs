//! Tests for M2.4: the navigator paints each column of the Episode Map in its class colour
//! (silence, speech or loud, from `episode_map::columns`), and the `EPISODEMAP` control verb
//! reports how many columns each class has.
//!
//! `the_map_shows_markers` is M2.5: the same map with the markers of the open document drawn on it
//! (a tick at `episode_map::pin_x` for a point, a span at `episode_map::span_x` for a range), and
//! `EPISODEMAP` reporting `markers=` and `ticks=`.
//!
//! The test runs on the headless window (`WaveApp::new` on eframe's headless creation context)
//! with the silent output: a subprocess receives `WAVCRAFT_NO_AUDIO=1` before its threads start,
//! so the test never plays through a real device.
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;

/// A folder for one test, removed when it ends. Declare it before the window, so the window (and
/// its session store inside) is dropped first.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-m2.4-{}-{name}", std::process::id()));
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

/// The window as the program builds it, with its session folder in `scratch`. Its settings file and
/// recent-files list are cut loose at once, so nothing a test does is written to the user's own.
fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    assert!(app.sessions.path.starts_with(&scratch.0), "the window's sessions are in the scratch folder, not {}", app.sessions.path.display());
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// One control line, as the channel's reader would run it.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// A `key=value` field of a control answer.
fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// Run frames until nothing is opening, saving or queued.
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
        assert!(Instant::now() < deadline, "the open did not settle");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A mono 16-bit 48 kHz WAV of 3 s: 1 s of digital silence, 1 s of a 1 kHz tone at -20 dBFS and
/// 1 s of a 1 kHz tone at -3 dBFS.
fn write_three_second_wav(path: &Path) {
    const RATE: u32 = 48_000;
    let frames = 3 * RATE;
    let data = frames * 2;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for n in 0..frames {
        let db = match n / RATE {
            0 => None,
            1 => Some(-20.0_f64),
            _ => Some(-3.0_f64),
        };
        let sample = db.map_or(0.0, |db| {
            let phase = 2.0 * std::f64::consts::PI * 1_000.0 * f64::from(n) / f64::from(RATE);
            10f64.powf(db / 20.0) * phase.sin()
        });
        let v = (sample * 32_767.0).round() as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).expect("a WAV file");
}

/// The step's case: open the 3 s file, draw one frame of the window (the navigator paints the
/// map), then ask EPISODEMAP. It answers with the columns of the strip, and silence, speech and
/// loud each hold one third of them, within 1.
#[test]
fn the_map_classes_silence_speech_and_loud() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        let status = Command::new(std::env::current_exe().expect("the test executable"))
            .args(["--exact", "app::m2_map_tests::the_map_classes_silence_speech_and_loud", "--nocapture"])
            .env("WAVCRAFT_NO_AUDIO", "1")
            .status()
            .expect("run the headless map test with silent output");
        assert!(status.success(), "the headless map test passed");
        return;
    }
    let scratch = Scratch::new("classes");
    let wav = scratch.0.join("three-seconds.wav");
    write_three_second_wav(&wav);
    let mut app = a_window(&scratch);
    assert!(app.player.info().test_sink, "the silent output is in use");
    let ctx = app.ctx.clone();
    app.open(wav, &ctx);
    settle(&mut app);
    assert_eq!(app.doc.as_ref().map(|d| d.frames()), Some(3 * 48_000), "the file is 3 s");

    // One frame of the window, on a 1400 x 800 screen: the navigator paints the whole file.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.navigator(ui));
    output.textures_delta.clear();

    let answer = ask(&mut app, "EPISODEMAP");
    assert!(answer.starts_with("OK "), "EPISODEMAP answers OK: {answer}");
    let cols: usize = field(&answer, "cols").parse().expect("cols is a count");
    assert!(cols > 0, "the strip has columns: {answer}");
    let third = cols as f64 / 3.0;
    for class in ["silence", "speech", "loud"] {
        let n: usize = field(&answer, class).parse().expect("a class count");
        assert!((n as f64 - third).abs() <= 1.0, "{class} is one third of {cols} columns (within 1): {answer}");
    }
}

/// The M2.5 case: the same 3 s file with a point marker at 0.5 s and one at 2.0 s. The navigator
/// paints a tick for each, and `EPISODEMAP` answers `markers=2` and the two ticks in thousandths of
/// the strip — 167 and 667 — each within 1.
#[test]
fn the_map_shows_markers() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        let status = Command::new(std::env::current_exe().expect("the test executable"))
            .args(["--exact", "app::m2_map_tests::the_map_shows_markers", "--nocapture"])
            .env("WAVCRAFT_NO_AUDIO", "1")
            .status()
            .expect("run the headless map test with silent output");
        assert!(status.success(), "the headless map test passed");
        return;
    }
    let scratch = Scratch::new("markers");
    let wav = scratch.0.join("three-seconds.wav");
    write_three_second_wav(&wav);
    let mut app = a_window(&scratch);
    assert!(app.player.info().test_sink, "the silent output is in use");
    let ctx = app.ctx.clone();
    app.open(wav, &ctx);
    settle(&mut app);
    assert_eq!(app.doc.as_ref().map(|d| d.frames()), Some(3 * 48_000), "the file is 3 s");

    // Add Marker on an empty selection is a point: one at 0.5 s and one at 2.0 s of the 3 s file.
    for at in [24_000_usize, 96_000] {
        app.selection = Selection { anchor: at, head: at };
        app.run_action(ActionId::MarkerAdd, &ctx).expect("a point marker");
    }
    let markers = app.editor.as_ref().map(|e| e.history.current().markers().len());
    assert_eq!(markers, Some(2), "the document has the two markers");

    // One frame of the window, on a 1400 x 800 screen: the navigator paints the map and its markers.
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.navigator(ui));
    output.textures_delta.clear();

    let answer = ask(&mut app, "EPISODEMAP");
    assert!(answer.starts_with("OK "), "EPISODEMAP answers OK: {answer}");
    assert_eq!(field(&answer, "markers").parse(), Ok(2), "EPISODEMAP counts the markers: {answer}");
    let ticks: Vec<i64> = field(&answer, "ticks").split(',').filter(|t| !t.is_empty()).map(|t| t.parse().expect("a tick")).collect();
    assert_eq!(ticks.len(), 2, "each point marker has a tick: {answer}");
    for (tick, want) in ticks.iter().zip([167_i64, 667]) {
        assert!((tick - want).abs() <= 1, "a tick at {tick} thousandths of the strip (want {want}): {answer}");
    }
}

/// A mono 16-bit 48 kHz WAV of 15 s. With `silence_5_to_10` the file is a 1 kHz tone at -20 dBFS
/// for 5 s, digital silence for 5 s and the tone again for 5 s; without it the tone runs throughout.
fn write_fifteen_second_wav(path: &Path, silence_5_to_10: bool) {
    const RATE: u32 = 48_000;
    let frames = 15 * RATE;
    let data = frames * 2;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for n in 0..frames {
        let silent = silence_5_to_10 && (5 * RATE..10 * RATE).contains(&n);
        let sample = if silent {
            0.0
        } else {
            let phase = 2.0 * std::f64::consts::PI * 1_000.0 * f64::from(n) / f64::from(RATE);
            10f64.powf(-20.0 / 20.0) * phase.sin()
        };
        let v = (sample * 32_767.0).round() as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).expect("a WAV file");
}

/// Frames until the running Episode Check has finished, so `EPISODEMAP` sees its report.
fn check_until_done(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.pump_open_queue(ui.ctx());
            app.check_run.poll();
        });
        output.textures_delta.clear();
        if ask(app, "CHECK state").starts_with("OK running=0 progress=100 ") {
            return;
        }
        assert!(Instant::now() < deadline, "the Episode Check did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One frame of the navigator, on a 1400 x 800 screen: the Episode Map is painted and its pins
/// are recorded for `EPISODEMAP`.
fn draw_map(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 800.0));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| app.navigator(ui));
    output.textures_delta.clear();
}

/// `a-b` span fields of a control answer, in thousandths of the strip.
fn spans(answer: &str) -> Vec<(i64, i64)> {
    field(answer, "pin_spans")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let (a, b) = s.split_once('-').expect("a start-end pin span");
            (a.parse().expect("a start"), b.parse().expect("an end"))
        })
        .collect()
}

/// The M2.7 case: on a 15 s file with digital silence from 5 s to 10 s, Episode Check reports one
/// Dead air warning, the navigator draws it as one pin at `span_x`, and `EPISODEMAP` answers
/// `pins=1` with the pin span 333-667 in thousandths of the strip (within 1).
///
/// Before any check runs there is no report, so `pins=0`; a file with no finding also has `pins=0`,
/// so a stub that always answers one constant count fails.
#[test]
fn the_map_shows_finding_pins() {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() != Some(std::ffi::OsStr::new("1")) {
        let status = Command::new(std::env::current_exe().expect("the test executable"))
            .args(["--exact", "app::m2_map_tests::the_map_shows_finding_pins", "--nocapture"])
            .env("WAVCRAFT_NO_AUDIO", "1")
            .status()
            .expect("run the headless map test with silent output");
        assert!(status.success(), "the headless map test passed");
        return;
    }
    let scratch = Scratch::new("pins");
    let wav = scratch.0.join("fifteen-seconds.wav");
    write_fifteen_second_wav(&wav, true);
    let mut app = a_window(&scratch);
    assert!(app.player.info().test_sink, "the silent output is in use");
    let ctx = app.ctx.clone();
    app.open(wav, &ctx);
    settle(&mut app);
    assert_eq!(app.doc.as_ref().map(|d| d.frames()), Some(15 * 48_000), "the file is 15 s");

    // Before any check runs there is no report, so no pins.
    draw_map(&mut app);
    let before = ask(&mut app, "EPISODEMAP");
    assert!(before.starts_with("OK "), "EPISODEMAP answers OK: {before}");
    assert_eq!(field(&before, "pins").parse::<usize>(), Ok(0), "no pins before a check: {before}");
    assert!(spans(&before).is_empty(), "no pin spans before a check: {before}");

    // Episode Check finds the digital silence from 5 s to 10 s: one Dead air warning.
    assert_eq!(ask(&mut app, "CHECK run"), "OK");
    check_until_done(&mut app);
    assert!(ask(&mut app, "CHECK state").contains(" findings=1 "), "the check finds one thing");
    let list = ask(&mut app, "CHECK list");
    assert!(list.starts_with("OK rows=1 0,Dead air,240000,"), "the finding is Dead air from 5 s: {list}");

    // One frame of the navigator draws that finding as one pin at its span, 333-667.
    draw_map(&mut app);
    let after = ask(&mut app, "EPISODEMAP");
    assert_eq!(field(&after, "pins").parse::<usize>(), Ok(1), "one finding pin: {after}");
    let pin_spans = spans(&after);
    assert_eq!(pin_spans.len(), 1, "each pin has one span: {after}");
    let (start, end) = pin_spans[0];
    assert!((start - 333).abs() <= 1, "the pin starts at 333 thousandths (got {start}): {after}");
    assert!((end - 667).abs() <= 1, "the pin ends at 667 thousandths (got {end}): {after}");

    // A file with nothing to report has no pins, so `pins=0` is really a count.
    let clean = scratch.0.join("clean.wav");
    write_fifteen_second_wav(&clean, false);
    app.open(clean, &ctx);
    settle(&mut app);
    assert_eq!(ask(&mut app, "CHECK run"), "OK");
    check_until_done(&mut app);
    assert!(ask(&mut app, "CHECK state").contains(" findings=0 "), "a clean file has no findings");
    draw_map(&mut app);
    let clean_answer = ask(&mut app, "EPISODEMAP");
    assert_eq!(field(&clean_answer, "pins").parse::<usize>(), Ok(0), "no findings, no pins: {clean_answer}");
    assert!(spans(&clean_answer).is_empty(), "no findings, no pin spans: {clean_answer}");
}
