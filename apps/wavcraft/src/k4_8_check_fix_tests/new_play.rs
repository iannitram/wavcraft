//! K4.9: after a Delete fix, a new play or a playlist never runs on the longer "before" audio.

use super::*;

/// A checked file with a range marker on its first second and the Dead air fixed (a Delete).
fn deleted(name: &str) -> WaveApp {
    let mut app = checked(&scratch(name));
    app.selection = Selection { anchor: 100_000, head: 108_000 };
    assert!(ask(&mut app, "ACTION marker.add").starts_with("OK"));
    scan(&mut app);
    let dead = row_of(&mut app, "Dead air");
    fix_row(&mut app, dead);
    app
}

#[test]
fn a_new_play_after_a_delete_fix_is_on_the_fixed_audio() {
    if ran_in_silent_child(module_path!(), "a_new_play_after_a_delete_fix_is_on_the_fixed_audio") {
        return;
    }
    let mut app = deleted("ab-new-play");
    assert!(ask(&mut app, "PLAYLIST add 0").starts_with("OK"));
    for start_one in ["CHECK click 0", "PLAY", "PLAY 0 8000", "PLAYLIST play"] {
        assert_eq!(ask(&mut app, "CHECK ab before"), "OK source=before");
        let answer = ask(&mut app, start_one);
        assert!(answer.starts_with("OK"), "{start_one}: {answer}");
        assert_eq!(app.ab.as_ref().map(|ab| ab.on_before), Some(false), "{start_one}");
        app.stop_play();
    }
}

#[test]
fn a_swap_after_a_delete_fix_stops_a_running_playlist() {
    if ran_in_silent_child(module_path!(), "a_swap_after_a_delete_fix_stops_a_running_playlist") {
        return;
    }
    let mut app = deleted("ab-playlist");
    assert!(ask(&mut app, "PLAYLIST add 0").starts_with("OK"));
    assert_eq!(ask(&mut app, "PLAYLIST play"), "OK");
    app.playlist_ui.tick(&mut app.player);
    assert!(app.playlist_ui.running());
    assert_eq!(ask(&mut app, "CHECK ab before"), "OK source=before");
    assert!(!app.playlist_ui.running(), "its ranges are the fixed document's frames");
}
