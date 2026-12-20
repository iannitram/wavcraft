//! M1.6 locked tests (#1683): the Podcast face lays out the editor and the current step's own panel
//! only, no Studio dock zones and no Window menu panels; Studio gets its own layout back.
//!
//! The signature these tests assume, in apps/wavcraft/src/faces/layout.rs:
//!
//!     pub fn panels_shown(face: Face, step: Step) -> Vec<&'static str>
//!
//! (`Face` is `wavcraft_core::settings::Face`, the strings are panel ids of
//! `wavcraft_core::panels::REGISTRY`. A `&'static [&'static str]` return compiles here too.)

use super::*;
use wavcraft_core::{AudioBuffer, Document};

#[path = "m1_6_layout_tests/dock_zones.rs"]
mod dock_zones;
#[path = "m1_6_layout_tests/frame_probe.rs"]
mod frame_probe;
#[path = "m1_6_layout_tests/restore_layout.rs"]
mod restore_layout;
#[path = "m1_6_layout_tests/window_and_panes.rs"]
mod window_and_panes;

use frame_probe::*;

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
