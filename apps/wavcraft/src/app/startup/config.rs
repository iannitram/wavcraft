//! Startup configuration loading: settings, language, recovery roots, and keymaps.

use crate::app::*;

/// Resolved startup configuration passed to `build_wave_app`.
pub(super) struct StartupConfig {
    /// Path to the settings file, if available.
    pub(super) settings_path: Option<PathBuf>,
    /// Notice produced by `--reset-preferences`, if any.
    pub(super) reset_note: Option<String>,
    /// Loaded user settings (or defaults).
    pub(super) settings: Settings,
    /// Initial metadata display column selection.
    pub(super) metadata: MetadataDisplay,
    /// Path to the audio profiles store, if available.
    pub(super) profiles_path: Option<PathBuf>,
    /// Resolved session folder and optional warning.
    pub(super) sessions: settings::SessionFolder,
    /// Background recovery scanner for orphaned session stores.
    pub(super) recovery: Recovery,
    /// Active keyboard shortcut map after loading user file and active set.
    pub(super) keymap: wavcraft_core::shortcuts::Keymap,
    /// Path to the user shortcuts file, if available.
    pub(super) shortcuts_path: Option<PathBuf>,
    /// Loaded shortcut sets store, if available.
    pub(super) shortcut_sets: Option<SetStore>,
    /// Initial spectrogram palette key `(palette, brightness_milli, contrast_milli)`.
    pub(super) initial_palette: (wavcraft_core::settings::SpecPalette, i32, i32),
    /// Initial resolved spectrogram colour table.
    pub(super) initial_colours: Vec<egui::Color32>,
}

/// Loads settings, language, recovery scanner, keymaps, and initial palette for `WaveApp::new`.
pub(super) fn load_startup(ctx: &egui::Context, session_dir: Option<PathBuf>, reset_preferences: bool) -> StartupConfig {
    let settings_path = Settings::default_path();
    // `--reset-preferences`: the same reset as the menu's, before anything is read.
    let reset_note = match settings_path.as_deref().and_then(Path::parent) {
        Some(dir) if reset_preferences => Some(reset_preference_files(dir).unwrap_or_else(|e| e)),
        _ => None,
    };
    let settings = settings_path.as_deref().map(Settings::load).unwrap_or_default();
    if let Some(code) = settings.language.as_deref().filter(|c| offered::languages(v1::RELEASE).contains(c) || !i18n::is_language(c))
        && !i18n::set_language(code)
    {
        log::warn!(target: "wavcraft", "the settings file names language {code:?}, which is not built in; using English");
    }
    let metadata = MetadataDisplay::from_ids(settings.metadata_fields.as_deref());
    let profiles_path = settings_path.as_deref().map(ProfileStore::default_path);
    let env = std::env::var_os(settings::ENV_SESSION_DIR);
    let sessions = settings::resolve_session_folder(session_dir, env, &settings, default_sessions_root(), settings::check_folder);
    // Folders left by runs that ended without closing their store (a crash, a kill, a
    // signal) are offered for recovery or swept in the background; this run's own store is
    // never touched.
    let roots = recovery::roots(&sessions.path, &default_sessions_root());
    let recovery = {
        let ctx = ctx.clone();
        Recovery::new(roots, crate::recording::record_dir(settings.recordings_folder.as_deref()).ok(), move || ctx.request_repaint())
    };
    // f46: the defaults with the user's key file applied; f60: the active shortcut set, when
    // there is one, is what the app starts with.
    let shortcuts_path = wavcraft_core::shortcuts::default_path();
    let (keymap, shortcuts_warning) = shortcuts_path.as_deref().map(wavcraft_core::shortcuts::load).unwrap_or_default();
    if let Some(w) = shortcuts_warning {
        log::warn!(target: "wavcraft", "{w}");
    }
    let shortcut_sets = SetStore::default_store();
    let (keymap, set_warning) = match &shortcut_sets {
        Some(store) => store.startup(keymap),
        None => (keymap, None),
    };
    if let Some(w) = set_warning {
        log::warn!(target: "wavcraft", "{w}");
    }
    if let Err(e) = keymap.check() {
        log::error!(target: "wavcraft", "keyboard shortcuts conflict: {e}");
    }
    let initial_palette = (settings.spec_palette, milli(settings.ui_brightness), milli(settings.ui_contrast));
    let initial_colours = palette(settings.spec_palette, settings.ui_brightness, settings.ui_contrast);
    StartupConfig {
        settings_path,
        reset_note,
        settings,
        metadata,
        profiles_path,
        sessions,
        recovery,
        keymap,
        shortcuts_path,
        shortcut_sets,
        initial_palette,
        initial_colours,
    }
}
