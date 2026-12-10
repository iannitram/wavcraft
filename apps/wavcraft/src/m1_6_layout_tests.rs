//! M1.6 locked tests (#1683): the Podcast face lays out the editor and the current step's own panel
//! only, no Studio dock zones and no Window menu panels; Studio gets its own layout back.
//!
//! The signature these tests assume, in apps/wavcraft/src/faces.rs:
//!
//!     pub fn panels_shown(face: Face, step: Step) -> Vec<&'static str>
//!
//! (`Face` is `wavcraft_core::settings::Face`, the strings are panel ids of
//! `wavcraft_core::panels::REGISTRY`. A `&'static [&'static str]` return compiles here too.)

use super::*;
use wavcraft_core::{AudioBuffer, Document};

const SCREEN: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// An editor this wide has no side panel beside it (the window is 1280 wide).
const FULL_WIDTH: f32 = 1240.0;

/// The Studio panels that no Podcast step may bring along.
const STUDIO_ONLY: [&str; 12] =
    ["history", "files", "tools", "markers", "playlist", "rack", "selection", "freq", "properties", "transport", "time", "zoom"];

/// A folder for one test, removed when it ends. Declare it before the window.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-m1-6-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A Studio window with the default layout (whatever the machine's own settings file says), a
/// one-second document open, and its settings file and session folder in `scratch`.
fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = Some(scratch.0.join("settings.txt"));
    app.recent_path = None;
    app.settings = settings::Settings::default();
    app.face = settings::Face::Studio;
    app.layout = Layout::default();
    app.panels = PanelSet::default();
    app.meters.show_levels = true;
    app.meters.show_stats = false;
    app.show_mixer = false;
    app.show_metadata = false;
    let ctx = app.ctx.clone();
    let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![vec![0.0; 48_000]] }).expect("a document").state;
    app.add_document(state, &ctx);
    while app.rebuilding.is_some() {
        app.finish_rebuild();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    app
}

/// One control line that must be accepted.
fn ask(app: &mut WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    assert!(!answer.starts_with("ERR"), "{line}: {answer}");
    answer
}

/// A `key=value` field of a control answer.
fn field(answer: &str, key: &str) -> String {
    answer.split_whitespace().find_map(|w| w.strip_prefix(&format!("{key}=")).map(str::to_string)).unwrap_or_default()
}

/// What one drawn frame of the window held.
struct Drawn {
    texts: Vec<(String, egui::Pos2)>,
    editor: Option<egui::Rect>,
    zones: Vec<(DockSide, egui::Rect)>,
    tabs: Vec<String>,
}

impl Drawn {
    fn has(&self, text: &str) -> bool {
        self.texts.iter().any(|(t, _)| t == text)
    }

    /// The editor's rectangle; the test fails when the frame drew no editor.
    fn editor_rect(&self) -> egui::Rect {
        self.editor.unwrap_or_else(|| panic!("the frame draws no editor; drawn: {:?}", self.texts))
    }

    /// The text drawn over the editor's area.
    fn editor_texts(&self) -> Vec<String> {
        let area = self.editor_rect();
        let mut texts: Vec<String> = self.texts.iter().filter(|(_, at)| area.contains(*at)).map(|(t, _)| t.clone()).collect();
        texts.sort();
        texts
    }
}

fn collect_text(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Pos2)>) {
    match shape {
        egui::epaint::Shape::Text(text) => {
            let rect = egui::Rect::from_min_size(text.pos, text.galley.size());
            out.push((text.galley.text().to_string(), rect.center()));
        }
        egui::epaint::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect_text(s, out)),
        _ => {}
    }
}

/// Draw whole frames the way eframe does and read back the last one. A new panel or floating
/// window only settles after a frame or two, so run four.
fn draw(app: &mut WaveApp) -> Drawn {
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let mut texts = Vec::new();
    for _ in 0..4 {
        <WaveApp as eframe::App>::logic(app, &ctx, &mut frame);
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| <WaveApp as eframe::App>::ui(app, ui, &mut frame));
        output.textures_delta.clear();
        texts.clear();
        for shape in &output.shapes {
            collect_text(&shape.shape, &mut texts);
        }
    }
    Drawn { texts, editor: app.editor_screen_rect, zones: app.zone_rects.clone(), tabs: app.tab_rects.iter().map(|(id, _)| id.clone()).collect() }
}

/// Whether the Match Loudness panel's body is in the frame.
fn draws_match(frame: &Drawn) -> bool {
    frame.has("Match to") && frame.has("Target loudness")
}

/// No dock zone, no tab of a Studio panel, and an editor.
fn assert_no_studio_layout(frame: &Drawn, at: &str) {
    assert!(frame.zones.is_empty(), "{at}: Podcast draws no Studio dock zone: {:?}", frame.zones);
    for id in &frame.tabs {
        assert!(!STUDIO_ONLY.contains(&id.as_str()), "{at}: Podcast draws no {id} tab: {:?}", frame.tabs);
    }
    frame.editor_rect();
}

/// Catches: a `panels_shown` that gives Podcast the Studio list, gives Publish no Match Loudness,
/// adds a Studio panel to any step, gives a step more than one panel of its own, or cuts Studio
/// down to some of its panels (for any step).
#[test]
fn podcast_shows_no_studio_panel() {
    use crate::faces::{Step, panels_shown};
    use wavcraft_core::settings::Face;

    assert_eq!(panels_shown(Face::Podcast, Step::Record), ["waveform"]);
    assert_eq!(panels_shown(Face::Podcast, Step::Publish), ["waveform", "match"]);
    for step in Step::ALL {
        let shown = panels_shown(Face::Podcast, step);
        for id in ["history", "files", "tools", "markers", "playlist"] {
            assert!(!shown.iter().any(|s| *s == id), "Podcast {step:?} lists {id}");
        }
        assert_eq!(shown.first().copied(), Some("waveform"), "Podcast {step:?} lists the editor first");
        assert!(shown.len() <= 2, "Podcast {step:?} lists the editor and its own panel only: {:?}", &shown[..]);
        for id in shown.iter() {
            assert!(panels::by_id(id).is_some(), "Podcast {step:?} lists {id}, which is no panel");
        }
    }
    let set = PanelSet::default();
    let mut offered: Vec<&str> = panels::REGISTRY.iter().map(|p| p.id).filter(|id| set.offers(id)).collect();
    offered.sort_unstable();
    for step in Step::ALL {
        let mut studio = panels_shown(Face::Studio, step).to_vec();
        studio.sort_unstable();
        assert_eq!(studio, offered, "Studio lists every offered panel ({step:?})");
    }
}

/// Catches: a `PANELS` reply that still lists the Studio zones in Podcast, and a Podcast face that
/// empties the zones and does not give them back to Studio.
#[test]
fn podcast_lays_out_no_dock_zone() {
    let scratch = Scratch::new("panels-reply");
    let mut app = a_window(&scratch);
    let before = ask(&mut app, "PANELS");
    for zone in ["zone.left", "zone.right", "zone.bottom"] {
        assert_ne!(field(&before, zone), "-", "Studio starts with panels in {zone}: {before}");
    }

    ask(&mut app, "FACE podcast");
    let podcast = ask(&mut app, "PANELS");
    for zone in ["zone.left", "zone.right", "zone.bottom"] {
        assert_eq!(field(&podcast, zone), "-", "Podcast has no {zone}: {podcast}");
    }

    ask(&mut app, "FACE studio");
    assert_eq!(ask(&mut app, "PANELS"), before, "Studio gets its panels back");
}

/// Catches: only the `PANELS` reply changed while the frame still draws the zones, zones hidden
/// at Record but drawn at another step, and a Podcast frame with no editor or with a side panel
/// left beside the editor at Record.
#[test]
fn podcast_frame_draws_no_dock_zone_at_any_step() {
    let scratch = Scratch::new("frame-steps");
    let mut app = a_window(&scratch);
    let studio = draw(&mut app);
    assert_eq!(studio.zones.len(), 3, "the Studio frame draws three zones");
    assert!(studio.editor_rect().width() < FULL_WIDTH, "the Studio editor has panels beside it");

    ask(&mut app, "FACE podcast");
    for step in ["record", "clean", "check", "publish"] {
        ask(&mut app, &format!("STEP {step}"));
        let frame = draw(&mut app);
        assert_no_studio_layout(&frame, step);
    }

    ask(&mut app, "STEP record");
    let record = draw(&mut app);
    assert!(record.tabs.is_empty(), "Record has no panel of its own: {:?}", record.tabs);
    let editor = record.editor_rect();
    assert!(editor.width() >= FULL_WIDTH, "at Record nothing is beside the editor: {editor:?}");
    assert!(!draws_match(&record), "Record draws no Match Loudness panel");
}

/// Catches: Publish drawn without its Match Loudness panel (all panels dropped), the panel left to
/// the user's Studio choice (closed there, so missing here), the panel staying on after the step
/// changes, and the user's closed panel being reopened in Studio.
#[test]
fn podcast_publish_draws_the_match_panel_and_no_other_step_does() {
    let scratch = Scratch::new("publish");
    let mut app = a_window(&scratch);
    // The two texts below are how a drawn Match Loudness panel is told: Studio draws them.
    ask(&mut app, "PANEL activate match");
    assert!(draws_match(&draw(&mut app)), "Studio draws the Match Loudness panel when its tab is in front");
    app.set_panel("match", false);
    assert!(!draws_match(&draw(&mut app)), "and not once it is closed");

    ask(&mut app, "FACE podcast");
    ask(&mut app, "STEP publish");
    let publish = draw(&mut app);
    assert!(draws_match(&publish), "Publish draws the Match Loudness panel; drawn: {:?}", publish.texts);
    assert_no_studio_layout(&publish, "publish");
    assert!(publish.tabs.iter().all(|id| id == "match"), "Publish draws no other panel's tab: {:?}", publish.tabs);

    for step in ["record", "clean", "check"] {
        ask(&mut app, &format!("STEP {step}"));
        assert!(!draws_match(&draw(&mut app)), "{step} draws no Match Loudness panel");
    }

    ask(&mut app, "FACE studio");
    assert!(!app.panels.is_shown("match"), "the panel the user closed stays closed in Studio");
}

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

/// The settings file's lines that keep the panel choices.
fn panel_settings(scratch: &Scratch) -> Vec<String> {
    let text = std::fs::read_to_string(scratch.0.join("settings.txt")).expect("the settings file");
    let keys = ["hidden_panels", "panel_layout", "zone_sizes", "show_levels"];
    text.lines().filter(|l| keys.iter().any(|k| l.starts_with(k))).map(str::to_string).collect()
}

/// Catches: Podcast done by closing, moving or resetting the Studio panels, so Studio comes back
/// with the default layout or with panels missing, now or after a restart (the settings file).
#[test]
fn switching_back_to_studio_restores_what_was_there() {
    let scratch = Scratch::new("restore");
    let mut app = a_window(&scratch);
    app.set_panel("history", false);
    ask(&mut app, "PANEL move markers right");
    ask(&mut app, "PANEL float tools 400 200 320 260");
    app.show_metadata = true;
    app.show_mixer = true;
    let before = draw(&mut app);
    let reply = ask(&mut app, "PANELS");
    let saved = panel_settings(&scratch);
    assert!(!saved.is_empty(), "the panel choices are in the settings file");

    ask(&mut app, "FACE podcast");
    assert_no_studio_layout(&draw(&mut app), "a custom layout");
    ask(&mut app, "STEP publish");
    draw(&mut app);
    assert_eq!(panel_settings(&scratch), saved, "Podcast does not change the saved Studio layout");

    ask(&mut app, "FACE studio");
    let after = draw(&mut app);
    assert_eq!(ask(&mut app, "PANELS"), reply, "the panels are as they were");
    assert_eq!(after.zones, before.zones, "the zones are drawn as they were");
    assert_eq!(after.tabs, before.tabs, "the tabs are as they were");
    assert_eq!(after.editor, before.editor, "the editor is where it was");
    assert!(after.has("Dock"), "the floating panel is back");
    assert!(app.show_metadata && app.show_mixer, "the metadata and Mixer panels are still on");
}
