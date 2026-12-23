//! K4.9 tests: `CHECK ab before|after` swaps the player's audio and nothing else, and ends.

use super::*;

/// The left channel's peak over the next stretch of play.
fn heard_peak(app: &mut WaveApp) -> f32 {
    std::thread::sleep(Duration::from_millis(250));
    let _ = app.player.take_levels();
    std::thread::sleep(Duration::from_millis(250));
    app.player.take_levels()[0]
}

/// Play from `frame` and wait until the playhead moves.
fn play_from(app: &mut WaveApp, frame: u32) {
    app.selection = Selection::at(frame as usize);
    app.start_play();
    assert!(app.player.is_playing());
    let deadline = Instant::now() + Duration::from_secs(10);
    while app.player.position() <= frame as usize {
        assert!(Instant::now() < deadline, "the play did not move");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The DC fix applied and playing inside the fixed range.
fn dc_fixed(name: &str) -> WaveApp {
    let mut app = checked(&scratch(name));
    let dc = row_of(&mut app, "DC offset");
    fix_row(&mut app, dc);
    play_from(&mut app, DC.start);
    app
}

#[test]
fn a_swap_plays_the_other_step_without_stopping_or_touching_the_document() {
    if ran_in_silent_child(module_path!(), "a_swap_plays_the_other_step_without_stopping_or_touching_the_document") {
        return;
    }
    let mut app = dc_fixed("ab-dc");
    let (steps_before, mean) = (steps(&mut app), left_mean(&app, DC));
    let fixed_peak = heard_peak(&mut app);
    for (side, louder) in [("before", true), ("after", false)] {
        let (at, underruns) = (app.player.position(), app.player.underruns());
        assert_eq!(ask(&mut app, &format!("CHECK ab {side}")), format!("OK source={side}"));
        assert!(app.player.is_playing(), "{side}: a swap does not stop the play");
        assert!(app.player.position() >= at, "{side}: went back from {at} to {}", app.player.position());
        let peak = heard_peak(&mut app);
        assert_eq!(peak > fixed_peak + 0.05, louder, "{side}: heard {peak}, the fixed step {fixed_peak}");
        assert_eq!(app.player.underruns(), underruns, "{side}");
    }
    assert_eq!(steps(&mut app), steps_before);
    assert_eq!(left_mean(&app, DC), mean);
    assert_eq!(field(&ask(&mut app, "CHECK state"), "stale="), "0");
}

#[test]
fn a_delete_fix_restarts_at_the_range_start_on_every_swap() {
    if ran_in_silent_child(module_path!(), "a_delete_fix_restarts_at_the_range_start_on_every_swap") {
        return;
    }
    let mut app = checked(&scratch("ab-delete"));
    let dead = row_of(&mut app, "Dead air");
    let start = rows(&mut app)[dead].1 as usize;
    fix_row(&mut app, dead);
    play_from(&mut app, start as u32 + 4 * RATE);
    for side in ["before", "after"] {
        assert_eq!(ask(&mut app, &format!("CHECK ab {side}")), format!("OK source={side}"));
        let at = app.player.position();
        assert!(app.player.is_playing() && (start..start + RATE as usize).contains(&at), "{side}: {at}, range start {start}");
    }
    // Paused: the place Resume carries on from moves to the range start too.
    std::thread::sleep(Duration::from_millis(1100));
    app.pause_play();
    assert_eq!(ask(&mut app, "CHECK ab before"), "OK source=before");
    assert_eq!(app.player.position(), start);
}

#[test]
fn the_comparison_ends_on_an_undo_an_edit_a_new_scan_or_another_document() {
    if ran_in_silent_child(module_path!(), "the_comparison_ends_on_an_undo_an_edit_a_new_scan_or_another_document") {
        return;
    }
    let none = "ERR CHECK ab needs a fix to compare";
    let mut app = checked(&scratch("ab-none"));
    assert_eq!(ask(&mut app, "CHECK ab before"), none);
    assert_eq!(ask(&mut app, "CHECK ab sideways"), "ERR CHECK ab before|after");

    for (name, end) in [
        ("ab-undo", "ACTION edit.undo"),
        ("ab-clear", "HISTORY_CLEAR"),
        ("ab-scan", "CHECK run"),
        ("ab-new", "ACTION file.new_audio"),
        ("ab-job", "JOB testslow 20"),
    ] {
        let mut app = dc_fixed(name);
        let fixed_peak = heard_peak(&mut app);
        assert_eq!(ask(&mut app, "CHECK ab before"), "OK source=before");
        if end == "ACTION file.new_audio" {
            app.new_audio_file(RATE, 1, 16, &app.ctx.clone()).expect("a new document");
            app.sync_ab();
        } else {
            assert!(ask(&mut app, end).starts_with("OK"), "{name}");
        }
        if end == "HISTORY_CLEAR" {
            app.sync_ab(); // the next frame
        }
        assert!(app.ab.is_none(), "{name}: still comparing");
        if end == "CHECK run" {
            // The play goes on, on the fixed audio again.
            assert!(app.player.is_playing(), "{name}");
            let peak = heard_peak(&mut app);
            assert!(peak < fixed_peak + 0.05, "{name}: still hears the old step ({peak})");
        }
        idle(&mut app);
        frames_until(&mut app, |a| !a.check_run.running());
        assert_eq!(ask(&mut app, "CHECK ab before"), none, "{name}");
    }
}

/// Draw the findings panel with `events`, returning where its text `label` was drawn.
fn findings_panel(app: &mut WaveApp, label: &str, events: Vec<egui::Event>) -> Option<egui::Pos2> {
    let ctx = app.ctx.clone();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 500.0));
    let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| app.panel_body("findings", ui));
    output.textures_delta.clear();
    output.shapes.iter().find_map(|s| match &s.shape {
        egui::Shape::Text(t) if t.galley.text() == label => Some(t.visual_bounding_rect().center()),
        _ => None,
    })
}

#[test]
fn the_findings_panel_toggle_swaps_the_player() {
    if ran_in_silent_child(module_path!(), "the_findings_panel_toggle_swaps_the_player") {
        return;
    }
    let mut app = dc_fixed("ab-panel");
    for (label, on_before) in [("Before", true), ("After", false)] {
        findings_panel(&mut app, label, Vec::new());
        let at = findings_panel(&mut app, label, Vec::new()).unwrap_or_else(|| panic!("no {label} button"));
        let press = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        findings_panel(&mut app, label, vec![egui::Event::PointerMoved(at), press(true)]);
        findings_panel(&mut app, label, vec![press(false)]);
        assert_eq!(app.ab.as_ref().map(|ab| ab.on_before), Some(on_before), "{label}");
        assert!(app.player.is_playing(), "{label}");
    }
}
