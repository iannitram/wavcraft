//! Starting a take stops the dialog previews. Runs in a child process with the silent output and
//! the synthetic input, so no device is opened.

use std::process::Command;

use crate::app::e6_effect_preview_tests::{Scratch, a_loaded_window, a_window, ask};

/// Runs the test at `path` again in a child with silent output and a fake microphone, and returns
/// true when it did, so the caller returns.
fn in_child(path: &str) -> bool {
    if std::env::var("WAVCRAFT_FAKE_INPUT").as_deref() == Ok("sine:441") {
        return false;
    }
    let out = Command::new(std::env::current_exe().expect("the test executable"))
        .args(["--exact", path])
        .env("WAVCRAFT_NO_AUDIO", "1")
        .env("WAVCRAFT_FAKE_INPUT", "sine:441")
        .output()
        .expect("run the test with fake audio");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && stdout.contains("1 passed"), "{path} failed:\n{stdout}{}", String::from_utf8_lossy(&out.stderr));
    true
}

#[test]
fn starting_a_take_stops_the_effect_preview() {
    if in_child("app::record_start::tests::starting_a_take_stops_the_effect_preview") {
        return;
    }
    let scratch = Scratch::new("take-effect");
    let mut app = a_window(&scratch);
    a_loaded_window(&mut app);
    app.settings.recordings_folder = Some(app.sessions.path.join("takes"));
    assert_eq!(ask(&mut app, "EFFECT_DIALOG amplify left_db=-6"), "OK");
    assert_eq!(ask(&mut app, "EFFECT_DIALOG PREVIEW"), "OK preview=1");
    app.quick_record().expect("the take starts");
    assert!(app.effect_preview.is_none(), "the preview worker is stopped");
}

#[test]
fn starting_a_take_stops_the_generator_preview_and_keeps_it_stopped() {
    if in_child("app::record_start::tests::starting_a_take_stops_the_generator_preview_and_keeps_it_stopped") {
        return;
    }
    let scratch = Scratch::new("take-generator");
    let mut app = a_window(&scratch);
    a_loaded_window(&mut app);
    app.settings.recordings_folder = Some(app.sessions.path.join("takes"));
    assert_eq!(ask(&mut app, "GENERATE_DIALOG tone"), "OK");
    app.start_preview().expect("the preview plays");
    app.quick_record().expect("the take starts");
    assert!(!app.previewing, "the loop will not start again");
    assert!(!app.player.is_playing());
    assert_eq!(app.start_preview(), Err("stop recording to preview".to_string()));
}
