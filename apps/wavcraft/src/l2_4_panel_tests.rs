//! L2.4 (locked): the Transcript panel draws the words wrapped in order, highlights the current
//! word, and runs the L2.3 `TRANSCRIPT click` logic when the pointer clicks a word. A click on
//! empty space changes nothing.
//!
//! These drive the real window through `control_request` and headless egui frames (the
//! issue1000_tests.rs pattern), so they compile before the panel is written and fail because the
//! Transcript panel is missing: today its tab is drawn, but its body draws no word, so no word
//! text shape is found.
//!
//! A word's rectangle is the rectangle of the word's own text run. The panel is expected to lay
//! each word out as its own text run (as the Episode Check panel paints each row), which is what
//! makes a word clickable on its own.

use super::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use wavcraft_core::transcript::{self, Transcript, Word};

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

/// One real window frame: logic, then the window's UI with `events`.
fn frame(app: &mut WaveApp, events: Vec<egui::Event>) -> egui::FullOutput {
    let ctx = app.ctx.clone();
    let mut eframe_frame = eframe::Frame::_new_kittest();
    <WaveApp as eframe::App>::logic(app, &ctx, &mut eframe_frame);
    let mut output = ctx.run_ui(
        egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(WINDOW.0, WINDOW.1))), events, ..Default::default() },
        |ui| <WaveApp as eframe::App>::ui(app, ui, &mut eframe_frame),
    );
    output.textures_delta.clear();
    output
}

/// Pointer movement and a primary button press or release at `pos`.
fn pointer(pos: Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
    ]
}

/// A full click: press in one frame, release in the next.
fn click(app: &mut WaveApp, pos: Pos2) {
    let _ = frame(app, pointer(pos, true));
    let _ = frame(app, pointer(pos, false));
}

/// Every text run drawn in `output`, with its rectangle.
fn text_rects(output: &egui::FullOutput) -> Vec<(String, Rect)> {
    fn walk(shape: &egui::epaint::Shape, out: &mut Vec<(String, Rect)>) {
        match shape {
            egui::epaint::Shape::Text(text) => out.push((text.galley.text().to_string(), Rect::from_min_size(text.pos, text.galley.size()))),
            egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// Every filled rectangle drawn in `output`.
fn filled_rects(output: &egui::FullOutput) -> Vec<(Rect, Color32)> {
    fn walk(shape: &egui::epaint::Shape, out: &mut Vec<(Rect, Color32)>) {
        match shape {
            egui::epaint::Shape::Rect(rect) => out.push((rect.rect, rect.fill)),
            egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

/// The rectangle of `word`'s text run, as the Transcript panel drew it this frame.
fn word_rect(output: &egui::FullOutput, word: &str) -> Rect {
    let drawn: Vec<Rect> = text_rects(output).into_iter().filter(|(text, _)| text.trim() == word).map(|(_, rect)| rect).collect();
    assert_eq!(drawn.len(), 1, "the Transcript panel should draw the word {word:?} once, found {}", drawn.len());
    drawn[0]
}

/// The right dock's rectangle, as the last frame drew it.
fn right_zone(app: &WaveApp) -> Rect {
    app.zone_rects.iter().find(|(zone, _)| *zone == DockSide::Right).map(|(_, rect)| *rect).expect("the right dock is drawn")
}

/// A point in the Transcript panel below every word, so a click there is on empty space.
fn empty_point(app: &WaveApp, output: &egui::FullOutput, names: &[&str]) -> Pos2 {
    let zone = right_zone(app);
    let bottom = names.iter().map(|name| word_rect(output, name).bottom()).fold(f32::MIN, f32::max);
    let y = ((bottom + zone.bottom()) * 0.5).clamp(zone.top(), zone.bottom() - 1.0);
    let pos = pos2(zone.center().x, y);
    assert!(names.iter().all(|name| !word_rect(output, name).contains(pos)), "the empty-space point landed on a word");
    pos
}

#[test]
fn clicking_a_word_returns_its_index() {
    // The issue's Verify: a pointer click inside the second word's rectangle returns Some(1); a
    // click on empty space returns None. Here that is `current=1` and `current=-` in
    // `TRANSCRIPT state`, the L2.3 observable of the same click.
    let dir = scratch("word");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    let output = frame(&mut app, vec![]);

    // Catches: a click on empty space being taken for a word (current would stop being None).
    assert!(ask(&mut app, "TRANSCRIPT state").ends_with(" current=-"), "the current word starts out None");
    let empty = empty_point(&app, &output, &names);
    click(&mut app, empty);
    assert!(ask(&mut app, "TRANSCRIPT state").ends_with(" current=-"), "a click on empty space returned a word");

    // Catches: the panel drawing the words but not hit-testing them, so a click inside the second
    // word's rectangle leaves the current word as None.
    let bravo = word_rect(&output, "Bravo");
    click(&mut app, bravo.center());
    assert!(ask(&mut app, "TRANSCRIPT state").ends_with(" current=1"), "a click inside the second word's rectangle did not make it current");

    // Catches: the click storing the word without running the L2.3 logic (the cursor staying put).
    let start = 48_000 + 12_000;
    let state = ask(&mut app, "STATE");
    assert!(state.contains(&format!(" selection={start}-{start} ")), "the click did not put the cursor at the word's start: {state}");
}

#[test]
fn clicking_empty_space_changes_nothing() {
    // Catches: empty space clearing the current word or moving the cursor. The word is made
    // current first through the L2.3 verb, so the panel has something to leave alone.
    let dir = scratch("empty");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    assert_eq!(ask(&mut app, "TRANSCRIPT click 1"), "OK word=1 start=60000 end=66000");
    let output = frame(&mut app, vec![]);
    assert!(ask(&mut app, "TRANSCRIPT state").ends_with(" current=1"));
    let empty = empty_point(&app, &output, &names);
    click(&mut app, empty);
    let state = ask(&mut app, "TRANSCRIPT state");
    assert!(state.ends_with(" current=1"), "a click on empty space changed the current word: {state}");
    let state = ask(&mut app, "STATE");
    assert!(state.contains(" selection=60000-60000 "), "a click on empty space moved the cursor: {state}");
}

#[test]
fn words_wrap_in_order() {
    // Catches: words drawn out of order, words dropped, or a single line that never wraps. The
    // reading order (top to bottom, then left to right) must be the transcript order, and a
    // sixteen-word transcript is too long for one line of the right dock.
    let dir = scratch("wrap");
    let names = [
        "Alfa", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliett", "Kilo", "Lima", "Mike", "November", "Oscar",
        "Papa",
    ];
    let mut app = opened(&dir, &names);
    let output = frame(&mut app, vec![]);

    let mut drawn: Vec<(String, Rect)> = names.iter().map(|name| ((*name).to_string(), word_rect(&output, name))).collect();
    drawn.sort_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y).then(a.1.min.x.total_cmp(&b.1.min.x)));
    let order: Vec<&str> = drawn.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(order, names, "the Transcript panel drew the words out of order");

    let mut lines = 1;
    for pair in drawn.windows(2) {
        if (pair[1].1.min.y - pair[0].1.min.y).abs() > 1.0 {
            lines += 1;
        }
    }
    assert!(lines >= 2, "the words did not wrap onto a second line");
}

#[test]
fn the_current_word_is_highlighted() {
    // Catches: no highlight at all, or every word highlighted. The current word is made current
    // through the L2.3 verb, then exactly it must be covered by a tight filled rectangle.
    let dir = scratch("highlight");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    assert_eq!(ask(&mut app, "TRANSCRIPT click 1"), "OK word=1 start=60000 end=66000");
    let output = frame(&mut app, vec![]);
    let (first, current, last) = (word_rect(&output, "Alfa"), word_rect(&output, "Bravo"), word_rect(&output, "Charlie"));
    let fills = filled_rects(&output);
    let tight_over =
        |centre: Pos2| fills.iter().filter(|(rect, fill)| fill.a() > 0 && rect.area() <= current.area() * 4.0 && rect.contains(centre)).count();
    assert!(tight_over(current.center()) >= 1, "the current word is not highlighted");
    assert_eq!(tight_over(first.center()), 0, "the word before the current one is highlighted too");
    assert_eq!(tight_over(last.center()), 0, "the word after the current one is highlighted too");
}
