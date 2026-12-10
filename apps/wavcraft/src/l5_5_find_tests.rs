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

const RATE: u32 = 48_000;
/// 12 s of near silence at 48 kHz: enough for every test fixture's last word (frame 492000).
const FRAMES: u32 = 12 * RATE;
const WINDOW: (f32, f32) = (1280.0, 720.0);

/// The fixture's words: "the" at the issue's Verify word starts, each 12000 frames long, and two
/// words that do not match the query.
fn fixture() -> Transcript {
    let word = |text: &str, start: u64| Word { text: (*text).to_string(), start, end: start + 12_000 };
    Transcript::new(RATE, vec![word("the", 48_000), word("cat", 108_000), word("the", 240_000), word("dog", 300_000), word("the", 480_000)])
}

/// A 16-bit, 48 kHz mono WAV of near silence (samples of +-8 of full scale), `FRAMES` long.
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

/// A scratch folder for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("wavcraft-l5-5-{name}-{}", std::process::id()));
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

/// The fixture open, the Transcript panel in front in the right dock.
fn opened(dir: &Path) -> WaveApp {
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

/// One word as drawn: where, and everything that makes it look the way it does.
struct Drawn {
    rect: Rect,
    look: String,
}

/// True when `answer` holds the space-separated token `token` (so `matches=3` is not
/// `matches=30`).
fn has_token(answer: &str, token: &str) -> bool {
    answer.split_whitespace().any(|t| t == token)
}

/// Every text run and every filled rectangle drawn in `output`.
fn shapes_of(output: &egui::FullOutput) -> (Vec<egui::epaint::TextShape>, Vec<(Rect, Color32)>) {
    fn walk(shape: &egui::epaint::Shape, texts: &mut Vec<egui::epaint::TextShape>, fills: &mut Vec<(Rect, Color32)>) {
        match shape {
            egui::epaint::Shape::Text(text) => texts.push(text.clone()),
            egui::epaint::Shape::Rect(rect) => fills.push((rect.rect, rect.fill)),
            egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, texts, fills)),
            _ => {}
        }
    }
    let (mut texts, mut fills) = (Vec::new(), Vec::new());
    for clipped in &output.shapes {
        walk(&clipped.shape, &mut texts, &mut fills);
    }
    (texts, fills)
}

/// Every place `word` was drawn inside `zone`: each whole-word occurrence (a fixture word may
/// occur more than once), as its own text run or inside one wrapped run, with how it looks.
/// (l2_4_panel_tests.rs's `word_drawn`, without its once-only assertion.)
fn drawn_as(output: &egui::FullOutput, zone: Rect, word: &str) -> Vec<Drawn> {
    let (texts, fills) = shapes_of(output);
    let mut found: Vec<Drawn> = Vec::new();
    for shape in &texts {
        let galley = &shape.galley;
        let text = galley.text();
        for (byte, _) in text.match_indices(word) {
            let before = text[..byte].chars().next_back();
            let after = text[byte + word.len()..].chars().next();
            if before.is_some_and(char::is_alphanumeric) || after.is_some_and(char::is_alphanumeric) {
                continue;
            }
            let first = text[..byte].chars().count();
            let mut at_start = egui::text::CCursor::new(first);
            at_start.prefer_next_row = true;
            let start = galley.pos_from_cursor(at_start);
            let end = galley.pos_from_cursor(egui::text::CCursor::new(first + word.chars().count()));
            let rect = Rect::from_two_pos(start.min, end.max).translate(shape.pos.to_vec2());
            if !zone.contains_rect(rect) {
                continue;
            }
            // The formatting of the part of the run that holds the word, and the run's colours.
            let section =
                galley.job.sections.iter().find(|s| s.byte_range.start.0 <= byte && byte < s.byte_range.end.0).map(|s| format!("{:?}", s.format));
            // A filled rectangle under the word that is about the size of the word.
            let fill = fills
                .iter()
                .filter(|(r, c)| c.a() > 0 && r.contains(rect.center()) && r.area() <= rect.area() * 4.0)
                .map(|(_, c)| *c)
                .collect::<Vec<_>>();
            let look = format!("{section:?} {:?} {:?} {} fill={fill:?}", shape.override_text_color, shape.fallback_color, shape.opacity_factor);
            found.push(Drawn { rect, look });
        }
    }
    found
}

/// The right dock's rectangle, as the last frame drew it.
fn right_zone(app: &WaveApp) -> Rect {
    app.zone_rects.iter().find(|(zone, _)| *zone == DockSide::Right).map(|(_, rect)| *rect).expect("the right dock is drawn")
}

#[test]
fn transcript_find_reports_the_match_count() {
    // The issue's Verify: on the sidecar with "the" at word starts 48000, 240000 and 480000,
    // `TRANSCRIPT find the` gives `matches=3`; and the What's control command for other text.
    //
    // Catches: the control command missing (today the verb answers the usage ERR line), a
    // constant count, and a count that is not the number of the query's matches.
    let dir = scratch("count");
    let mut app = opened(&dir);
    let answer = ask(&mut app, "TRANSCRIPT find the");
    assert!(answer.starts_with("OK"), "TRANSCRIPT find the refused: {answer}");
    assert!(has_token(&answer, "matches=3"), "TRANSCRIPT find the did not report the three matches: {answer}");

    let answer = ask(&mut app, "TRANSCRIPT find cat");
    assert!(answer.starts_with("OK") && has_token(&answer, "matches=1"), "TRANSCRIPT find cat must report one match: {answer}");
    let answer = ask(&mut app, "TRANSCRIPT find the dog");
    assert!(answer.starts_with("OK") && has_token(&answer, "matches=1"), "TRANSCRIPT find the dog must report one match: {answer}");
    let answer = ask(&mut app, "TRANSCRIPT find bird");
    assert!(answer.starts_with("OK") && has_token(&answer, "matches=0"), "TRANSCRIPT find bird must report no match: {answer}");
}

#[test]
fn next_and_previous_move_the_cursor_to_the_matches_first_word() {
    // The issue's Verify: after `TRANSCRIPT find the`, `KEY Ctrl+G` twice gives
    // `cursor_frame=240000` and `KEY Ctrl+Shift+G` gives `cursor_frame=48000`. Each press moves
    // the cursor to the next or previous match's first word, the first press going from the
    // cursor at 0 to the first match at 48000.
    //
    // Catches: the keys not wired (today they answer `ERR ... is not available now`), the
    // cursor not moving, the first press skipping the first match, and next and previous
    // swapped.
    let dir = scratch("cursor");
    let mut app = opened(&dir);
    let found = ask(&mut app, "TRANSCRIPT find the");
    assert!(has_token(&found, "matches=3"), "TRANSCRIPT find the did not report the three matches: {found}");

    let next = ask(&mut app, "KEY Ctrl+G");
    assert!(next.starts_with("OK command=transcript.find_next "), "KEY Ctrl+G refused: {next}");
    let state = ask(&mut app, "STATE");
    assert!(has_token(&state, "cursor_frame=48000"), "the first KEY Ctrl+G did not put the cursor at the first match's first word: {state}");

    let next = ask(&mut app, "KEY Ctrl+G");
    assert!(next.starts_with("OK command=transcript.find_next "), "KEY Ctrl+G refused: {next}");
    let state = ask(&mut app, "STATE");
    assert!(has_token(&state, "cursor_frame=240000"), "two KEY Ctrl+G did not put the cursor at the second match's first word: {state}");

    let prev = ask(&mut app, "KEY Ctrl+Shift+G");
    assert!(prev.starts_with("OK command=transcript.find_prev "), "KEY Ctrl+Shift+G refused: {prev}");
    let state = ask(&mut app, "STATE");
    assert!(has_token(&state, "cursor_frame=48000"), "KEY Ctrl+Shift+G did not put the cursor back at the first match's first word: {state}");
}

#[test]
fn next_goes_to_the_first_word_of_a_phrase_match() {
    // The issue's What: next moves the cursor to the match's first word. "the dog" matches
    // words 2 and 3 (240000 and 300000); the cursor goes to 240000.
    //
    // Catches: the cursor put on the match's last word.
    let dir = scratch("phrase");
    let mut app = opened(&dir);
    let found = ask(&mut app, "TRANSCRIPT find the dog");
    assert!(has_token(&found, "matches=1"), "TRANSCRIPT find the dog did not report one match: {found}");
    let next = ask(&mut app, "KEY Ctrl+G");
    assert!(next.starts_with("OK command=transcript.find_next "), "KEY Ctrl+G refused: {next}");
    let state = ask(&mut app, "STATE");
    assert!(has_token(&state, "cursor_frame=240000"), "KEY Ctrl+G did not put the cursor at the first word of \"the dog\": {state}");
}

#[test]
fn matches_are_highlighted_in_the_panel() {
    // The issue's What: matches highlighted. Ctrl+F opens the search, `TRANSCRIPT find the`
    // runs the search, and in the panel every drawn "the" must look different from the words
    // that do not match, which must look alike.
    //
    // Catches: no highlight at all, only some matches highlighted, and every word highlighted.
    let dir = scratch("highlight");
    let mut app = opened(&dir);
    let open = ask(&mut app, "KEY Ctrl+F");
    assert!(open.starts_with("OK command=transcript.find "), "KEY Ctrl+F refused: {open}");
    let found = ask(&mut app, "TRANSCRIPT find the");
    assert!(has_token(&found, "matches=3"), "TRANSCRIPT find the did not report the three matches: {found}");

    let _ = frame(&mut app, vec![]);
    let output = frame(&mut app, vec![]);
    let zone = right_zone(&app);
    let thes = drawn_as(&output, zone, "the");
    let cat = drawn_as(&output, zone, "cat");
    let dog = drawn_as(&output, zone, "dog");
    assert_eq!(cat.len(), 1, "the panel should draw the word \"cat\" once, found {}", cat.len());
    assert_eq!(dog.len(), 1, "the panel should draw the word \"dog\" once, found {}", dog.len());
    assert_eq!(cat[0].look, dog[0].look, "a word that does not match is highlighted too");

    // The query is also drawn in the search box, which has the keyboard focus (see
    // `ctrl_f_opens_the_search_box`): leave out what is drawn inside the focused widget. The
    // three match words remain, and every one must look unlike the words that do not match.
    let focused = app.ctx.memory(|m| m.focused()).and_then(|id| app.ctx.read_response(id)).map(|r| r.rect);
    let words: Vec<&Drawn> = thes.iter().filter(|w| !focused.is_some_and(|f| f.intersects(w.rect))).collect();
    assert_eq!(words.len(), 3, "the panel should draw the three matching words once each, found {}", words.len());
    let plain = words.iter().filter(|w| w.look == cat[0].look).count();
    assert_eq!(plain, 0, "{plain} of the three matches look like the words that do not match: not highlighted");
}

#[test]
fn ctrl_f_opens_the_search_box() {
    // The issue's What: a search box opened by Ctrl+F. The control channel's key press runs the
    // chord's command as the key would: `KEY Ctrl+F` runs `transcript.find` (today it answers
    // `ERR Find in Transcript is not available now`), and the next frames draw a search box that
    // has the keyboard focus, so the query can be typed at once.
    //
    // Catches: Ctrl+F not wired (the action refused), and an action that opens nothing.
    let dir = scratch("open");
    let mut app = opened(&dir);
    let _ = frame(&mut app, vec![]);
    assert!(!app.ctx.text_edit_focused(), "no text box has the focus before Ctrl+F");
    let answer = ask(&mut app, "KEY Ctrl+F");
    assert!(answer.starts_with("OK command=transcript.find "), "KEY Ctrl+F refused: {answer}");
    let _ = frame(&mut app, vec![]);
    let _ = frame(&mut app, vec![]);
    assert!(app.ctx.text_edit_focused(), "after Ctrl+F no search box has the keyboard focus");
}
