//! M1.6 tests verifying Podcast hides Window-menu panels, spectral display, and Studio panes.

use super::*;

/// Every Window menu panel on (levels, mixer, a floating panel), plus the metadata side panel.
fn open_everything(app: &mut WaveApp) {
    for p in panels::REGISTRY.iter().filter(|p| p.id != "spectral") {
        app.panels.set(p.id, true);
    }
    app.layout.float("history", Some(([400.0, 200.0], [320.0, 260.0]))).expect("History floats");
    app.meters.show_levels = true;
    app.show_mixer = true;
    app.show_metadata = true;
}

fn close_everything(app: &mut WaveApp) {
    for p in panels::REGISTRY.iter().filter(|p| p.id != "spectral") {
        app.panels.set(p.id, false);
    }
    app.meters.show_levels = false;
    app.show_mixer = false;
    app.show_metadata = false;
}

/// Catches: only the three dock zones skipped, with the Levels panel, the Mixer panel, the
/// metadata panel or a floating panel still drawn in Podcast.
#[test]
fn podcast_frame_draws_no_window_menu_panel() {
    let scratch = Scratch::new("window-menu");
    let mut app = a_window(&scratch);
    app.panels.set("spectral", false);

    // Studio shows the difference, so the two states below are really different.
    open_everything(&mut app);
    let studio_open = draw(&mut app);
    assert!(studio_open.has("Dock"), "Studio draws the floating panel");
    close_everything(&mut app);
    let studio_closed = draw(&mut app);
    assert_ne!(studio_open.editor_rect(), studio_closed.editor_rect(), "in Studio the panels take room from the editor");

    ask(&mut app, "FACE podcast");
    let closed = draw(&mut app);
    open_everything(&mut app);
    let open = draw(&mut app);
    assert!(!open.has("Dock"), "Podcast draws no floating panel: {:?}", open.texts);
    assert_no_studio_layout(&open, "everything open");
    assert_eq!(open.editor_rect(), closed.editor_rect(), "no Window menu panel takes room from the Podcast editor");
    assert_eq!(open.editor_texts(), closed.editor_texts(), "no Window menu panel is drawn over the Podcast editor");
}

/// Catches: the spectral display, a Window menu entry that `panels_shown` does not list for
/// Podcast, still splitting the Podcast editor; and the Studio choice being switched off for it.
#[test]
fn podcast_editor_draws_no_spectral_display() {
    let scratch = Scratch::new("spectral");
    let mut app = a_window(&scratch);
    app.panels.set("spectral", true);
    let studio_on = draw(&mut app);
    app.panels.set("spectral", false);
    let studio_off = draw(&mut app);
    assert_ne!(studio_on.editor_texts(), studio_off.editor_texts(), "in Studio the spectral display changes the editor");

    ask(&mut app, "FACE podcast");
    let off = draw(&mut app);
    app.panels.set("spectral", true);
    let on = draw(&mut app);
    assert_eq!(on.editor_texts(), off.editor_texts(), "the Podcast editor is the waveform only");

    ask(&mut app, "FACE studio");
    assert!(app.panels.is_shown("spectral"), "Studio still has the spectral display on");
}

/// Catches: only the zone calls skipped, so a panel maximised in Studio still fills the Podcast
/// window in place of the editor; and Podcast un-maximising the panel for good.
#[test]
fn podcast_ignores_a_panel_maximised_in_studio() {
    let scratch = Scratch::new("maximised");
    let mut app = a_window(&scratch);
    ask(&mut app, "PANEL maximize history");
    let before = ask(&mut app, "PANELS");
    assert_eq!(field(&before, "maximized"), "history", "{before}");

    ask(&mut app, "FACE podcast");
    let frame = draw(&mut app);
    assert_no_studio_layout(&frame, "history maximised");
    assert!(!frame.has("Restore (`)"), "Podcast draws no maximised panel: {:?}", frame.texts);
    assert!(frame.editor_rect().width() >= FULL_WIDTH, "the editor fills the window: {:?}", frame.editor);

    ask(&mut app, "FACE studio");
    assert_eq!(ask(&mut app, "PANELS"), before, "History is still maximised in Studio");
}

/// Catches: only the standard layout changed, so the two-pane layout keeps its Studio side panes
/// in Podcast (or loses the Publish step's panel), or does not come back in Studio.
#[test]
fn podcast_has_no_studio_panes_in_the_two_pane_layout() {
    let scratch = Scratch::new("two-pane");
    let mut app = a_window(&scratch);
    app.settings.layout_style = settings::LayoutStyle::Workbench;
    // Texts only the side and bottom panes draw ("Favorites" is also a menu).
    let panes = ["Effects Rack", "Properties", "Selection/View"];
    let studio = draw(&mut app);
    for text in panes {
        assert!(studio.has(text), "the Studio two-pane layout draws its {text} pane");
    }

    ask(&mut app, "FACE podcast");
    let record = draw(&mut app);
    for text in panes {
        assert!(!record.has(text), "Podcast draws no {text} pane: {:?}", record.texts);
    }
    assert!(record.editor_rect().width() >= FULL_WIDTH, "nothing is beside the editor: {:?}", record.editor);
    ask(&mut app, "STEP publish");
    let publish = draw(&mut app);
    assert!(draws_match(&publish), "Publish draws the Match Loudness panel; drawn: {:?}", publish.texts);
    publish.editor_rect();

    ask(&mut app, "FACE studio");
    assert!(draw(&mut app).has("Effects Rack"), "Studio gets its side panes back");
}
