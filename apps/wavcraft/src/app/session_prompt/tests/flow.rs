//! Additional session-prompt flow tests for new sessions, settings dirtiness, recording discard,
//! and cancelled save dialogs.

use super::{Answer, Replace, Scratch, WaveApp, a_window, add_a_track, save};

#[test]
fn a_new_session_over_changes_asks_first_and_a_scripted_open_does_not() {
    let scratch = Scratch::new("new");
    let mut app = a_window(&scratch);
    let saved = scratch.0.join("saved.wcsession");
    app.mtv.ensure_session();
    save(&mut app, &saved);
    add_a_track(&mut app);

    app.mtv.request_new_session();
    assert_eq!(app.mtv.replacing, Some(Replace::NewSession));

    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Cancel, &ctx);
    app.scripted_open(saved, &ctx);
    assert!(app.mtv.replacing.is_none());
    assert_eq!(app.mtv.mt.as_ref().expect("a session").track_count(), 6, "the script's open replaced the session");
}

#[test]
fn the_settings_the_file_holds_are_changes_and_the_view_is_not() {
    let scratch = Scratch::new("settings");
    let mut app = a_window(&scratch);
    app.mtv.ensure_session();
    let edit = |app: &mut WaveApp| app.mtv.mt.as_mut().expect("a session").session.edit.clone();
    let start = edit(&mut app);
    let put = |app: &mut WaveApp, e| app.mtv.mt.as_mut().expect("a session").session.edit = e;

    let mut view = start.clone();
    view.playhead = 9;
    view.zoom.samples_per_px = 3.0;
    view.tool = wavcraft_core::multitrack::soundcraft_model::Tool::Zoom;
    put(&mut app, view);
    assert!(!app.mtv.has_unsaved_changes(), "where the user is looking is not a change");

    type Change = fn(&mut wavcraft_core::multitrack::soundcraft_model::EditState);
    let changes: [(&str, Change); 7] = [
        ("loop playback", |e| e.loop_playback = !e.loop_playback),
        ("linked edits", |e| e.link_track_edit = !e.link_track_edit),
        ("rulers", |e| e.rulers.push("extra".into())),
        ("counter", |e| e.sub_counter = if e.sub_counter.is_some() { None } else { Some(e.main_counter) }),
        ("pre-roll", |e| e.pre_roll += 480),
        ("grid lines", |e| e.grid_lines = !e.grid_lines),
        ("a view flag", |e| e.set_flag("waveform.rectified", true)),
    ];
    for (what, change) in changes {
        let mut changed = start.clone();
        change(&mut changed);
        put(&mut app, changed);
        assert!(app.mtv.has_unsaved_changes(), "{what}");
    }
}

#[test]
fn dont_save_stops_a_recording_before_another_session_opens() {
    let scratch = Scratch::new("recording");
    let mut app = a_window(&scratch);
    let other = scratch.0.join("other.wcsession");
    app.mtv.ensure_session();
    save(&mut app, &other);
    app.mtv.record_stand_in(&scratch.0.join("takes"));

    let refused = app.mtv.control("SESSION", &format!("open \"{}\"", other.display()), None);
    assert!(refused.starts_with("ERR") && refused.contains("stop it first"), "{refused}");

    app.open_multitrack_session(&other);
    assert_eq!(app.mtv.replacing, Some(Replace::Open(other.clone())));
    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Discard, &ctx);
    assert!(!app.mtv.is_recording(), "the recorder is stopped");
    assert!(app.error.is_none(), "{:?}", app.error);
    assert!(!app.mtv.has_unsaved_changes(), "and the other session is open and clean");
}

#[test]
fn a_cancelled_save_dialog_keeps_the_error_already_shown() {
    let scratch = Scratch::new("cancelled");
    let mut app = a_window(&scratch);
    app.mtv.ensure_session();
    add_a_track(&mut app);
    app.error = Some("the app's error".into());
    app.mtv.message = Some("an old Multitrack message".into());
    app.mtv.request_new_session();

    // The session has no file yet, so Save asks for one, and a test's dialog is cancelled.
    let ctx = app.ctx.clone();
    app.answer_session_prompt(Answer::Save, &ctx);
    assert_eq!(app.error.as_deref(), Some("the app's error"));
    assert_eq!(app.mtv.message.as_deref(), Some("an old Multitrack message"));
    assert!(app.mtv.replacing.is_none() && app.mtv.has_unsaved_changes(), "nothing was replaced");
}
