//! Fixed menu-bar labels and their v1 feature gates.

use crate::v1::{self, Feature};

/// A fixed menu-bar label and the feature that offers it. Translated rows hold i18n keys,
/// so the inventory and the UI resolve the same text in the current language.
#[derive(Clone, Copy)]
pub struct BarEntry {
    text: &'static str,
    translated: bool,
    pub gate: Option<Feature>,
}

impl BarEntry {
    pub fn label(self) -> String {
        if self.translated { wavcraft_core::i18n::tr(self.text) } else { self.text.to_string() }
    }

    pub fn offered_in(self, release: bool) -> bool {
        self.gate.is_none_or(|feature| v1::offered_in(release, feature))
    }
}

// Declare each row once: the UI names the row and the inventory walks the same rows.
macro_rules! bar_entries {
    ($($name:ident: ($text:expr, $translated:expr, $gate:expr)),* $(,)?) => {
        $(pub const $name: BarEntry = BarEntry { text: $text, translated: $translated, gate: $gate };)*
        #[cfg(test)]
        pub(super) const BAR_ENTRIES: &[BarEntry] = &[$(self::$name),*];
        /// The same rows by constant name, for the surface inventory's source scan (S6.2).
        #[cfg(test)]
        pub(crate) const BAR_NAMES: &[(&str, BarEntry)] = &[$((stringify!($name), self::$name)),*];
    };
}

bar_entries! {
    FILE: ("menu.file", true, None),
    OPEN: ("file.open", true, None),
    OPEN_RECENT: ("Open Recent", false, None),
    OPEN_APPEND: ("Open Append", false, None),
    TO_CURRENT: ("To Current…", false, None),
    TO_NEW: ("To New…", false, None),
    NEW: ("New", false, None),
    AUDIO_FILE: ("Audio File…", false, None),
    SAVE: ("file.save", true, None),
    SAVE_AS: ("file.save_as", true, None),
    CLOSE: ("Close", false, None),
    SAMPLE_TYPE: ("Sample Type on Save", false, None),
    KEEP_SAMPLE_TYPE: ("menu.keep_sample_type", true, None),
    FLAC_NOTE: ("FLAC takes 16 or 24 bit; it uses 24 bit for the others.", false, None),
    INCLUDE_METADATA: ("menu.include_metadata", true, None),
    SAVE_SELECTION: ("Save Selection As…", false, None),
    IMPORT: ("Import", false, None),
    IMPORT_FILE: ("File…", false, None),
    RAW_DATA: ("Raw Data…", false, None),
    EXPORT: ("Export", false, None),
    NEW_SESSION: ("Multitrack Session…", false, Some(Feature::Multitrack)),
    SAVE_SESSION: ("Save Session", false, Some(Feature::Multitrack)),
    SAVE_SESSION_AS: ("Save Session As…", false, Some(Feature::Multitrack)),
    OPEN_SESSION: ("Open Session…", false, Some(Feature::Multitrack)),
    SAVE_ALL: ("Save All", false, None),
    CLOSE_ALL: ("Close All", false, None),
    RUN_SCRIPT: ("Run Script…", false, None),
    BATCH: (Feature::Batch.menu_text(), false, Some(Feature::Batch)),
    NEW_RECORDING: ("New Recording…", false, None),
    RECORD_NOW: ("Record Now", false, None),
    SESSION_FOLDER: ("file.session_folder", true, None),
    DEFAULT_SESSION_FOLDER: ("file.default_session_folder", true, None),
    EXPORT_SETTINGS: ("Export Application Settings…", false, None),
    IMPORT_SETTINGS: ("Import Application Settings…", false, None),
    RESTORE_DEFAULTS: ("Restore Preference Defaults…", false, None),
    QUIT: ("file.quit", true, None),
    EDIT: ("menu.edit", true, None),
    MULTITRACK: (Feature::Multitrack.menu_text(), false, Some(Feature::Multitrack)),
    NORMALIZE_MIXDOWN: ("menu.normalize_mixdown", true, Some(Feature::Multitrack)),
    MIXDOWN_SESSION: ("Mixdown Session to New File", false, Some(Feature::Multitrack)),
    MIXDOWN_CLIPS: ("Mixdown Selected Clips to New File", false, Some(Feature::Multitrack)),
    WINDOW: ("Window", false, None),
    RESTORE_EDITOR: ("Restore Editor", false, None),
    MAXIMIZE_EDITOR: ("Maximize Editor", false, None),
    MIXER_PANEL: ("menu.mixer_panel", true, Some(Feature::Multitrack)),
    LEVELS: ("Levels", false, None),
    METER_INPUT: ("Meter Input Signal", false, None),
    MIC_CHECK: ("Mic Check…", false, None),
    AMPLITUDE_STATS: ("Amplitude/Loudness Statistics", false, None),
    SAMPLE_STATS: ("Sample Statistics (RMS, clipping)", false, None),
    WORKSPACE: ("Workspace", false, None),
    RESET_PANELS: ("Reset Panel Layout", false, None),
    EFFECTS: ("Effects", false, None),
    FAVORITES: ("Favorites", false, None),
    GENERATE: ("Generate", false, None),
    VIEW: ("menu.view", true, None),
    WAVEFORM_EDITOR: ("menu.waveform_editor", true, None),
    MULTITRACK_EDITOR: ("menu.multitrack_editor", true, Some(Feature::Multitrack)),
    CD_LAYOUT: (Feature::CdLayout.menu_text(), false, Some(Feature::CdLayout)),
    RETURN_TO_SESSION: ("menu.return_to_session", true, None),
    PLAYBACK_RESAMPLING: ("Playback Resampling", false, None),
    HIGH_QUALITY: ("menu.high_quality", true, None),
    FAST: ("Fast", false, None),
    ZOOM_TO_TIME: ("Zoom to Time", false, None),
    SNAPPING: ("Snapping", false, None),
    TIME_DISPLAY: ("Time Display", false, None),
    METADATA_PANEL: ("menu.metadata_panel", true, None),
    SHOW_HUD: ("Show HUD", false, None),
    SYNC_SELECTION: ("Synchronise Selection Across Files", false, None),
    SYNC_ZOOM: ("Synchronise Zoom and Scroll Across Files", false, None),
    SYNC_PLAYHEAD: ("Synchronise Playhead Across Files", false, None),
    LANGUAGE: ("menu.language", true, None),
    VIDEO: (Feature::Video.menu_text(), false, Some(Feature::Video)),
    ATTACH_VIDEO: ("menu.attach_video", true, Some(Feature::Video)),
    DETACH_VIDEO: ("menu.detach_video", true, Some(Feature::Video)),
    VIDEO_PANEL: ("menu.video_panel", true, Some(Feature::Video)),
    HELP: ("Help", false, None),
    KEYBOARD_SHORTCUTS: ("Keyboard Shortcuts", false, None),
    ABOUT: ("About WavCraft…", false, None),
    STOP: ("transport.stop", true, None),
    RESUME: ("▶ Resume", false, None),
    PLAY: ("transport.play", true, None),
    METRONOME: ("Metronome", false, None),
    METRONOME_VOLUME: ("vol ", false, None),
    METRONOME_COUNT_IN: (" bar count-in", false, None),
    STOP_RECORDING: ("■ Stop Recording", false, None),
    RESUME_RECORDING: ("● Resume", false, None),
    PAUSE_RECORDING: ("❚❚ Pause", false, None),
    CANCEL_TIMED_RECORDING: ("Cancel Timed Recording", false, None),
    RECORD: ("● Record", false, None),
    SELECT: ("Select", false, None),
    CLIPBOARD: ("Set Current Clipboard", false, None),
    ZERO_CROSSINGS: ("Zero Crossings", false, None),
    MARKER: ("Marker", false, None),
    ENABLE_CHANNELS: ("Enable Channels", false, None),
    SELECT_CHANNEL: ("Select Channel by Drag Position", false, None),
    MIX_PASTE: (Feature::MixPaste.menu_text(), false, Some(Feature::MixPaste)),
    TRANSCRIBE: ("Transcribe", false, None),
    EDIT_SHORTCUTS: ("Keyboard Shortcuts…", false, None),
    PREFERENCES: ("Preferences…", false, None),
    EFFECTS_RACK: ("Show Effects Rack", false, None),
    SAVE_NOISE_PRINT: ("Save Noise Print…", false, None),
    LOAD_NOISE_PRINT: ("Load Noise Print…", false, None),
    DIAGNOSTICS: (Feature::Diagnostics.menu_text(), false, Some(Feature::Diagnostics)),
    DECLIPPER: ("DeClipper (defaults)", false, Some(Feature::Diagnostics)),
    DECLICKER: ("DeClicker (defaults)", false, Some(Feature::Diagnostics)),
    CLICK_REMOVER: ("Automatic Click Remover (defaults)", false, Some(Feature::Diagnostics)),
    RECENT_NONE: ("(none)", false, None),
    CLEAR_RECENT: ("Clear Recent", false, None),
    WORKSPACE_NAME: ("Name", false, None),
    SAVE_WORKSPACE: ("Save as New Workspace", false, None),
    RESET_WORKSPACE: ("Reset to Saved Layout", false, None),
    DELETE_WORKSPACE: ("Delete Workspace", false, None),
    NO_WORKSPACES: ("No other saved workspaces", false, None),
}
