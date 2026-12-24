//! The "save changes before opening?" prompt under a close: one click answers one prompt, and a
//! take the close ended waits for it.

use super::super::transcript_land::tests::in_child;
use super::super::ux_close_tests::until;
use super::super::ux_probe_tests::{Scratch, with_tone};
use super::super::*;
use super::tests::{click, frame};

/// An unsaved tone with another file waiting behind the open prompt; its path.
fn asked_to_open(scratch: &Scratch) -> (WaveApp, PathBuf) {
    let mut app = with_tone(scratch);
    let ctx = app.ctx.clone();
    let other = scratch.0.join("other.wav");
    app.save(&ctx, false, Some(other.clone()), false).expect("a save");
    until(&mut app, |a| a.saving.is_none());
    (app.saved, app.doc_path) = (None, PathBuf::new());
    app.request_open(vec![other.clone()]);
    assert!(app.open_prompt);
    (app, other)
}

#[test]
fn one_click_on_the_quit_prompt_does_not_answer_the_open_prompt_too() {
    for answer in ["button.dont_save", "button.cancel"] {
        let scratch = Scratch::new("open-one-click");
        let (mut app, _) = asked_to_open(&scratch);
        let ctx = app.ctx.clone();
        // A second unsaved document; the open prompt, still up, then asks about it.
        app.new_audio_file(8000, 1, 16, &ctx).expect("a second file");
        assert!(app.control_request("GENERATE tone freq=440 dur=1 amp=-12 wave=sine", &ctx).starts_with("OK"));
        until(&mut app, |a| a.rebuilding.is_none());
        assert!(frame(&mut app, true, Vec::new()).0 && app.confirm_close);
        click(&mut app, answer);
        let left = if answer == "button.cancel" { 1 } else { 0 };
        assert!(app.editor.is_some() && app.docs.parked().len() == left, "{answer}: one document was answered for");
        assert!(app.open_prompt && !app.open_queue.is_empty(), "{answer}: the open still asks");
    }
}

/// A take the close ended, with the open prompt still up after Keep Working; the take's path.
fn take_under_open_prompt(scratch: &Scratch) -> (WaveApp, PathBuf, PathBuf) {
    let (mut app, other) = asked_to_open(scratch);
    let ctx = app.ctx.clone();
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    let take = app.start_recording(app.rec.start_format(Some(2))).expect("a take");
    std::thread::sleep(std::time::Duration::from_millis(300));
    app.start_stats(&ctx);
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit.asking);
    click(&mut app, "button.keep_working");
    assert!(app.open_prompt && !app.confirm_close);
    (app, take, other)
}

#[test]
fn a_take_does_not_open_under_the_open_prompt() {
    if in_child("app::quit_guard::open_prompt_tests::a_take_does_not_open_under_the_open_prompt") {
        return;
    }
    let scratch = Scratch::new("open-take");
    let (mut app, take, _) = take_under_open_prompt(&scratch);
    let ctx = app.ctx.clone();
    assert!(app.opening.is_none() && app.doc_path != take && !app.open_queue.contains(&take));
    app.answer_open_prompt("cancel", &ctx).expect("the prompt");
    until(&mut app, |a| a.doc_path == take);
}

#[test]
fn a_take_opens_after_the_open_prompts_save_whether_or_not_it_fails() {
    if in_child("app::quit_guard::open_prompt_tests::a_take_opens_after_the_open_prompts_save_whether_or_not_it_fails") {
        return;
    }
    for fails in [true, false] {
        let scratch = Scratch::new("open-take-save");
        let (mut app, take, other) = take_under_open_prompt(&scratch);
        let ctx = app.ctx.clone();
        app.doc_path = scratch.0.join(if fails { "no-such-folder/out.wav" } else { "out.wav" });
        app.answer_open_prompt("save", &ctx).expect("a save");
        // Seen while the save is still being written.
        frame(&mut app, false, Vec::new());
        until(&mut app, |a| a.saving.is_none() && a.opening.is_none() && a.open_queue.is_empty() && a.doc_path == take);
        // The file that was asked for opens first, unless the failed save dropped it.
        assert_eq!(app.docs.parked().iter().any(|s| s.doc_path == other), !fails, "fails={fails}: {:?}", app.error);
    }
}
