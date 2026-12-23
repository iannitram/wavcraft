//! K4.9: a Delete-fix swap moves a bounded play to the fixed range without unbounding it.

use super::*;

#[test]
fn a_bounded_play_stays_bounded_when_a_delete_fix_swap_moves_it() {
    if ran_in_silent_child(module_path!(), "a_bounded_play_stays_bounded_when_a_delete_fix_swap_moves_it") {
        return;
    }
    let mut app = checked(&scratch("ab-bounded"));
    let dead = row_of(&mut app, "Dead air");
    let start = rows(&mut app)[dead].1 as usize;
    fix_row(&mut app, dead);
    // Less than the range start, so the play asked for ends before the place the swap moves it to.
    let asked = RATE as usize * 3 / 4;
    assert!(asked < start);
    app.player.play(0, asked);
    std::thread::sleep(Duration::from_millis(200));
    assert!(app.player.is_playing());
    assert_eq!(ask(&mut app, "CHECK ab before"), "OK source=before");
    let at = app.player.position();
    assert!(app.player.is_playing() && (start..start + asked).contains(&at), "{at}, range start {start}");
    std::thread::sleep(Duration::from_millis(2000));
    assert!(!app.player.is_playing(), "still playing at {}", app.player.position());
    assert!(app.player.position() <= start + asked, "played to {}", app.player.position());
}
