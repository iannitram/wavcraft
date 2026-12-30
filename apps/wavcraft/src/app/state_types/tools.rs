//! Editor tool enum, HUD state, clip-edit/scrub helpers, and script backend.

use crate::app::*;

/// What a primary-button drag in the editor does (f64: a minimal switch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tool {
    /// Click places the cursor, drag selects.
    #[default]
    Select,
    /// Drag scrolls the view.
    Hand,
    /// Click zooms in at the point (Alt: out), drag zooms to the range.
    Zoom,
    /// Drag draws a time x frequency rectangle on the spectral display (B135).
    Marquee,
    /// Drag draws a free-form outline on the spectral display (C4.6; the drag itself is C4.7).
    Lasso,
}

#[derive(Default)]
pub(in crate::app) struct HudState {
    pub(in crate::app) gain_db: f64,
    pub(in crate::app) pinned: bool,
    pub(in crate::app) drag_start_db: Option<f64>,
    pub(in crate::app) last_drag_rect: Option<Rect>,
    pub(in crate::app) place: hud_place::HudPlacement,
}

/// The amplitude HUD's approximate size, used to place it on a fresh start.
pub(in crate::app) fn amplitude_hud_size() -> egui::Vec2 {
    let m = theme::metrics();
    egui::vec2(m.amplitude_hud_width, m.amplitude_hud_height)
}

impl Tool {
    /// The tools whose clicks and drags are the Time Selection tool's: the Lasso does the same
    /// until its drag is built (C4.7).
    pub(in crate::app) fn selects_time(self) -> bool {
        matches!(self, Tool::Select | Tool::Lasso)
    }

    /// Stable lowercase identifier for this editor tool.
    pub(in crate::app) fn name(self) -> &'static str {
        match self {
            Tool::Select => "select",
            Tool::Hand => "hand",
            Tool::Zoom => "zoom",
            Tool::Marquee => "marquee",
            Tool::Lasso => "lasso",
        }
    }
}

/// A clip's source open in the Waveform editor (f116).
pub(in crate::app) struct ClipEdit {
    pub(in crate::app) source: SourceId,
    pub(in crate::app) name: String,
    /// The temp WAV the source was written to, and its folder (removed on return).
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) dir: PathBuf,
    /// The file that was open before, opened again on return.
    pub(in crate::app) back_to: Option<PathBuf>,
    /// The session the source came from (`MtView::session_gen`): Return refuses after another is loaded.
    pub(in crate::app) session_gen: u64,
}

/// A drag across the digits of a time box: the frames one step is worth and the drag not yet used.
pub(in crate::app) struct Scrub {
    pub(in crate::app) name: &'static str,
    pub(in crate::app) unit: usize,
    pub(in crate::app) pending: f32,
}

/// Pixels of vertical drag for one step of the digit group.
pub(in crate::app) const SCRUB_PX_PER_STEP: f32 = 6.0;

/// Whether a newly opened document saves its markers and other metadata: the preference.
pub(in crate::app) fn starting_include_meta(settings: &Settings) -> bool {
    settings.save_include_metadata
}

/// Make `on` the save-metadata preference and write the settings file (`None`: no settings folder).
pub(in crate::app) fn keep_include_meta(settings: &mut Settings, file: Option<&Path>, on: bool) -> Result<(), String> {
    settings.save_include_metadata = on;
    match file {
        Some(file) => settings.save(file).map_err(|e| format!("could not save the settings to {}: {e}", file.display())),
        None => Err("this system has no settings folder, so the setting lasts until WavCraft closes".to_string()),
    }
}

/// Runs a script's lines on the window through `control_request`, mapping its `OK ...` / `ERR ...` answers
/// to the `Backend` result (N4.5).
pub(in crate::app) struct ScriptBackend<'a> {
    pub(in crate::app) app: &'a mut WaveApp,
    pub(in crate::app) ctx: &'a egui::Context,
}

impl wavcraft_automation::Backend for ScriptBackend<'_> {
    /// Dispatch a single automation request through `WaveApp::control_request`.
    fn execute(&mut self, req: &wavcraft_automation::Request) -> Result<String, String> {
        let answer = self.app.control_request(&req.line(), self.ctx);
        match answer.strip_prefix("OK") {
            Some(rest) => Ok(rest.trim_start().to_string()),
            None => Err(answer.strip_prefix("ERR ").unwrap_or(&answer).to_string()),
        }
    }
}

/// A Marquee drag in progress: drawing a new rectangle, or moving the one the drag began inside.
#[derive(Clone, Copy)]
pub(in crate::app) enum MarqueeDrag {
    Draw { frame0: usize, hz0: f32, ch: usize },
    Move { from: SpectralSelection, frame0: usize, hz0: f32, ch: usize },
}

/// A Lasso drag in progress on the spectral display (C4.7): collecting `(frame, Hz)` outline points.
pub(in crate::app) struct LassoDrag {
    pub(in crate::app) ch: usize,
    pub(in crate::app) points: Vec<(usize, f32)>,
}
