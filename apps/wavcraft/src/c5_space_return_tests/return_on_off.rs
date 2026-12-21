//! Space-then-Space tests for Return on Stop enabled and disabled.

use std::time::Duration;

use super::{FRAMES, START, Scratch, a_long_file_with_the_cursor_at_start, a_window, ask, field, pos, silent_child, wait_until_the_playhead_moves};

#[test]
fn space_then_space_with_return_on_stop_on_puts_the_playhead_back_at_the_start() {
    if silent_child("app::c5_space_return_tests::return_on_off::space_then_space_with_return_on_stop_on_puts_the_playhead_back_at_the_start") {
        return;
    }
    let scratch = Scratch::new("return-on");
    let mut app = a_window(&scratch);
    a_long_file_with_the_cursor_at_start(&mut app);
    assert_eq!(field(&ask(&mut app, "STATE"), "return"), "1", "Return on Stop is on by default");

    let first = ask(&mut app, "KEY Space");
    assert!(first.starts_with("OK command=transport.playStop"), "Space is Play/Stop in the key table: {first}");
    assert_eq!(field(&ask(&mut app, "STATE"), "play"), "playing", "the first Space starts playback");
    assert!(wait_until_the_playhead_moves(&mut app) > START, "the playhead moves while playing");

    let second = ask(&mut app, "KEY Space");
    assert!(second.starts_with("OK command=transport.playStop"), "{second}");
    let stopped = ask(&mut app, "STATE");
    assert_eq!(field(&stopped, "play"), "stopped", "the second Space stops playback");
    assert_eq!(field(&stopped, "playing"), "0", "nothing is still playing");
    assert_eq!(field(&stopped, "pos"), START.to_string(), "Return on Stop puts the playhead back at the start frame");

    // It stays there: nothing moves it after the stop.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(pos(&mut app), START, "the playhead stays at the start frame");
}

#[test]
fn space_then_space_with_return_on_stop_off_leaves_the_playhead_where_it_stopped() {
    if silent_child("app::c5_space_return_tests::return_on_off::space_then_space_with_return_on_stop_off_leaves_the_playhead_where_it_stopped") {
        return;
    }
    let scratch = Scratch::new("return-off");
    let mut app = a_window(&scratch);
    a_long_file_with_the_cursor_at_start(&mut app);

    let toggled = ask(&mut app, "KEY Shift+X");
    assert!(toggled.starts_with("OK"), "Shift+X toggles Return on Stop: {toggled}");
    assert_eq!(field(&ask(&mut app, "STATE"), "return"), "0", "Return on Stop is now off");

    let first = ask(&mut app, "KEY Space");
    assert!(first.starts_with("OK command=transport.playStop"), "{first}");
    assert_eq!(field(&ask(&mut app, "STATE"), "play"), "playing", "the first Space starts playback");
    assert!(wait_until_the_playhead_moves(&mut app) > START, "the playhead moves while playing");

    let second = ask(&mut app, "KEY Space");
    assert!(second.starts_with("OK command=transport.playStop"), "{second}");
    let stopped = ask(&mut app, "STATE");
    assert_eq!(field(&stopped, "play"), "stopped", "the second Space stops playback");
    assert_eq!(field(&stopped, "playing"), "0", "nothing is still playing");
    let stopped_at: usize = field(&stopped, "pos").parse().unwrap_or(0);
    assert!(stopped_at > START && stopped_at < FRAMES, "the playhead stopped part way through the file, at {stopped_at}");

    // It stays where it stopped.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(pos(&mut app), stopped_at, "the playhead stays where it stopped");
}
