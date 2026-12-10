//! K3.7 (locked): `CHECK pin <n>` and a pointer click on a finding pin drawn on the Episode Map
//! do exactly what `CHECK click <n>` does: select that finding's range (the row of `CHECK list`),
//! set it as the checked row and start playing. `<n>` is the row index of `CHECK list`.
//!
//! These run on the headless window with the silent output: each test re-runs itself in a child
//! process with `WAVCRAFT_NO_AUDIO=1`, as k3_4_check_nav_tests.rs does, so nothing plays through a
//! real device.
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;

const RATE: u32 = 48_000;
/// 12 s at 48 kHz.
const FRAMES: u32 = 12 * RATE;
/// The four rows `CHECK list` gives for the test file: a Clipping and a True peak row per clip.
const ROWS: &str = "OK rows=4 0,Clipping,144000,144480;1,True peak,144000,144480;2,Clipping,432000,432480;3,True peak,432000,432480";
/// The Episode Map as the navigator paints it in the click tests: a 1400 x 800 screen.
const MAP_W: f32 = 1400.0;
const MAP_H: f32 = 800.0;

/// True when this is the parent run: it ran `name` in a child with the silent output, and the
/// caller returns.
fn ran_in_silent_child(name: &str) -> bool {
    if std::env::var_os("WAVCRAFT_NO_AUDIO").as_deref() == Some(std::ffi::OsStr::new("1")) {
        return false;
    }
    let status = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", &format!("app::k3_7_pin_tests::{name}"), "--nocapture"])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .status()
        .expect("run the test with silent output");
    assert!(status.success(), "{name} failed with silent output");
    true
}

/// A 16-bit 48 kHz stereo WAV, 12 s of a quiet sawtooth, the left channel at full scale for
/// 480 frames at 3.0 s (144000) and at 9.0 s (432000).
fn write_wav(path: &Path) {
    let data_len = FRAMES * 4;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    for part in [&b"RIFF"[..], &(36 + data_len).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &2u16.to_le_bytes()] {
        out.extend_from_slice(part);
    }
    for part in [&RATE.to_le_bytes()[..], &(RATE * 4).to_le_bytes(), &4u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &data_len.to_le_bytes()] {
        out.extend_from_slice(part);
    }
    for i in 0..FRAMES {
        let base = (5000.0 * (f64::from(i % 97) / 48.0 - 1.0)) as i16;
        let clipped = (144_000..144_480).contains(&i) || (432_000..432_480).contains(&i);
        out.extend_from_slice(&(if clipped { 32767 } else { base }).to_le_bytes());
        out.extend_from_slice(&base.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-k3-7-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// Run frames (opening, the check's poll) until `done` or 60 s.
fn frames_until(app: &mut WaveApp, done: impl Fn(&mut WaveApp) -> bool) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.pump_open_queue(ui.ctx());
            app.check_run.poll();
        });
        output.textures_delta.clear();
        if done(app) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    app.control_request(line, &ctx)
}

/// The test file open in the silent window, not yet checked.
fn opened(dir: &Path) -> WaveApp {
    let wav = dir.join("clips.wav");
    write_wav(&wav);
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    (app.settings_path, app.recent_path) = (None, None);
    assert!(app.player.info().test_sink, "the silent output is in use");
    assert_eq!(ask(&mut app, &format!("OPEN {}", wav.display())), "OK");
    frames_until(&mut app, |a| a.opening.is_none());
    app
}

/// The test file open and checked, with the four rows of `ROWS`.
fn checked(dir: &Path) -> WaveApp {
    let mut app = opened(dir);
    assert_eq!(ask(&mut app, "CHECK run"), "OK");
    frames_until(&mut app, |a| ask(a, "CHECK state").starts_with("OK running=0 progress=100 "));
    assert_eq!(ask(&mut app, "CHECK list"), ROWS);
    app
}

/// A `key=value` field of a control answer.
fn field(answer: &str, key: &str) -> String {
    let prefix = format!("{key}=");
    answer.split_whitespace().find_map(|w| w.strip_prefix(&prefix)).unwrap_or("?").to_string()
}

/// The selection of the open document as `start-end`, from STATE.
fn selection(app: &mut WaveApp) -> String {
    let state = ask(app, "STATE");
    field(&state, "selection")
}

/// The rows of `CHECK list` as `(start, end)` frames, in order.
fn list_rows(app: &mut WaveApp) -> Vec<(u64, u64)> {
    let list = ask(app, "CHECK list");
    let rest = list.strip_prefix("OK rows=").unwrap_or_else(|| panic!("CHECK list answers with its rows: {list}"));
    let items = rest.split_once(' ').map_or("", |(_, items)| items);
    items
        .split(';')
        .filter(|row| !row.is_empty())
        .map(|row| {
            let mut fields = row.split(',');
            fields.next().expect("a row index");
            fields.next().expect("a kind");
            let start = fields.next().expect("a start").parse().expect("a start frame");
            let end = fields.next().expect("an end").parse().expect("an end frame");
            (start, end)
        })
        .collect()
}

/// The `CHECK list` rows (indices) whose range lands at the pin span `a-b`, thousandths of the
/// strip, for a file of `frames` frames (the same thousandths the navigator reports through
/// `EPISODEMAP`). The two rows of a clip share a range, so their pins share a span.
fn rows_for_span(rows: &[(u64, u64)], a: u64, b: u64, frames: f64) -> Vec<usize> {
    let thousandths = |frame: u64| (frame as f64 / frames * 1000.0).round() as u64;
    let found: Vec<usize> = (0..rows.len()).filter(|&i| thousandths(rows[i].0) == a && thousandths(rows[i].1) == b).collect();
    assert!(!found.is_empty(), "no CHECK list row matches the pin span {a}-{b}");
    found
}

/// The row `CHECK state` reports as the checked one (`-` for none).
fn checked_row(app: &mut WaveApp) -> String {
    field(&ask(app, "CHECK state"), "row")
}

/// Move the selection off every finding and stop playback, so the next pin has to set both.
fn reset(app: &mut WaveApp) {
    assert_eq!(ask(app, "SELECT 1000 2000"), "OK selection=1000-2000");
    let _ = ask(app, "PLAYBACK STOP");
    assert_eq!(field(&ask(app, "STATE"), "playing"), "0", "playback stopped before the pin");
}

/// The finding pins the navigator last drew, as `(start, end)` spans in thousandths of the strip.
fn pin_spans(app: &mut WaveApp) -> Vec<(u64, u64)> {
    let answer = ask(app, "EPISODEMAP");
    field(&answer, "pin_spans")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let (a, b) = s.split_once('-').expect("a start-end pin span");
            (a.parse().expect("a start"), b.parse().expect("an end"))
        })
        .collect()
}

/// One frame of the navigator on a 1400 x 800 screen, with `events`: the Episode Map and its pins
/// are painted as they are in the window.
fn map_frame(app: &mut WaveApp, events: Vec<egui::Event>) {
    let ctx = app.ctx.clone();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(MAP_W, MAP_H));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| app.navigator(ui));
    output.textures_delta.clear();
}

/// One frame that only paints the Episode Map, so `EPISODEMAP` sees the pins.
fn draw_map(app: &mut WaveApp) {
    map_frame(app, Vec::new());
}

/// The pointer events of a press or a release at `pos`.
fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
    ]
}

/// A real pointer click on the navigator at `pos`: a press frame then a release frame.
fn click_map(app: &mut WaveApp, pos: egui::Pos2) {
    map_frame(app, pointer(pos, true));
    map_frame(app, pointer(pos, false));
}

/// The y inside the navigator strip, between its top and bottom edges.
fn strip_y() -> f32 {
    theme::metrics().nav_height / 2.0
}

#[test]
fn check_pin_selects_every_row() {
    // Catches: CHECK pin not wired at all; an OK that leaves the selection alone; it selecting by
    // frame rather than by `CHECK list` row (the two rows of a clip share a range, so `row=` tells
    // them apart); and it skipping the rest of `CHECK click` (the checked row and playing).
    if ran_in_silent_child("check_pin_selects_every_row") {
        return;
    }
    let mut app = checked(&scratch("pin"));
    let rows = list_rows(&mut app);
    assert_eq!(rows.len(), 4, "the file gives the four rows of CHECK list");
    assert_eq!(rows, [(144_000, 144_480), (144_000, 144_480), (432_000, 432_480), (432_000, 432_480)], "the rows of ROWS");
    for (i, (start, end)) in rows.iter().enumerate() {
        reset(&mut app);
        let answer = ask(&mut app, &format!("CHECK pin {i}"));
        assert_eq!(answer, format!("OK selection={start}-{end} playing=1"), "CHECK pin {i} answers as CHECK click {i} does");
        assert_eq!(selection(&mut app), format!("{start}-{end}"), "the selection is row {i}'s range");
        assert_eq!(checked_row(&mut app), i.to_string(), "row {i} is the checked row");
        assert_eq!(field(&ask(&mut app, "STATE"), "playing"), "1", "CHECK pin {i} starts playing");
    }
}

#[test]
fn check_pin_refuses_without_a_finished_check_or_a_bad_row() {
    // guard: already true
    // Catches: a panic or a silent OK before a check has finished, and a row past the end moving
    // the selection.
    if ran_in_silent_child("check_pin_refuses_without_a_finished_check_or_a_bad_row") {
        return;
    }
    let mut app = opened(&scratch("pin-none"));
    assert!(ask(&mut app, "CHECK pin 0").starts_with("ERR"), "no finished check: no row to pin");
    assert!(ask(&mut app, "CHECK pin").starts_with("ERR"), "no row named is a refusal");
    let mut app = checked(&scratch("pin-bad"));
    assert_eq!(ask(&mut app, "SELECT 1000 2000"), "OK selection=1000-2000");
    assert!(ask(&mut app, "CHECK pin 999").starts_with("ERR"), "row 999 is past the last row");
    assert_eq!(selection(&mut app), "1000-2000", "a bad row leaves the selection alone");
}

#[test]
fn a_click_on_a_finding_pin_selects_its_range() {
    // Catches: a click on a finding pin scrolling the view instead of selecting the finding, and a
    // click that selects without the rest of `CHECK click` (the checked row and playing).
    if ran_in_silent_child("a_click_on_a_finding_pin_selects_its_range") {
        return;
    }
    let mut app = checked(&scratch("click-pin"));
    let frames = app.doc.as_ref().map(|d| d.frames()).expect("a document") as f64;
    draw_map(&mut app);
    let pins = pin_spans(&mut app);
    let rows = list_rows(&mut app);
    assert_eq!(pins.len(), 4, "each of the four findings is drawn as a pin");
    for (a, b) in &pins {
        let matching = rows_for_span(&rows, *a, *b, frames);
        let (start, end) = rows[matching[0]];
        reset(&mut app);
        let centre = (*a + *b) as f32 / 2.0 / 1000.0 * MAP_W;
        click_map(&mut app, egui::pos2(centre, strip_y()));
        assert_eq!(selection(&mut app), format!("{start}-{end}"), "a click on the pin at {a}-{b} selects its finding");
        let row = checked_row(&mut app);
        assert!(matching.iter().any(|i| i.to_string() == row), "the checked row {row} is one of the rows {matching:?} at {a}-{b}");
        assert_eq!(field(&ask(&mut app, "STATE"), "playing"), "1", "a click on the pin at {a}-{b} starts playing");
    }
}

#[test]
fn a_click_away_from_every_pin_only_scrolls_the_view() {
    // guard: already true
    // Catches: the map swallowing a click that is not on a pin (it must keep scrolling the view).
    if ran_in_silent_child("a_click_away_from_every_pin_only_scrolls_the_view") {
        return;
    }
    let mut app = checked(&scratch("scroll"));
    draw_map(&mut app);
    let pins = pin_spans(&mut app);
    assert!(!pins.is_empty(), "the findings are drawn as pins");
    let before_selection = selection(&mut app);
    let before_view = field(&ask(&mut app, "STATE"), "view");
    // Near the right edge: past every pin (the last ends well before it) and past the view handle.
    click_map(&mut app, egui::pos2(MAP_W * 0.95, strip_y()));
    let state = ask(&mut app, "STATE");
    assert_eq!(selection(&mut app), before_selection, "a click away from the pins leaves the selection alone");
    assert_ne!(field(&state, "view"), before_view, "the click scrolled the view: {before_view} -> {}", field(&state, "view"));
}
