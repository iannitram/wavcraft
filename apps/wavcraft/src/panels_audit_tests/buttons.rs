//! The panels' buttons and names.

use super::*;

const WIDE: (f32, f32) = (480.0, 640.0);

#[test]
fn an_empty_result_panel_offers_its_command_or_asks_for_a_file() {
    let dir = scratch("empty");
    let mut app = window(&dir);
    for id in ["findings", "transcript"] {
        let runs = draw(&mut app, WIDE, &mut panel(id));
        assert!(whole(&runs, WIDE, "Open a file first."), "{id} with no file");
    }
    open_file(&mut app, &dir, "e.wav");
    for (id, button) in [("findings", "Run Episode Check"), ("transcript", "Transcribe")] {
        let runs = draw(&mut app, WIDE, &mut panel(id));
        assert!(whole(&runs, WIDE, button), "{id} has no {button} button");
    }
}

#[test]
fn the_markers_add_button_adds_one() {
    let dir = scratch("add");
    let mut app = window(&dir);
    open_file(&mut app, &dir, "a.wav");
    let mut body = panel("markers");
    let runs = draw(&mut app, WIDE, &mut body);
    assert!(runs.iter().any(|r| r.text == "Press M to add a marker."), "the empty panel says how");
    click(&mut app, WIDE, at(&runs, "Add"), &mut body);
    assert_eq!(app.editor.as_ref().map(|e| e.history.current().markers().len()), Some(1));
}

#[test]
fn the_transport_has_a_record_button_and_the_zoom_panel_the_view_menu_names() {
    let dir = scratch("transport");
    let mut app = window(&dir);
    let runs = draw(&mut app, WIDE, &mut panel("transport"));
    assert!(whole(&runs, WIDE, "● Record"));
    let runs = draw(&mut app, NARROW_ZOOM, &mut panel("zoom"));
    for label in ["Zoom In at In Point", "Zoom Out Full", "Zoom In Vertically", "Zoom to Selection", "100 ms", "2 min"] {
        assert!(whole(&runs, NARROW_ZOOM, label), "{label} is missing or cut");
    }
}

const NARROW_ZOOM: (f32, f32) = (240.0, 640.0);

#[test]
fn metadata_names_its_groups_and_keeps_apply_in_sight() {
    let dir = scratch("metadata");
    let mut app = window(&dir);
    open_file(&mut app, &dir, "md.wav");
    let size = (320.0, 500.0);
    let mut body = |app: &mut WaveApp, ui: &mut egui::Ui| app.metadata_panel(ui);
    let runs = draw(&mut app, size, &mut body);
    assert!(whole(&runs, size, "Apply"), "Apply is below the fields, out of sight");
    assert!(whole(&runs, size, "File information"));
    assert!(whole(&runs, size, "Description"), "labels are in sentence case");
    assert!(!runs.iter().any(|r| r.text == "Changes not applied yet"));
    // Nothing typed: Apply does nothing.
    click(&mut app, size, at(&runs, "Apply"), &mut body);
    let stored = app.editor.as_ref().and_then(|e| e.history.current().source().meta.get("description"));
    assert_eq!(stored.unwrap_or_default(), "");
    app.meta_draft[0] = "typed".to_string();
    let runs = draw(&mut app, size, &mut body);
    assert!(whole(&runs, size, "Changes not applied yet"));
    // The tick list names the fields as the list below it does.
    click(&mut app, size, at(&runs, "Fields shown"), &mut body);
    let tall = (320.0, 1600.0);
    let runs = draw(&mut app, tall, &mut body);
    assert!(!runs.iter().any(|r| r.text == "description"), "a raw key is shown");
    assert!(runs.iter().filter(|r| r.text == "Description").count() >= 2, "ticked list and field");
}

#[test]
fn match_to_true_peak_greys_out_the_loudness_rows() {
    let dir = scratch("match");
    let mut app = window(&dir);
    let size = (400.0, 640.0);
    let mut body = panel("match");
    let drag = |app: &mut WaveApp, body: &mut dyn FnMut(&mut WaveApp, &mut egui::Ui)| {
        let runs = draw(app, size, body);
        let value = at(&runs, "-16.0");
        click(app, size, value, body);
        app.ctx.text_edit_focused()
    };
    assert!(drag(&mut app, &mut body), "the target takes typing in loudness mode");
    let runs = draw(&mut app, size, &mut body);
    click(&mut app, size, at(&runs, "ITU-R BS.1770-3 Loudness"), &mut body);
    let runs = draw(&mut app, size, &mut body);
    click(&mut app, size, at(&runs, "True Peak Amplitude"), &mut body);
    assert!(!drag(&mut app, &mut body), "the target is disabled in True Peak mode");
}

#[test]
fn the_episode_check_summary_is_ready_only_when_it_passes() {
    let dir = scratch("summary");
    let mut app = window(&dir);
    for (lufs, heading) in [(-16.0, "Ready to publish"), (-13.0, "Not ready yet")] {
        let loudness = wavcraft_core::loudness::Loudness {
            frames: 48_000,
            integrated_lufs: lufs,
            range_lu: 4.0,
            true_peak_dbtp: -3.0,
            sample_peak_dbfs: -3.0,
            max_momentary_lufs: -12.0,
        };
        let report = wavcraft_core::check::Report { findings: Vec::new(), truncated: false };
        let summary = wavcraft_core::check::summary::Summary::new(&loudness, 2, &report);
        let runs = draw(&mut app, WIDE, &mut |_, ui| crate::check_panel::summary_box(ui, &summary));
        assert!(whole(&runs, WIDE, heading), "{lufs} LUFS is headed {heading}");
    }
}

#[test]
fn the_transports_marker_hints_give_their_keys() {
    let dir = scratch("hints");
    let mut app = window(&dir);
    open_file(&mut app, &dir, "h.wav");
    let mut body = panel("transport");
    let runs = draw(&mut app, WIDE, &mut body);
    let over = at(&runs, "Marker ▶");
    frame(&mut app, WIDE, vec![egui::Event::PointerMoved(over)], &mut body);
    for _ in 0..60 {
        frame(&mut app, WIDE, vec![], &mut body);
    }
    let runs = frame(&mut app, WIDE, vec![], &mut body);
    let keys = app.keymap.menu_text(Command::Action(ActionId::MarkerNext), cfg!(target_os = "macos"));
    assert!(!keys.is_empty());
    assert!(runs.iter().any(|r| r.text.contains("next marker") && r.text.contains(&keys)), "no key in the hint");
}
