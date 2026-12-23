//! The finder cuts audio only when asked: Shorten Pauses To by its Shorten button or Enter, never
//! by leaving the field, and Remove Selected only with a row ticked. It stays in sight under a long
//! transcript.

use super::*;

/// The centre of the field: the drawn run that reads its number.
fn field_at(ctx: &egui::Context, rows: &[FinderRow], finder: &mut Finder) -> egui::Pos2 {
    let (_, output) = finder_frame(ctx, rows, finder, vec![]);
    let value = finder.shorten_ms.to_string();
    match drawn_texts(&output).into_iter().find(|(text, _)| *text == value) {
        Some((_, rect)) => rect.center(),
        None => panic!("the field does not show {value:?}"),
    }
}

#[test]
fn leaving_the_field_cuts_nothing() {
    let ctx = egui::Context::default();
    let rows = finder_rows(&finder_words());
    let mut finder = Finder { ticked: Vec::new(), shorten_ms: 500 };
    let _ = finder_frame(&ctx, &rows, &mut finder, vec![]);
    let field = field_at(&ctx, &rows, &mut finder);
    assert_eq!(finder_click(&ctx, &rows, &mut finder, field), None, "a click into the field asks for nothing");
    let elsewhere = egui::pos2(300.0, 470.0);
    let mut asked = vec![finder_click(&ctx, &rows, &mut finder, elsewhere)];
    for _ in 0..3 {
        asked.push(finder_frame(&ctx, &rows, &mut finder, vec![]).0);
    }
    assert!(asked.iter().all(Option::is_none), "leaving the field must ask for nothing: {asked:?}");
}

#[test]
fn the_field_starts_at_half_a_second() {
    assert_eq!(Finder::default().shorten_ms, 500);
}

#[test]
fn the_shorten_button_and_enter_ask_for_it() {
    let ctx = egui::Context::default();
    let rows = finder_rows(&finder_words());
    let mut finder = Finder::default();
    let (_, output) = finder_frame(&ctx, &rows, &mut finder, vec![]);
    let button = button_rect(&output, "Shorten").center();
    assert_eq!(finder_click(&ctx, &rows, &mut finder, button), Some(FinderAction::Shorten(500)));

    let field = field_at(&ctx, &rows, &mut finder);
    let _ = finder_click(&ctx, &rows, &mut finder, field);
    let _ = finder_frame(&ctx, &rows, &mut finder, vec![]);
    let enter = egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    assert_eq!(finder_frame(&ctx, &rows, &mut finder, vec![enter]).0, Some(FinderAction::Shorten(500)));
}

#[test]
fn remove_selected_is_off_with_nothing_ticked() {
    let ctx = egui::Context::default();
    let rows = finder_rows(&finder_words());
    let mut finder = Finder::default();
    let (_, output) = finder_frame(&ctx, &rows, &mut finder, vec![]);
    let button = button_rect(&output, "Remove Selected").center();
    assert_eq!(finder_click(&ctx, &rows, &mut finder, button), None);
}

#[test]
fn the_finder_is_in_sight_under_a_long_transcript() {
    let words: Vec<Word> = (0..2_000u64).map(|i| Word { text: "um".to_string(), start: i * 100, end: i * 100 + 50 }).collect();
    let rows = finder_rows(&Transcript::new(48_000, words.clone()));
    let ctx = egui::Context::default();
    let mut finder = Finder::default();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320.0, 480.0));
    let mut output = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        let _ = crate::transcript_panel::words_and_finder(ui, &words, None, &[], &rows, &mut finder);
    });
    output.textures_delta.clear();
    for label in ["Fillers and Pauses", "Remove All", "Shorten"] {
        assert!(screen.contains_rect(button_rect(&output, label)), "{label} is out of sight");
    }
}
