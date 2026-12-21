//! Native window startup helpers (`app_creator`, `viewport_builder`) and window CLI `Args`.

use std::ffi::OsString;
use std::path::PathBuf;

/// The app creator for `eframe::run_native`. The closure is `FnOnce`, so the GL retry in `main`
/// builds a second one from here.
pub(super) fn app_creator(file: Option<PathBuf>, session_dir: Option<PathBuf>, reset_preferences: bool) -> eframe::AppCreator<'static> {
    Box::new(move |cc| {
        let open_empty = file.is_none();
        let mut app = crate::app::WaveApp::new(cc, file, session_dir, reset_preferences);
        if open_empty {
            app.apply_startup_view();
        }
        Ok(Box::new(app))
    })
}

/// Builds the default `egui::ViewportBuilder` with WavCraft's app ID, title, icon, and sizes.
pub(super) fn viewport_builder() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_app_id(crate::icon::APP_ID)
        .with_title("WavCraft")
        .with_icon(std::sync::Arc::new(crate::icon::window_icon()))
        .with_inner_size([1280.0, 720.0])
        .with_min_inner_size([640.0, 360.0])
}

/// The command line arguments for windowed mode.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    pub file: Option<PathBuf>,
    pub session_dir: Option<PathBuf>,
    /// `--reset-preferences`: move the settings file aside and start with the defaults.
    pub reset_preferences: bool,
}

/// `[--session-dir DIR | --session-dir=DIR] [--reset-preferences] [FILE]`, in any order. The first other argument is
/// the file; anything after it is ignored.
pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Args {
    let mut out = Args::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        if text == "--session-dir" {
            out.session_dir = args.next().map(PathBuf::from);
        } else if text == "--reset-preferences" {
            out.reset_preferences = true;
        } else if let Some(dir) = text.strip_prefix("--session-dir=") {
            out.session_dir = Some(PathBuf::from(dir));
        } else if out.file.is_none() {
            out.file = Some(PathBuf::from(arg));
        }
    }
    out
}
