//! Application startup orchestration for `WaveApp::new`.

mod build;
mod config;

use crate::app::*;

impl WaveApp {
    /// `session_dir`: the `--session-dir` flag, which wins over the environment variable and the
    /// settings file for this run.
    /// `reset_preferences`: the `--reset-preferences` flag, which moves the settings file aside
    /// before it is read.
    pub fn new(cc: &eframe::CreationContext<'_>, file: Option<PathBuf>, session_dir: Option<PathBuf>, reset_preferences: bool) -> WaveApp {
        theme::install_system_fallback_fonts(&cc.egui_ctx);
        let cfg = config::load_startup(&cc.egui_ctx, session_dir, reset_preferences);
        let mut app = build::build_wave_app(cc, cfg);
        app.meters.show_levels = app.settings.show_levels;
        app.mtv.take_dir = app.sessions.path.join("takes");
        if app.reconcile_floats() {
            app.save_panels();
        }
        if let Some(path) = file {
            app.open(path, &cc.egui_ctx);
        }
        app
    }
}
