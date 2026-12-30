//! Preferences page enum, actions, and Insert Silence duration helper.

use crate::app::*;

/// Longest silence Insert Silence accepts, in seconds (24 hours).
pub(in crate::app) const MAX_SILENCE_SECS: f64 = 86_400.0;

/// Frames for an Insert Silence of `secs` seconds at `rate` Hz, or an error message when it is longer than 24 hours.
pub(in crate::app) fn silence_frames(secs: f64, rate: u32) -> Result<u64, String> {
    if !secs.is_finite() || secs <= 0.0 || secs > MAX_SILENCE_SECS {
        return Err("Insert Silence: the length can be at most 24 hours".to_string());
    }
    Ok((secs * f64::from(rate)).round() as u64)
}

/// The Preferences dialog's pages: Audition's, in its order, plus WavCraft's Loudness page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum PrefPage {
    General,
    Appearance,
    ChannelMapping,
    AudioHardware,
    AutoSave,
    ControlSurface,
    Data,
    Effects,
    MediaCache,
    Memory,
    MarkersMetadata,
    Multitrack,
    MultitrackClips,
    PlaybackRecording,
    SpectralDisplays,
    TimeDisplay,
    Video,
    Loudness,
}

impl PrefPage {
    /// The page list down the dialog's left side, in Audition's order.
    pub(in crate::app) const ALL: [PrefPage; 18] = [
        PrefPage::General,
        PrefPage::Appearance,
        PrefPage::ChannelMapping,
        PrefPage::AudioHardware,
        PrefPage::AutoSave,
        PrefPage::ControlSurface,
        PrefPage::Data,
        PrefPage::Effects,
        PrefPage::MediaCache,
        PrefPage::Memory,
        PrefPage::MarkersMetadata,
        PrefPage::Multitrack,
        PrefPage::MultitrackClips,
        PrefPage::PlaybackRecording,
        PrefPage::SpectralDisplays,
        PrefPage::TimeDisplay,
        PrefPage::Video,
        PrefPage::Loudness,
    ];

    /// The Edit › Preferences submenu, in Audition's order (General first, then a separator).
    pub(in crate::app) const MENU: [PrefPage; 18] = [
        PrefPage::General,
        PrefPage::Appearance,
        PrefPage::ChannelMapping,
        PrefPage::AudioHardware,
        PrefPage::AutoSave,
        PrefPage::ControlSurface,
        PrefPage::Data,
        PrefPage::Effects,
        PrefPage::MarkersMetadata,
        PrefPage::MediaCache,
        PrefPage::Memory,
        PrefPage::Multitrack,
        PrefPage::MultitrackClips,
        PrefPage::PlaybackRecording,
        PrefPage::SpectralDisplays,
        PrefPage::TimeDisplay,
        PrefPage::Video,
        PrefPage::Loudness,
    ];

    /// Short label for the preferences sidebar list.
    pub(in crate::app) fn title(self) -> &'static str {
        match self {
            PrefPage::General => "General",
            PrefPage::Appearance => "Appearance",
            PrefPage::ChannelMapping => "Audio Channel Mapping",
            PrefPage::AudioHardware => "Audio Hardware",
            PrefPage::AutoSave => "Auto Save",
            PrefPage::ControlSurface => "Control Surface",
            PrefPage::Data => "Data",
            PrefPage::Effects => "Effects",
            PrefPage::MediaCache => "Media & Disk Cache",
            PrefPage::Memory => "Memory",
            PrefPage::MarkersMetadata => "Markers & Metadata",
            PrefPage::Multitrack => "Multitrack",
            PrefPage::MultitrackClips => "Multitrack Clips",
            PrefPage::PlaybackRecording => "Playback and Recording",
            PrefPage::SpectralDisplays => "Spectral Displays",
            PrefPage::TimeDisplay => "Time Display",
            PrefPage::Video => "Video",
            PrefPage::Loudness => "Loudness",
        }
    }

    /// The heading over the page (Audition titles a few pages differently from the list).
    pub(in crate::app) fn heading(self) -> &'static str {
        match self {
            PrefPage::AutoSave => "Auto Save and Backup",
            PrefPage::PlaybackRecording => "Playback",
            p => p.title(),
        }
    }
}

/// What a click in the Preferences dialog asks for (carried out after the dialog is drawn).
pub(in crate::app) enum PrefAction {
    Set(&'static str, String),
    /// Preferences > General: synchronise selection, zoom and playhead across files (all three).
    SyncAll(bool),
    LookPreset(settings::Theme, settings::LayoutStyle, settings::UiAccent, settings::SpecPalette),
    ChooseSessionFolder,
    ChooseRecordingsFolder,
    Preset(&'static str, String),
    RefreshDevices,
    ResetAll,
    AskCleanup,
    CancelCleanup,
    CleanUp(u32),
    RefreshUsage,
    ClearMaps,
}
