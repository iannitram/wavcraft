//! Dock sides, panel metadata, and the static panel registry.

/// Where a panel sits by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSide {
    Left,
    Right,
    Bottom,
    /// In the editor area.
    Center,
}

impl DockSide {
    /// The zone's name in the settings file and in control commands.
    pub fn name(self) -> &'static str {
        match self {
            DockSide::Left => "left",
            DockSide::Right => "right",
            DockSide::Bottom => "bottom",
            DockSide::Center => "center",
        }
    }

    /// The zone with this name (`center` included; a panel cannot be moved there).
    pub fn parse(name: &str) -> Option<DockSide> {
        [DockSide::Left, DockSide::Right, DockSide::Bottom, DockSide::Center].into_iter().find(|z| z.name() == name.trim().to_ascii_lowercase())
    }
}

/// The three zones panels can be moved to, in the order the settings file lists them.
pub const ZONES: [DockSide; 3] = [DockSide::Left, DockSide::Right, DockSide::Bottom];

/// One registered panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelInfo {
    /// Stable id: used in the settings file and in control commands. Lower case, no spaces.
    pub id: &'static str,
    /// The name in the Window menu and the panel's heading.
    pub title: &'static str,
    pub default_dock: DockSide,
}

/// Every panel, in Window menu order.
pub const REGISTRY: &[PanelInfo] = &[
    PanelInfo { id: EDITOR, title: "Editor", default_dock: DockSide::Center },
    PanelInfo { id: "waveform", title: "Waveform", default_dock: DockSide::Center },
    PanelInfo { id: "spectral", title: "Spectral Frequency Display", default_dock: DockSide::Center },
    PanelInfo { id: "rack", title: "Effects Rack", default_dock: DockSide::Right },
    PanelInfo { id: "history", title: "History", default_dock: DockSide::Right },
    PanelInfo { id: "selection", title: "Selection/View", default_dock: DockSide::Bottom },
    PanelInfo { id: "freq", title: "Frequency Analysis", default_dock: DockSide::Bottom },
    PanelInfo { id: "playlist", title: "Playlist", default_dock: DockSide::Right },
    PanelInfo { id: "properties", title: "Properties", default_dock: DockSide::Bottom },
    PanelInfo { id: "transport", title: "Transport", default_dock: DockSide::Bottom },
    PanelInfo { id: "time", title: "Time", default_dock: DockSide::Bottom },
    PanelInfo { id: "zoom", title: "Zoom", default_dock: DockSide::Bottom },
    PanelInfo { id: "tools", title: "Tools", default_dock: DockSide::Left },
    PanelInfo { id: "files", title: "Files", default_dock: DockSide::Left },
    PanelInfo { id: "markers", title: "Markers", default_dock: DockSide::Left },
    PanelInfo { id: "match", title: "Match Loudness", default_dock: DockSide::Right },
    PanelInfo { id: "findings", title: "Episode Check", default_dock: DockSide::Right },
    PanelInfo { id: "transcript", title: "Transcript", default_dock: DockSide::Right },
];

/// The Editor panel (roadmap A029): the area in the centre that holds the waveform and spectral
/// displays. It is always shown, cannot be closed, and can be maximised.
pub const EDITOR: &str = "editor";

/// Whether a panel can be closed (hidden): every panel but the Editor.
pub fn is_closable(id: &str) -> bool {
    by_id(id).is_some() && id != EDITOR
}

/// The registered panel with this id.
pub fn by_id(id: &str) -> Option<&'static PanelInfo> {
    REGISTRY.iter().find(|p| p.id == id)
}
