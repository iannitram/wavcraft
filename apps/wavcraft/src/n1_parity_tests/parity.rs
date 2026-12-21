//! Parity tests comparing `WaveApp::control_request` and `Headless` execution.

use super::{FRAMES, STEPS, Scratch, a_window, ask, read_file, settle, source_samples, write_wav};
use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;

#[test]
fn the_window_and_headless_save_the_same_samples() {
    let scratch = Scratch::new("same");
    let (win_file, head_file) = (scratch.0.join("window.wav"), scratch.0.join("headless.wav"));
    write_wav(&win_file, &source_samples());
    write_wav(&head_file, &source_samples());

    // The window, with the default crossfades set by name. With no settings file (the test
    // window has none) PREF answers that the setting lasts until close; it is set all the same.
    let mut app = a_window(&scratch);
    for pref in ["PREF set crossfade_cut_join_ms 2", "PREF set crossfade_edge_ms 5"] {
        let reply = ask(&mut app, pref);
        assert!(reply.starts_with("OK") || reply.contains("lasts until WavCraft closes"), "{pref}: {reply}");
    }
    let (cut_join, edge) = app.settings.crossfades();
    assert_eq!((cut_join.as_millis(), edge.as_millis()), (2, 5), "the window's crossfades are set");
    assert_eq!(ask(&mut app, &format!("OPEN {}", win_file.display())), "OK");
    settle(&mut app);
    for step in STEPS {
        let reply = ask(&mut app, step);
        assert!(reply.starts_with("OK"), "window {step}: {reply}");
    }
    assert_eq!(ask(&mut app, "SAVE"), "OK");
    settle(&mut app);
    assert_eq!(ask(&mut app, "LASTERROR"), "OK -", "the window's save ended well");

    // Headless, with the same crossfades.
    let head_sessions = scratch.0.join("headless-sessions");
    std::fs::create_dir_all(&head_sessions).expect("a sessions folder");
    let mut head = Headless::with_crossfades(&head_sessions, wavcraft_core::doc::edit::Crossfades::default());
    assert_eq!(head.answer_line(&format!("OPEN {}", head_file.display())), "OK");
    for step in STEPS {
        let reply = head.answer_line(step);
        assert!(reply.starts_with("OK"), "headless {step}: {reply}");
    }
    assert_eq!(head.answer_line("SAVE"), "OK");

    let source = source_samples();
    let from_window = read_file(&head_sessions, &win_file);
    let from_headless = read_file(&head_sessions, &head_file);
    assert_eq!(from_window.len(), 2, "both channels");
    for c in 0..2 {
        assert_eq!(from_window[c].len(), FRAMES - 1000, "channel {c}: the window's file is 1000 frames shorter");
        assert_eq!(from_headless[c].len(), FRAMES - 1000, "channel {c}: the headless file is 1000 frames shorter");
        assert_ne!(from_window[c][..500], source[c][..500], "channel {c}: frames 0 to 499 were inverted");
    }
    assert!(from_window == from_headless, "the window and headless saved different samples");
}

#[test]
fn select_with_a_third_number_is_refused() {
    let scratch = Scratch::new("select-arity");
    let mut app = a_window(&scratch);
    assert_eq!(ask(&mut app, "SELECT 1 2 3"), "ERR SELECT <start> <end>, in frames");
}

#[test]
fn a_bare_effect_still_lists() {
    let scratch = Scratch::new("effect-list");
    let mut app = a_window(&scratch);
    let answer = ask(&mut app, "EFFECT");
    assert!(answer.starts_with("OK ") && answer.contains("gain [gain_db="), "{answer}");
}

#[test]
fn a_bare_save_still_saves_in_place() {
    let scratch = Scratch::new("save-in-place");
    let path = scratch.0.join("source.wav");
    write_wav(&path, &source_samples());
    let mut app = a_window(&scratch);
    assert_eq!(ask(&mut app, &format!("OPEN {}", path.display())), "OK");
    settle(&mut app);
    assert!(ask(&mut app, "SELECT 100 200").starts_with("OK"));
    assert!(ask(&mut app, "ACTION edit.delete").starts_with("OK"));
    assert!(ask(&mut app, "STATE").contains("unsaved=1"));
    assert_eq!(ask(&mut app, "SAVE"), "OK");
    settle(&mut app);
    assert!(ask(&mut app, "STATE").contains("unsaved=0"));
}
