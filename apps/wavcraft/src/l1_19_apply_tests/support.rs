//! Control, transcription polling, and assertion helpers for L1.19 apply tests.

use super::*;

/// Finish opens and rebuilds until nothing is busy. This never polls the transcription.
pub(super) fn settle(app: &mut WaveApp) {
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
pub(super) fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    settle(app);
    assert!(answer.starts_with("OK"), "{line}: {answer}");
    answer
}

/// Write a fixture WAV and open it in `app`.
pub(super) fn open(app: &mut WaveApp, scratch: &Scratch, name: &str) {
    let path = scratch.0.join(name);
    write_wav(&path);
    ask(app, &format!("OPEN {}", path.display()));
    assert_eq!(ask(app, "LASTERROR"), "OK -", "opening {}", path.display());
    assert_eq!(frames(app), FRAMES);
}

/// A window with one file open.
pub(super) fn opened(scratch: &Scratch) -> WaveApp {
    let mut app = window(scratch);
    open(&mut app, scratch, "a.wav");
    app
}

/// Start the run on the current step. Nothing takes its result until `take_in`.
pub(super) fn run(app: &mut WaveApp) {
    ask(app, "TRANSCRIPT run");
    assert!(app.transcript_run.running(), "the run did not start");
}

/// Let the run end and its result be taken in, the only place these tests poll it.
pub(super) fn take_in(app: &mut WaveApp) {
    let deadline = Instant::now() + Duration::from_secs(60);
    while !ask(app, "TRANSCRIPT state").starts_with("OK running=0") {
        assert!(Instant::now() < deadline, "the transcription did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Set the selection range to `start..end` frames.
pub(super) fn select(app: &mut WaveApp, start: u64, end: u64) {
    assert_eq!(ask(app, &format!("SELECT {start} {end}")), format!("OK selection={start}-{end}"));
}

/// Delete `start..end` (frames of the document as it is now).
pub(super) fn delete(app: &mut WaveApp, start: u64, end: u64) {
    let before = frames(app);
    select(app, start, end);
    let answer = ask(app, "ACTION edit.delete");
    assert!(answer.ends_with("changed=1"), "delete {start}-{end}: {answer}");
    assert_eq!(frames(app), before - (end - start), "delete {start}-{end}");
}

/// Return the active document's undo history.
pub(super) fn history(app: &WaveApp) -> &wavcraft_core::doc::history::History {
    &app.editor.as_ref().expect("a file is open").history
}

/// Return the active document's frame count.
pub(super) fn frames(app: &WaveApp) -> u64 {
    history(app).current().len_frames()
}

/// (History steps, cursor).
pub(super) fn place(app: &WaveApp) -> (usize, usize) {
    (history(app).steps().len(), history(app).cursor())
}

/// The current step's words, or `None` when it has no transcript.
pub(super) fn words(app: &WaveApp) -> Option<Vec<(String, u64, u64)>> {
    history(app).current().transcript().map(|t| t.words.iter().map(|w| (w.text.clone(), w.start, w.end)).collect())
}

/// Convert expected `(text, (start, end))` pairs to owned tuples.
pub(super) fn expected(list: &[(&str, (u64, u64))]) -> Option<Vec<(String, u64, u64)>> {
    Some(list.iter().map(|&(text, (start, end))| (text.to_string(), start, end)).collect())
}

/// Take the result in and check it landed as one new "Transcribe" step, on the audio as edited.
pub(super) fn assert_kept(app: &mut WaveApp, want: &[(&str, (u64, u64))]) {
    let (steps, cursor) = (history(app).steps().len(), history(app).cursor());
    let length = frames(app);
    take_in(app);
    assert_eq!(words(app), expected(want));
    assert_eq!(history(app).undo_label(), Some("Transcribe"));
    assert_eq!(place(app), (cursor + 2, cursor + 1), "one step pushed after the cursor ({steps} steps before)");
    assert_eq!(frames(app), length, "the step must keep the edited audio");
}

/// Take the result in and check nothing at all was pushed.
pub(super) fn assert_dropped(app: &mut WaveApp) {
    let before = place(app);
    let current = history(app).current().clone();
    take_in(app);
    assert_eq!(words(app), None, "a transcript was pushed");
    assert_eq!(place(app), before, "(steps, cursor) changed");
    assert!(Arc::ptr_eq(&current, history(app).current()), "the current step changed");
}
