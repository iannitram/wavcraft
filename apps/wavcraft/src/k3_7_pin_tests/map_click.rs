//! Tests for pointer clicks on Episode Map finding pins and empty map regions.

use super::map_helpers::{checked_row, click_map, draw_map, list_rows, pin_spans, reset, rows_for_span, strip_y};
use super::*;

#[test]
fn a_click_on_a_finding_pin_selects_its_range() {
    // Catches: a click on a finding pin scrolling the view instead of selecting the finding, and a
    // click that selects without the rest of `CHECK click` (the checked row and playing).
    if ran_in_silent_child("map_click", "a_click_on_a_finding_pin_selects_its_range") {
        return;
    }
    let mut app = checked(&scratch("click-pin"));
    let frames = app.doc.as_ref().map(|d| d.frames()).expect("a document") as f64;
    draw_map(&mut app);
    let pins = pin_spans(&mut app);
    let rows = list_rows(&mut app);
    assert_eq!(pins.len(), 4, "each of the four findings is drawn as a pin");
    for (a, b) in &pins {
        let matching = rows_for_span(&rows, *a, *b, frames);
        let (start, end) = rows[matching[0]];
        reset(&mut app);
        let centre = (*a + *b) as f32 / 2.0 / 1000.0 * MAP_W;
        click_map(&mut app, egui::pos2(centre, strip_y()));
        assert_eq!(selection(&mut app), format!("{start}-{end}"), "a click on the pin at {a}-{b} selects its finding");
        let row = checked_row(&mut app);
        assert!(matching.iter().any(|i| i.to_string() == row), "the checked row {row} is one of the rows {matching:?} at {a}-{b}");
        assert_eq!(field(&ask(&mut app, "STATE"), "playing"), "1", "a click on the pin at {a}-{b} starts playing");
    }
}

#[test]
fn a_click_away_from_every_pin_only_scrolls_the_view() {
    // guard: already true
    // Catches: the map swallowing a click that is not on a pin (it must keep scrolling the view).
    if ran_in_silent_child("map_click", "a_click_away_from_every_pin_only_scrolls_the_view") {
        return;
    }
    let mut app = checked(&scratch("scroll"));
    draw_map(&mut app);
    let pins = pin_spans(&mut app);
    assert!(!pins.is_empty(), "the findings are drawn as pins");
    let before_selection = selection(&mut app);
    let before_view = field(&ask(&mut app, "STATE"), "view");
    // Near the right edge: past every pin (the last ends well before it) and past the view handle.
    click_map(&mut app, egui::pos2(MAP_W * 0.95, strip_y()));
    let state = ask(&mut app, "STATE");
    assert_eq!(selection(&mut app), before_selection, "a click away from the pins leaves the selection alone");
    assert_ne!(field(&state, "view"), before_view, "the click scrolled the view: {before_view} -> {}", field(&state, "view"));
}
