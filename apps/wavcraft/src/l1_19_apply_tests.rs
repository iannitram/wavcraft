//! L1.19, app half (locked, #1794): a transcription that finishes after the document was edited is
//! kept. The shifts made since the run's starting History step are folded into it and it is pushed
//! as the "Transcribe" step; when that step can no longer be reached, nothing is pushed. Driven
//! through the real window's `control_request` on eframe's headless context.
//!
//! No test here depends on thread timing. A result is taken in only by `poll_transcript`, which the
//! helpers reach through `TRANSCRIPT state` and nothing else (no whole UI frame runs). So every edit
//! made between `TRANSCRIPT run` and `take_in` comes before the result is taken in, whether or not
//! the worker has finished by then.
//!
//! Each test runs again in a child process with `WAVCRAFT_FAKE_SPEECH=1`: the fake engine hears one
//! word `w<k>` per window, from 1.0 s to 1.5 s into it.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;

const RATE: u32 = 48_000;
/// 65 s: three transcription windows, starting at 0 s, 29 s and 58 s.
const FRAMES: u64 = 65 * 48_000;

/// What the fake engine hears in the unedited file, in source frames.
const W0: (u64, u64) = (48_000, 72_000);
const W1: (u64, u64) = (1_440_000, 1_464_000);
const W2: (u64, u64) = (2_832_000, 2_856_000);

/// Runs the calling test again in a child process that has the fake speech engine selected before
/// its threads start, and returns true when it did, so the caller returns. `set_var` is unsafe while
/// other test threads may read the environment.
fn fake_speech_child(name: &str) -> bool {
    if std::env::var_os("WAVCRAFT_FAKE_SPEECH").as_deref() == Some(OsStr::new("1")) {
        return false;
    }
    let module = module_path!().split_once("::").expect("a module path inside the crate").1;
    let path = format!("{module}::{name}");
    let out = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", path.as_str()])
        .env("WAVCRAFT_FAKE_SPEECH", "1")
        .env("WAVCRAFT_NO_AUDIO", "1")
        .output()
        .expect("run the test with the fake speech engine");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && stdout.contains("1 passed"),
        "{path} failed with the fake speech engine:\n{stdout}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    true
}

/// A folder for one test, removed when it ends. Declare it before the window, so the window (and
/// its session store inside) is dropped first.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-l1-19-{}-{name}", std::process::id()));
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

/// A 16-bit mono WAV, `FRAMES` long, of a loud square wave (no pauses for the windows to end on).
fn write_wav(path: &Path) {
    let data_len = u32::try_from(FRAMES * 2).expect("a small file");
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
        let v: i16 = if i % 200 < 100 { 8_000 } else { -8_000 };
        out.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, out).expect("write the test WAV");
}

/// A window with no settings or recent-files file, its session folder in `scratch`.
fn window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app
}

/// Finish opens and rebuilds until nothing is busy. This never polls the transcription.
fn settle(app: &mut WaveApp) {
    let ctx = app.ctx.clone();
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.finish_opening();
            app.finish_saving(ui.ctx());
            app.pump_open_queue(ui.ctx());
            app.finish_rebuild();
        });
        output.textures_delta.clear();
        if app.opening.is_none() && app.saving.is_none() && app.open_queue.is_empty() && !app.open_after_save && app.rebuilding.is_none() {
            return;
        }
        assert!(Instant::now() < deadline, "the window did not settle");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// One control line, then settle. The answer must be `OK`.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    assert!(answer.starts_with("OK"), "{line}: {answer}");
    answer
}

fn open(app: &mut WaveApp, scratch: &Scratch, name: &str) {
    let path = scratch.0.join(name);
    write_wav(&path);
    ask(app, &format!("OPEN {}", path.display()));
    assert_eq!(ask(app, "LASTERROR"), "OK -", "opening {}", path.display());
    assert_eq!(frames(app), FRAMES);
}

/// A window with one file open.
fn opened(scratch: &Scratch) -> WaveApp {
    let mut app = window(scratch);
    open(&mut app, scratch, "a.wav");
    app
}

/// Start the run on the current step. Nothing takes its result until `take_in`.
fn run(app: &mut WaveApp) {
    ask(app, "TRANSCRIPT run");
    assert!(app.transcript_run.running(), "the run did not start");
}

/// Let the run end and its result be taken in, the only place these tests poll it.
fn take_in(app: &mut WaveApp) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !ask(app, "TRANSCRIPT state").starts_with("OK running=0") {
        assert!(Instant::now() < deadline, "the transcription did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn select(app: &mut WaveApp, start: u64, end: u64) {
    assert_eq!(ask(app, &format!("SELECT {start} {end}")), format!("OK selection={start}-{end}"));
}

/// Delete `start..end` (frames of the document as it is now).
fn delete(app: &mut WaveApp, start: u64, end: u64) {
    let before = frames(app);
    select(app, start, end);
    let answer = ask(app, "ACTION edit.delete");
    assert!(answer.ends_with("changed=1"), "delete {start}-{end}: {answer}");
    assert_eq!(frames(app), before - (end - start), "delete {start}-{end}");
}

fn history(app: &WaveApp) -> &wavcraft_core::doc::history::History {
    &app.editor.as_ref().expect("a file is open").history
}

fn frames(app: &WaveApp) -> u64 {
    history(app).current().len_frames()
}

/// (History steps, cursor).
fn place(app: &WaveApp) -> (usize, usize) {
    (history(app).steps().len(), history(app).cursor())
}

/// The current step's words, or `None` when it has no transcript.
fn words(app: &WaveApp) -> Option<Vec<(String, u64, u64)>> {
    history(app).current().transcript().map(|t| t.words.iter().map(|w| (w.text.clone(), w.start, w.end)).collect())
}

fn expected(list: &[(&str, (u64, u64))]) -> Option<Vec<(String, u64, u64)>> {
    Some(list.iter().map(|&(text, (start, end))| (text.to_string(), start, end)).collect())
}

/// Take the result in and check it landed as one new "Transcribe" step, on the audio as edited.
fn assert_kept(app: &mut WaveApp, want: &[(&str, (u64, u64))]) {
    let (steps, cursor) = (history(app).steps().len(), history(app).cursor());
    let length = frames(app);
    take_in(app);
    assert_eq!(words(app), expected(want));
    assert_eq!(history(app).undo_label(), Some("Transcribe"));
    assert_eq!(place(app), (cursor + 2, cursor + 1), "one step pushed after the cursor ({steps} steps before)");
    assert_eq!(frames(app), length, "the step must keep the edited audio");
}

/// Take the result in and check nothing at all was pushed.
fn assert_dropped(app: &mut WaveApp) {
    let before = place(app);
    let current = history(app).current().clone();
    take_in(app);
    assert_eq!(words(app), None, "a transcript was pushed");
    assert_eq!(place(app), before, "(steps, cursor) changed");
    assert!(Arc::ptr_eq(&current, history(app).current()), "the current step changed");
}

#[test]
fn l1_19_with_no_edit_the_fake_engine_hears_three_words() {
    // The baseline every expected frame below is worked out from.
    if fake_speech_child("l1_19_with_no_edit_the_fake_engine_hears_three_words") {
        return;
    }
    let scratch = Scratch::new("baseline");
    let mut app = opened(&scratch);
    run(&mut app);
    // guard: already true
    assert_kept(&mut app, &[("w0", W0), ("w1", W1), ("w2", W2)]);
}

#[test]
fn l1_19_audio_deleted_before_a_word_moves_it_by_the_deleted_length() {
    // Catches: the result discarded, or pushed unfolded (w1 and w2 at their old frames), or the
    // scanned audio pushed back with it (the deleted second returns).
    if fake_speech_child("l1_19_audio_deleted_before_a_word_moves_it_by_the_deleted_length") {
        return;
    }
    let scratch = Scratch::new("before");
    let mut app = opened(&scratch);
    run(&mut app);
    // One second between w0 and w1.
    delete(&mut app, 96_000, 144_000);
    assert_kept(&mut app, &[("w0", W0), ("w1", (1_392_000, 1_416_000)), ("w2", (2_784_000, 2_808_000))]);

    // "Transcribe" is a step of its own: undoing it takes the words away and keeps the delete.
    ask(&mut app, "ACTION edit.undo");
    assert_eq!(words(&app), None);
    assert_eq!(frames(&app), FRAMES - 48_000);
}

#[test]
fn l1_19_a_word_inside_the_deleted_range_is_gone() {
    // Catches: a deleted word kept (as an empty or misplaced box), or the whole result dropped.
    if fake_speech_child("l1_19_a_word_inside_the_deleted_range_is_gone") {
        return;
    }
    let scratch = Scratch::new("inside");
    let mut app = opened(&scratch);
    run(&mut app);
    // 120000 frames around w1.
    delete(&mut app, 1_392_000, 1_512_000);
    assert_kept(&mut app, &[("w0", W0), ("w2", (2_712_000, 2_736_000))]);
}

#[test]
fn l1_19_a_word_partly_deleted_is_cut_to_what_is_left() {
    // Catches: a hand-rolled move that only offsets word starts, or drops every touched word,
    // instead of folding with transcript::fold_shifts.
    if fake_speech_child("l1_19_a_word_partly_deleted_is_cut_to_what_is_left") {
        return;
    }
    let scratch = Scratch::new("straddle");
    let mut app = opened(&scratch);
    run(&mut app);
    // The second half of w0.
    delete(&mut app, 60_000, 84_000);
    assert_kept(&mut app, &[("w0", (48_000, 60_000)), ("w1", (1_416_000, 1_440_000)), ("w2", (2_808_000, 2_832_000))]);
}

#[test]
fn l1_19_inserted_audio_moves_the_later_words_later() {
    // Catches: only deletions folded.
    if fake_speech_child("l1_19_inserted_audio_moves_the_later_words_later") {
        return;
    }
    let scratch = Scratch::new("insert");
    let mut app = opened(&scratch);
    run(&mut app);
    select(&mut app, 0, 24_000);
    ask(&mut app, "ACTION edit.copy");
    select(&mut app, 96_000, 96_000);
    ask(&mut app, "ACTION edit.paste");
    assert_eq!(frames(&app), FRAMES + 24_000);
    assert_kept(&mut app, &[("w0", W0), ("w1", (1_464_000, 1_488_000)), ("w2", (2_856_000, 2_880_000))]);
}

#[test]
fn l1_19_a_gain_change_keeps_every_frame() {
    // Catches: any edit at all discarding the result, or a same-length change treated as moving
    // (or removing) the words it covers.
    if fake_speech_child("l1_19_a_gain_change_keeps_every_frame") {
        return;
    }
    let scratch = Scratch::new("gain");
    let mut app = opened(&scratch);
    run(&mut app);
    select(&mut app, 0, 1_500_000);
    let answer = ask(&mut app, "EFFECT gain gain_db=-6");
    assert!(answer.ends_with("changed=1"), "{answer}");
    assert_kept(&mut app, &[("w0", W0), ("w1", W1), ("w2", W2)]);
}

#[test]
fn l1_19_two_edits_are_folded_in_order() {
    // Catches: only the last edit folded, or the shifts folded newest first (w1 would be left at
    // 948000-972000).
    if fake_speech_child("l1_19_two_edits_are_folded_in_order") {
        return;
    }
    let scratch = Scratch::new("order");
    let mut app = opened(&scratch);
    run(&mut app);
    // The first 10 s, w0 with them: w1 is now at 960000-984000, w2 at 2352000-2376000.
    delete(&mut app, 0, 480_000);
    // The first half of w1 where it is now.
    delete(&mut app, 960_000, 972_000);
    assert_kept(&mut app, &[("w1", (960_000, 972_000)), ("w2", (2_340_000, 2_364_000))]);
}

#[test]
fn l1_19_only_edits_made_after_the_run_started_are_folded() {
    // Catches: folding from the first History step instead of the run's starting step (the delete
    // made before the run would be applied twice).
    if fake_speech_child("l1_19_only_edits_made_after_the_run_started_are_folded") {
        return;
    }
    let scratch = Scratch::new("midway");
    let mut app = opened(&scratch);
    delete(&mut app, 96_000, 144_000);
    // 64 s now: the same three windows, so the same three words in this document's frames.
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    assert_kept(&mut app, &[("w0", W0), ("w1", (1_392_000, 1_416_000)), ("w2", (2_784_000, 2_808_000))]);
}

#[test]
fn l1_19_an_undone_edit_is_not_folded() {
    // Catches: every step after the starting one folded, the redo tail included.
    if fake_speech_child("l1_19_an_undone_edit_is_not_folded") {
        return;
    }
    let scratch = Scratch::new("redo-tail");
    let mut app = opened(&scratch);
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    delete(&mut app, 192_000, 288_000);
    ask(&mut app, "ACTION edit.undo");
    assert_kept(&mut app, &[("w0", W0), ("w1", (1_392_000, 1_416_000)), ("w2", (2_784_000, 2_808_000))]);
}

#[test]
fn l1_19_undone_back_to_the_starting_step_the_result_is_kept_as_heard() {
    // Catches: an empty shift list treated like an unreachable step.
    if fake_speech_child("l1_19_undone_back_to_the_starting_step_the_result_is_kept_as_heard") {
        return;
    }
    let scratch = Scratch::new("undo-to-start");
    let mut app = opened(&scratch);
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    ask(&mut app, "ACTION edit.undo");
    // guard: already true
    assert_kept(&mut app, &[("w0", W0), ("w1", W1), ("w2", W2)]);
}

#[test]
fn l1_19_undoing_past_the_starting_step_pushes_nothing() {
    // Catches: shifts_since's None treated as "no shifts" (the result pushed, and the redo steps
    // lost with it), or unwrapped.
    if fake_speech_child("l1_19_undoing_past_the_starting_step_pushes_nothing") {
        return;
    }
    let scratch = Scratch::new("undo-past");
    let mut app = opened(&scratch);
    delete(&mut app, 96_000, 144_000);
    run(&mut app);
    ask(&mut app, "ACTION edit.undo");
    // guard: already true
    assert_dropped(&mut app);
    assert!(history(&app).can_redo(), "the redo step was lost");
}

#[test]
fn l1_19_a_starting_step_replaced_by_another_edit_pushes_nothing() {
    // Catches: the starting step remembered as a position in the History instead of a step id
    // (the new edit sits at the same position).
    if fake_speech_child("l1_19_a_starting_step_replaced_by_another_edit_pushes_nothing") {
        return;
    }
    let scratch = Scratch::new("replaced");
    let mut app = opened(&scratch);
    delete(&mut app, 96_000, 144_000);
    run(&mut app);
    ask(&mut app, "ACTION edit.undo");
    delete(&mut app, 192_000, 288_000);
    // guard: already true
    assert_dropped(&mut app);
}

#[test]
fn l1_19_a_cleared_history_without_the_starting_step_pushes_nothing() {
    // Catches: a missing starting step treated as "no shifts", pushing the old frames onto the
    // edited audio.
    if fake_speech_child("l1_19_a_cleared_history_without_the_starting_step_pushes_nothing") {
        return;
    }
    let scratch = Scratch::new("cleared");
    let mut app = opened(&scratch);
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    ask(&mut app, "HISTORY_CLEAR");
    // guard: already true
    assert_dropped(&mut app);
}

#[test]
fn l1_19_closing_the_document_pushes_nothing() {
    // Catches: the result unwrapped against a window with no document.
    if fake_speech_child("l1_19_closing_the_document_pushes_nothing") {
        return;
    }
    let scratch = Scratch::new("close");
    let mut app = opened(&scratch);
    run(&mut app);
    delete(&mut app, 96_000, 144_000);
    ask(&mut app, "CLOSE discard");
    // guard: already true
    take_in(&mut app);
    assert!(app.editor.is_none(), "a document came back");
}

#[test]
fn l1_19_closing_the_document_pushes_nothing_onto_the_next_one() {
    // Catches: a run that outlives its closed document and lands on the one that takes its place
    // (step ids start again in every History).
    if fake_speech_child("l1_19_closing_the_document_pushes_nothing_onto_the_next_one") {
        return;
    }
    let scratch = Scratch::new("close-next");
    let mut app = opened(&scratch);
    open(&mut app, &scratch, "b.wav");
    run(&mut app);
    ask(&mut app, "CLOSE discard");
    // guard: already true
    assert_dropped(&mut app);
}

#[test]
fn l1_19_another_documents_history_never_gets_the_result() {
    // Catches: the starting step id looked up in whichever History is current (step ids start
    // again in every History, so the other document seems to hold the starting step).
    if fake_speech_child("l1_19_another_documents_history_never_gets_the_result") {
        return;
    }
    let scratch = Scratch::new("switch");
    let mut app = opened(&scratch);
    open(&mut app, &scratch, "b.wav");
    run(&mut app);
    ask(&mut app, "SWITCH 0");
    // guard: already true
    assert_dropped(&mut app);
}
