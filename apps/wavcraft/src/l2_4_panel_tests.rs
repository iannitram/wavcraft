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

/// A full click: a frame with the pointer over `pos` (the window must have drawn the widget under
/// it with the pointer there, as a real mouse does, before the press), then the press in one frame
/// and the release in the next.
fn click(app: &mut WaveApp, pos: Pos2) {
    let _ = frame(app, vec![egui::Event::PointerMoved(pos)]);
    let _ = frame(app, pointer(pos, true));
    let _ = frame(app, pointer(pos, false));
}

/// One word as drawn: where it is, and everything that makes it look the way it does.
struct Drawn {
    rect: Rect,
    look: String,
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

/// Where `word` was drawn inside the right dock, however the panel laid it out: a text run of its
/// own, or a stretch of a longer wrapped run. A whole-word match only (not part of a longer word).
/// The rectangle is the word's glyphs, from the galley's own cursor positions.
fn word_drawn(output: &egui::FullOutput, zone: Rect, word: &str) -> Drawn {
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
    assert_eq!(found.len(), 1, "the Transcript panel should draw the word {word:?} once, found {}", found.len());
    found.remove(0)
}

fn word_rect(output: &egui::FullOutput, zone: Rect, word: &str) -> Rect {
    word_drawn(output, zone, word).rect
}

/// The right dock's rectangle, as the last frame drew it.
fn right_zone(app: &WaveApp) -> Rect {
    app.zone_rects.iter().find(|(zone, _)| *zone == DockSide::Right).map(|(_, rect)| *rect).expect("the right dock is drawn")
}

/// A point in the Transcript panel below every word, so a click there is on empty space.
fn empty_point(app: &WaveApp, output: &egui::FullOutput, names: &[&str]) -> Pos2 {
    let zone = right_zone(app);
    let bottom = names.iter().map(|name| word_rect(output, zone, name).bottom()).fold(f32::MIN, f32::max);
    let y = ((bottom + zone.bottom()) * 0.5).clamp(zone.top(), zone.bottom() - 1.0);
    let pos = pos2(zone.center().x, y);
    assert!(names.iter().all(|name| !word_rect(output, zone, name).contains(pos)), "the empty-space point landed on a word");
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
    let bravo = word_rect(&output, right_zone(&app), "Bravo");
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
    let zone = right_zone(&app);

    let mut drawn: Vec<(String, Rect)> = names.iter().map(|name| ((*name).to_string(), word_rect(&output, zone, name))).collect();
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

    // Catches: hit-testing that only works for the first line. The last word sits on a wrapped
    // line; a click inside it makes it current and puts the cursor at its start (frame 15 * 12 000).
    let last = drawn.last().expect("sixteen words").1;
    click(&mut app, last.center());
    let state = ask(&mut app, "TRANSCRIPT state");
    assert!(state.ends_with(" current=15"), "a click on the last, wrapped word did not make it current: {state}");
    let start = 48_000 + 15 * 12_000;
    let state = ask(&mut app, "STATE");
    assert!(state.contains(&format!(" selection={start}-{start} ")), "a click on the last word did not put the cursor at its start: {state}");
}

#[test]
fn the_current_word_is_highlighted() {
    // Catches: no highlight at all, or every word highlighted. The current word is made current
    // through the L2.3 verb, then exactly it must look different from the other words.
    let dir = scratch("highlight");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    assert_eq!(ask(&mut app, "TRANSCRIPT click 1"), "OK word=1 start=60000 end=66000");
    let output = frame(&mut app, vec![]);
    let zone = right_zone(&app);
    // How the current word looks, and how every other word looks: the current one must differ from
    // all the others, and the others must look alike (a rectangle behind it, a colour, a
    // background or a font: the panel chooses).
    let current = word_drawn(&output, zone, "Bravo").look;
    let others: Vec<String> = ["Alfa", "Charlie"].iter().map(|name| word_drawn(&output, zone, name).look).collect();
    assert_ne!(current, others[0], "the current word is not highlighted: it looks like the word before it");
    assert_ne!(current, others[1], "the current word is not highlighted: it looks like the word after it");
    assert_eq!(others[0], others[1], "a word other than the current one is highlighted too");
}


// L3.5 (#1663): the `TRANSCRIPT select <i> <j>` control verb sets the time selection to the
// words' `range_of`, so the ordinary edits then run on it: Delete removes the dragged words as
// one undo step and Undo brings them back. The panel's word drag (L3.5) reaches the same
// selection through the same verb; no edit code changes.

/// The `steps=<n>` field of a `STATE` answer, as a number.
fn steps_of(answer: &str) -> usize {
    answer.split_whitespace().find_map(|word| word.strip_prefix("steps=").and_then(|value| value.parse().ok())).expect("STATE carries steps=")
}

#[test]
fn transcript_select_sets_the_time_selection() {
    // The issue's Done-when: on the fixture whose words start at 48000, 60000 and 72000,
    // `TRANSCRIPT select 0 1` answers `OK selection=48000-66000` (the words' `range_of`: the
    // first word's start to the last word's end), `STATE` shows the selection, `ACTION
    // edit.delete` raises `steps` by 1 and leaves `words=1`, and `ACTION edit.undo` gives
    // `words=3`.
    //
    // Catches: `select` not wired at all (today the verb answers the usage `ERR` line), `select`
    // selecting anything other than `range_of(0, 1)`, the selection not being what the ordinary
    // edits read (Delete removing nothing or the wrong frames), and the edit not moving the
    // transcript with the audio (the words not following the delete and the undo).
    let dir = scratch("select");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);

    let before = steps_of(&ask(&mut app, "STATE"));

    assert_eq!(ask(&mut app, "TRANSCRIPT select 0 1"), "OK selection=48000-66000");

    let state = ask(&mut app, "STATE");
    assert!(state.contains(" selection=48000-66000 "), "TRANSCRIPT select did not set the time selection: {state}");

    let deleted = ask(&mut app, "ACTION edit.delete");
    assert!(deleted.starts_with("OK"), "edit.delete on the selection refused: {deleted}");
    let state = ask(&mut app, "STATE");
    assert_eq!(steps_of(&state), before + 1, "edit.delete did not raise steps by 1: {state}");
    let transcript = ask(&mut app, "TRANSCRIPT state");
    assert!(transcript.contains("words=1"), "edit.delete on words 0 and 1 did not leave one word: {transcript}");

    let undone = ask(&mut app, "ACTION edit.undo");
    assert!(undone.starts_with("OK"), "edit.undo after the delete refused: {undone}");
    let transcript = ask(&mut app, "TRANSCRIPT state");
    assert!(transcript.contains("words=3"), "edit.undo did not give the three words back: {transcript}");

    // Catches: a constant answer, and a verb that needs its indices in order. `range_of` takes
    // either order, so `select 2 1` is words 1 and 2: the second word's start to the third's end.
    assert_eq!(ask(&mut app, "TRANSCRIPT select 2 1"), "OK selection=60000-78000");
    let state = ask(&mut app, "STATE");
    assert!(state.contains(" selection=60000-78000 "), "TRANSCRIPT select 2 1 did not set the time selection: {state}");

    // Catches: Cut not running on the selection as the ordinary edit (the issue's What names
    // Delete and Cut): it removes words 1 and 2 and leaves one word, and one Undo gives them back.
    // (`steps` is not read here: the Undo above left a redo step that the Cut replaces.)
    let cut = ask(&mut app, "ACTION edit.cut");
    assert!(cut.starts_with("OK"), "edit.cut on the selection refused: {cut}");
    let state = ask(&mut app, "STATE");
    assert!(state.contains(" clip_frames=18000 "), "edit.cut did not put the selection's 18000 frames on the clipboard: {state}");
    let transcript = ask(&mut app, "TRANSCRIPT state");
    assert!(transcript.contains("words=1"), "edit.cut on words 1 and 2 did not leave one word: {transcript}");
    let undone = ask(&mut app, "ACTION edit.undo");
    assert!(undone.starts_with("OK"), "edit.undo after the cut refused: {undone}");
    let transcript = ask(&mut app, "TRANSCRIPT state");
    assert!(transcript.contains("words=3"), "edit.undo did not give the cut words back in one step: {transcript}");
}

#[test]
fn dragging_across_two_words_selects_them() {
    // The issue's What: dragging over words in the Transcript panel sets the time selection to
    // the dragged words' `range_of`, the same selection `TRANSCRIPT select 0 1` sets.
    //
    // Catches: the panel reporting the drag but the window's call site dropping it (no
    // `TRANSCRIPT select` sent), and the drag taken for a click (the cursor put at word 0's or
    // word 1's start instead of the selection spanning both).
    let dir = scratch("drag");
    let names = ["Alfa", "Bravo", "Charlie"];
    let mut app = opened(&dir, &names);
    let output = frame(&mut app, vec![]);
    let zone = right_zone(&app);
    let alfa = word_rect(&output, zone, "Alfa").center();
    let bravo = word_rect(&output, zone, "Bravo").center();

    let _ = frame(&mut app, vec![egui::Event::PointerMoved(alfa)]);
    let _ = frame(&mut app, pointer(alfa, true));
    let _ = frame(&mut app, vec![egui::Event::PointerMoved(bravo)]);
    let _ = frame(&mut app, pointer(bravo, false));

    let state = ask(&mut app, "STATE");
    assert!(state.contains(" selection=48000-66000 "), "a drag from word 0 to word 1 did not select both words: {state}");
}
