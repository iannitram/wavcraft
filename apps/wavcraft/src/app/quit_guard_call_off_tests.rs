//! A held close is called off whole: no save or earlier answer closes the window later.

use egui::{Event, Key, ViewportCommand};

use super::super::transcript_land::tests::in_child;
use super::super::ux_close_tests::{transcribe, until};
use super::super::ux_probe_tests::{Scratch, window, with_tone};
use super::super::*;
use super::tests::{click, frame, key, saved};
use crate::multitrack_ui::Replace;

/// Poll the save to its end; true when it asked the window to close.
fn finish_save(app: &mut WaveApp) -> bool {
    let ctx = app.ctx.clone();
    let mut close = false;
    while app.saving.is_some() {
        let out = ctx.run_ui(Default::default(), |_| app.finish_saving(&ctx));
        close |= out.viewport_output.values().flat_map(|v| v.commands.iter()).any(|c| *c == ViewportCommand::Close);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    close
}

#[test]
fn a_save_and_close_is_called_off_by_the_question() {
    for answer in [vec![key(Key::Escape)], Vec::<Event>::new()] {
        let scratch = Scratch::new("quit-call-off-save");
        let mut app = with_tone(&scratch);
        let ctx = app.ctx.clone();
        app.save(&ctx, false, Some(scratch.0.join("out.wav")), true).expect("the prompt's Save");
        assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking);
        // Escape, or no answer before the write ends.
        frame(&mut app, false, answer);
        assert!(!finish_save(&mut app), "the window does not close by itself");
        frame(&mut app, false, Vec::new());
        assert!(!app.quit_asking && !app.allow_close && app.editor.is_some());
    }
}

/// A saved document and a changed session whose prompt is up.
fn session_asked(scratch: &Scratch) -> WaveApp {
    let mut app = saved(scratch);
    app.mtv.ensure_session();
    add_a_track(&mut app);
    assert!(frame(&mut app, true, Vec::new()).0 && app.mtv.replacing == Some(Replace::Quit));
    app
}

fn add_a_track(app: &mut WaveApp) {
    app.mtv.mt.as_mut().expect("a session").add_track(Some("Extra"), 2).expect("a track");
}

#[test]
fn a_session_answer_does_not_outlive_the_question() {
    let scratch = Scratch::new("quit-session-stale");
    let mut app = session_asked(&scratch);
    let ctx = app.ctx.clone();
    app.run_action(ActionId::EpisodeCheck, &ctx).expect("a check");
    click(&mut app, "button.dont_save");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking);
    until(&mut app, |a| !a.check_run.running());
    assert!(!app.quit_asking);
    assert!(frame(&mut app, true, Vec::new()).0 && app.mtv.replacing == Some(Replace::Quit), "asked afresh");

    // Nor does an old answer count when a later close is stopped for new work.
    click(&mut app, "button.cancel");
    transcribe(&mut app);
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking);
    click(&mut app, "button.quit_drop");
    assert!(frame(&mut app, true, Vec::new()).0 && app.mtv.replacing == Some(Replace::Quit));
}

#[test]
fn stopping_the_work_does_not_ask_about_the_session_twice() {
    let scratch = Scratch::new("quit-session-once");
    let mut app = session_asked(&scratch);
    transcribe(&mut app);
    click(&mut app, "button.dont_save");
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking);
    click(&mut app, "button.quit_drop");
    assert!(!frame(&mut app, true, Vec::new()).0, "the window closes");
}

#[test]
fn the_question_takes_down_the_prompts_under_it() {
    let scratch = Scratch::new("quit-takes-down");
    let mut app = session_asked(&scratch);
    transcribe(&mut app);
    (app.confirm_close, app.closing_doc, app.close_all) = (true, true, true);
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking);
    assert!(!app.confirm_close && !app.closing_doc && !app.close_all && app.mtv.replacing.is_none());
    frame(&mut app, false, vec![key(Key::Escape)]);
    assert!(!app.quit_asking && app.mtv.replacing.is_none());

    // The same with no session: a document's Close is dropped, not turned into a quit.
    let mut app = window(&scratch);
    let ctx = app.ctx.clone();
    app.new_audio_file(8000, 1, 16, &ctx).expect("a file");
    app.save(&ctx, false, Some(scratch.0.join("doc.wav")), true).expect("Close, then Save");
    app.closing_doc = true;
    assert!(frame(&mut app, true, Vec::new()).0);
    assert!(!finish_save(&mut app) && app.editor.is_some());
}

#[test]
fn a_take_cut_off_by_closing_says_where_it_is() {
    if in_child("app::quit_guard::call_off_tests::a_take_cut_off_by_closing_says_where_it_is") {
        return;
    }
    let scratch = Scratch::new("quit-take");
    let mut app = with_tone(&scratch);
    let ctx = app.ctx.clone();
    app.settings.recordings_folder = Some(scratch.0.join("takes"));
    app.start_test_job(5_000, &ctx).expect("a job");
    let job = app.running.take();
    app.start_recording_into(app.rec.start_format(Some(2)), RecMode::Insert, Default::default(), 0).expect("a take");
    app.running = job;
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(frame(&mut app, true, Vec::new()).0 && app.quit_asking && !app.rec.is_active());
    let notice = app.notice.clone().unwrap_or_default();
    assert!(notice.starts_with(&tr_args("record.take_kept", &[""])), "{notice}");
}
