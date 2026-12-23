//! What fits in a docked panel.

use super::*;

/// The default left dock's width.
const NARROW: (f32, f32) = (220.0, 600.0);

#[test]
fn the_files_buttons_all_fit_the_default_dock() {
    let dir = scratch("files");
    let mut app = window(&dir);
    open_file(&mut app, &dir, "an-episode-with-a-very-long-descriptive-name-take-three.wav");
    let runs = draw(&mut app, NARROW, &mut panel("files"));
    for label in ["Open…", "Import…", "Close", reveal_label(), "Columns"] {
        assert!(whole(&runs, NARROW, label), "{label} is cut off");
    }
    // The long name is cut to its column, so the next column is in sight beside it.
    let name = runs.iter().find(|r| r.text.starts_with("an-episode")).expect("the name cell");
    assert!(name.rect.width() <= theme::metrics().text_field_standard_width, "the name is {} points wide", name.rect.width());
}

#[test]
fn the_markers_buttons_and_colours_fit_the_default_dock() {
    let dir = scratch("markers");
    let mut app = window(&dir);
    open_file(&mut app, &dir, "m.wav");
    let ctx = app.ctx.clone();
    app.run_action(ActionId::MarkerAdd, &ctx).expect("a marker");
    let id = app.editor.as_ref().and_then(|e| e.history.current().markers().id_at(0)).expect("its id");
    app.markers_ui.pick.ids = vec![id];
    let runs = draw(&mut app, NARROW, &mut panel("markers"));
    for label in ["Add", "Delete", "Merge", "To Range", "To Point", "No colour", "Description"] {
        assert!(whole(&runs, NARROW, label), "{label} is cut off");
    }
    let swatches = runs.iter().filter(|r| (r.text == "\u{25cb}" || r.text == "\u{25cf}") && r.rect.right() <= NARROW.0).count();
    assert_eq!(swatches, wavcraft_core::PALETTE.len(), "every swatch is in the dock");
}

#[test]
fn a_click_on_the_only_marker_picks_it() {
    let dir = scratch("pick");
    let mut app = window(&dir);
    open_file(&mut app, &dir, "p.wav");
    let ctx = app.ctx.clone();
    app.run_action(ActionId::MarkerAdd, &ctx).expect("a marker");
    app.markers_ui.pick.ids.clear();
    let mut body = panel("markers");
    let runs = draw(&mut app, NARROW, &mut body);
    let name = runs.iter().find(|r| r.text.starts_with("Marker ")).expect("the row").rect;
    // The row's lower half, where a floating scroll bar lay.
    click(&mut app, NARROW, egui::pos2(name.center().x, name.bottom() - 1.0), &mut body);
    assert_eq!(app.markers_ui.pick.ids.len(), 1, "the click picks the marker");
}

#[test]
fn properties_scroll_rather_than_outgrow_their_zone() {
    let dir = scratch("properties");
    let mut app = window(&dir);
    open_file(&mut app, &dir, "a-long-name-that-makes-the-path-wrap-onto-many-lines-in-a-narrow-panel.wav");
    let mut used = 0.0;
    draw(&mut app, (240.0, 120.0), &mut |app, ui| {
        app.panel_body("properties", ui);
        used = ui.min_rect().height();
    });
    assert!(used <= 120.0, "the body is {used} points tall in a 120 point zone");
}

#[test]
fn an_undocked_panel_opens_large_enough_for_its_controls() {
    let dir = scratch("float");
    let mut app = window(&dir);
    let ctx = app.ctx.clone();
    frame(&mut app, (1400.0, 900.0), vec![], &mut |_, _| {});
    for (id, least) in [("rack", [460.0, 600.0]), ("match", [340.0, 500.0])] {
        app.float_panel(&ctx, id, false);
        let size = app.layout.floats(&app.panels).iter().find(|f| f.id == id).map(|f| f.size).expect("floating");
        assert!(size[0] >= least[0] && size[1] >= least[1], "{id} opens at {size:?}");
    }
}

#[test]
fn the_workbench_tabs_use_the_panels_names() {
    let dir = scratch("workbench");
    let mut app = window(&dir);
    let runs = draw(&mut app, (268.0, 600.0), &mut |app, ui| app.workbench_left_bottom_pane(ui));
    for label in ["Match Loudness", "Episode Check"] {
        assert!(whole(&runs, (268.0, 600.0), label), "{label}");
    }
}

#[test]
fn an_undocked_body_taller_than_its_window_scrolls_to_its_end() {
    let dir = scratch("float-scroll");
    let mut app = window(&dir);
    let ctx = app.ctx.clone();
    app.layout.float("rack", Some(([10.0, 10.0], [480.0, 260.0]))).expect("floated");
    let size = (900.0, 700.0);
    let mut body = |app: &mut WaveApp, _: &mut egui::Ui| app.floating_windows(&ctx);
    let runs = draw(&mut app, size, &mut body);
    let over = at(&runs, "Load rack");
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -2000.0),
        phase: egui::TouchPhase::Move,
        modifiers: Default::default(),
    };
    frame(&mut app, size, vec![egui::Event::PointerMoved(over), wheel], &mut body);
    let runs = draw(&mut app, size, &mut body);
    assert!(whole(&runs, size, "Apply"), "Apply cannot be reached");
}
