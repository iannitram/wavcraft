//! Which keys reach the file: Ctrl+W and when it is refused, and none while a menu is open.

use std::process::Command;

use egui::{Event, Key, Modifiers};

use super::Win;

/// A window with a saved file open (mono, one second), so closing it asks nothing.
fn saved_file(name: &str) -> Win {
    let mut win = Win::empty(name);
    open_saved(&mut win, "saved.wav");
    win
}

/// Write such a file and open it.
fn open_saved(win: &mut Win, name: &str) {
    let mut b = [&b"RIFF"[..], &16_036u32.to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 1, 0]].concat();
    b.extend_from_slice(&[&8_000u32.to_le_bytes()[..], &16_000u32.to_le_bytes(), &[2, 0, 16, 0], b"data", &16_000u32.to_le_bytes()].concat());
    b.resize(b.len() + 16_000, 0);
    let path = win.dir.join(name);
    std::fs::write(&path, b).expect("a WAV file");
    let ctx = win.app.ctx.clone();
    win.app.open(path, &ctx);
    while win.app.opening.is_some() {
        win.app.finish_opening();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    win.draw();
    assert!(win.app.editor.is_some() && !win.app.unsaved(), "{:?}", win.app.error);
}

/// Ctrl+W leaves the file open and says why.
fn refused(win: &mut Win, why: &str) {
    win.app.error = None;
    press(win, Key::W, Modifiers::COMMAND);
    assert!(win.app.editor.is_some() && !win.app.confirm_close, "the file stays open");
    assert_eq!(win.app.error.as_deref(), Some(why));
    // On screen, not only kept: progress and the recording line share the status bar with it.
    assert!(win.shows(why), "{why:?} is not drawn");
}

#[test]
fn ctrl_w_is_refused_while_recording_into_the_file() {
    if std::env::var("WAVCRAFT_FAKE_INPUT").as_deref() != Ok("sine:441") {
        let out = Command::new(std::env::current_exe().expect("the test executable"))
            .args(["--exact", "app::ux_tests::keys::ctrl_w_is_refused_while_recording_into_the_file"])
            .env("WAVCRAFT_NO_AUDIO", "1")
            .env("WAVCRAFT_FAKE_INPUT", "sine:441")
            .output()
            .expect("run the test with fake audio");
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && stdout.contains("1 passed"), "{stdout}{}", String::from_utf8_lossy(&out.stderr));
        return;
    }
    let mut win = saved_file("ux-ctrl-w-record");
    win.app.settings.recordings_folder = Some(win.dir.join("takes"));
    let started = win.ask("RECORD start mode=insert");
    assert!(started.starts_with("OK"), "{started}");
    refused(&mut win, "wait for the recording to finish going into the file");
    assert!(win.ask("CLOSE").starts_with("ERR wait for the recording"), "scripts too");
    assert!(win.ask("ACTION file.close_all").starts_with("ERR"), "Close All too");
    win.ask("RECORD stop");
}

#[test]
fn ctrl_w_is_refused_while_a_job_runs_on_the_file() {
    let mut win = saved_file("ux-ctrl-w-job");
    let ctx = win.app.ctx.clone();
    win.app.start_test_job(60_000, &ctx).expect("a job");
    refused(&mut win, "Wait for Test Job to finish, or cancel it");
    assert!(win.app.running.is_some(), "the job goes on");
}

#[test]
fn ctrl_w_is_refused_while_an_effect_dialog_is_open() {
    let mut win = saved_file("ux-ctrl-w-dialog");
    assert_eq!(win.ask("EFFECT_DIALOG amplify"), "OK");
    refused(&mut win, "Close the effect dialog first");
}

/// A held Ctrl+W closes one file, not every open one.
#[test]
fn a_held_ctrl_w_does_not_repeat() {
    let mut win = saved_file("ux-ctrl-w-held");
    open_saved(&mut win, "second.wav");
    let held = Event::Key { key: Key::W, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
    // Pressed and not released: egui marks what follows as auto-repeat.
    for _ in 0..3 {
        win.frame(vec![held.clone()]);
        win.draw();
    }
    assert_eq!(win.app.docs.len(win.app.editor.is_some()), 1, "one press closes one file");
}

/// The Podcast face shows no spectral display, so Shift+D does not flip Studio's.
#[test]
fn shift_d_leaves_the_spectral_panel_alone_in_the_podcast_face() {
    let mut win = saved_file("ux-shift-d");
    win.app.face = wavcraft_core::settings::Face::Podcast;
    win.draw();
    let before = win.app.panels.is_shown("spectral");
    press(&mut win, Key::D, Modifiers::SHIFT);
    assert_eq!(win.app.panels.is_shown("spectral"), before);
}

/// Press and release a key, as the keyboard would.
fn press(win: &mut Win, key: Key, modifiers: Modifiers) {
    for pressed in [true, false] {
        win.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
    }
    win.draw();
}

/// menus-04: Ctrl+W is File > Close, also with the pointer over a panel.
#[test]
fn ctrl_w_closes_the_file_not_the_panel_under_the_pointer() {
    let mut win = Win::with_file("ux-ctrl-w");
    let over = egui::pos2(500.0, 300.0);
    win.frame(vec![Event::PointerMoved(over)]);
    win.draw();
    assert!(win.app.hover.is_some(), "the pointer is over a panel");
    let before = win.ask("PANELS");
    press(&mut win, Key::W, Modifiers::COMMAND);
    assert!(win.app.editor.is_none() || win.app.confirm_close, "the file is closed, or asks first");
    assert_eq!(win.ask("PANELS"), before, "no panel was hidden");
}

/// menus-19: with a menu open, Up does not pick the left channel.
#[test]
fn an_open_menu_keeps_the_keys_from_the_file() {
    let mut win = Win::with_file("ux-menu-keys");
    let both = win.ask("STATE");
    win.click("#0 View");
    press(&mut win, Key::ArrowUp, Modifiers::NONE);
    assert_eq!(win.ask("STATE"), both, "Up reached the file behind the menu");
    win.ask("UI key Escape");
    press(&mut win, Key::ArrowUp, Modifiers::NONE);
    assert_ne!(win.ask("STATE"), both, "with the menu closed Up picks a channel");
}
