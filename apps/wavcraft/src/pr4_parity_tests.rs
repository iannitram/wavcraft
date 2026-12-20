//! Regression tests for PR #1 Audition UI parity bug fixes:
//! - Bug 1: Horizontal scrolling in Multitrack shifts timeline lanes while keeping track headers pinned.
//! - Bug 2: Parametric Equalizer opens its custom graph + 9-column UI without panicking.
//! - Bug 4: Live Multitrack playback hot-swaps immediately when clips are edited.
//! - Bug 5a: Selecting Invert (or any effect) in the Effects Rack never blows up `workbench-left` width.
//! - Bug 5b: In Multitrack mode, the Effects Rack targets Track/Clip effects and never alters the
//!   Waveform Editor document.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub(super) use super::*;
use std::path::PathBuf;

#[path = "pr4_parity_tests/multitrack_and_hud.rs"]
mod multitrack_and_hud;
#[path = "pr4_parity_tests/rack_and_eq.rs"]
mod rack_and_eq;

/// Temporary scratch directory removed when dropped.
pub(super) struct Scratch(PathBuf);

impl Scratch {
    /// Create a clean scratch directory for a PR4 parity regression test.
    pub(super) fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("wavcraft-pr4-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        Self(dir)
    }
}

impl Drop for Scratch {
    /// Remove the scratch directory and its contents.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Construct a headless Workbench `WaveApp` configured for PR4 parity tests.
pub(super) fn new_workbench_app(scratch: &Scratch) -> (WaveApp, egui::Context, eframe::Frame) {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app.settings.theme = settings::Theme::Charcoal;
    app.settings.layout_style = settings::LayoutStyle::Workbench;
    app.settings.ui_accent = settings::UiAccent::Green;
    let ctx = app.ctx.clone();
    let frame = eframe::Frame::_new_kittest();
    (app, ctx, frame)
}
