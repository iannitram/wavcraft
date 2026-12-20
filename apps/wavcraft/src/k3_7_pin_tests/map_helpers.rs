//! Shared Episode Map and `CHECK list` helpers for K3.7 pin tests.

use super::*;

/// The rows of `CHECK list` as `(start, end)` frames, in order.
pub(super) fn list_rows(app: &mut WaveApp) -> Vec<(u64, u64)> {
    let list = ask(app, "CHECK list");
    let rest = list.strip_prefix("OK rows=").unwrap_or_else(|| panic!("CHECK list answers with its rows: {list}"));
    let items = rest.split_once(' ').map_or("", |(_, items)| items);
    items
        .split(';')
        .filter(|row| !row.is_empty())
        .map(|row| {
            let mut fields = row.split(',');
            fields.next().expect("a row index");
            fields.next().expect("a kind");
            let start = fields.next().expect("a start").parse().expect("a start frame");
            let end = fields.next().expect("an end").parse().expect("an end frame");
            (start, end)
        })
        .collect()
}

/// The `CHECK list` rows (indices) whose range lands at the pin span `a-b`, thousandths of the
/// strip, for a file of `frames` frames (the same thousandths the navigator reports through
/// `EPISODEMAP`). The two rows of a clip share a range, so their pins share a span.
pub(super) fn rows_for_span(rows: &[(u64, u64)], a: u64, b: u64, frames: f64) -> Vec<usize> {
    let thousandths = |frame: u64| (frame as f64 / frames * 1000.0).round() as u64;
    let found: Vec<usize> = (0..rows.len()).filter(|&i| thousandths(rows[i].0) == a && thousandths(rows[i].1) == b).collect();
    assert!(!found.is_empty(), "no CHECK list row matches the pin span {a}-{b}");
    found
}

/// The row `CHECK state` reports as the checked one (`-` for none).
pub(super) fn checked_row(app: &mut WaveApp) -> String {
    field(&ask(app, "CHECK state"), "row")
}

/// Move the selection off every finding and stop playback, so the next pin has to set both.
pub(super) fn reset(app: &mut WaveApp) {
    assert_eq!(ask(app, "SELECT 1000 2000"), "OK selection=1000-2000");
    let _ = ask(app, "PLAYBACK STOP");
    assert_eq!(field(&ask(app, "STATE"), "playing"), "0", "playback stopped before the pin");
}

/// The finding pins the navigator last drew, as `(start, end)` spans in thousandths of the strip.
pub(super) fn pin_spans(app: &mut WaveApp) -> Vec<(u64, u64)> {
    let answer = ask(app, "EPISODEMAP");
    field(&answer, "pin_spans")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| {
            let (a, b) = s.split_once('-').expect("a start-end pin span");
            (a.parse().expect("a start"), b.parse().expect("an end"))
        })
        .collect()
}

/// One frame of the navigator on a 1400 x 800 screen, with `events`: the Episode Map and its pins
/// are painted as they are in the window.
pub(super) fn map_frame(app: &mut WaveApp, events: Vec<egui::Event>) {
    let ctx = app.ctx.clone();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(MAP_W, MAP_H));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ui| app.navigator(ui));
    output.textures_delta.clear();
}

/// One frame that only paints the Episode Map, so `EPISODEMAP` sees the pins.
pub(super) fn draw_map(app: &mut WaveApp) {
    map_frame(app, Vec::new());
}

/// The pointer events of a press or a release at `pos`.
pub(super) fn pointer(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
    ]
}

/// A real pointer click on the navigator at `pos`: a press frame then a release frame.
pub(super) fn click_map(app: &mut WaveApp, pos: egui::Pos2) {
    map_frame(app, pointer(pos, true));
    map_frame(app, pointer(pos, false));
}

/// The y inside the navigator strip, between its top and bottom edges.
pub(super) fn strip_y() -> f32 {
    theme::metrics().nav_height / 2.0
}
