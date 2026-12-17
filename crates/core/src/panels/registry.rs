//! Panel registry, panel menus, and [`PanelSet`] visibility state.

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

/// One entry of a panel's menu (the ≡ button in its header).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItem {
    /// Stable id: used by `PANELMENU <panel> run <id>`. Lower case, underscores.
    pub id: &'static str,
    pub label: &'static str,
}

/// A menu item one panel registers for itself (A048). Additive: adding a panel's items does not
/// touch its `PanelInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelItem {
    pub panel: &'static str,
    pub item: MenuItem,
}

/// The items every panel's menu starts with.
pub const STANDARD_ITEMS: &[MenuItem] = &[MenuItem { id: "close", label: "Close Panel" }, MenuItem { id: "maximize", label: "Maximize" }];

/// The id of the Metadata Display item, added to the menu of every panel that lists files.
pub const METADATA_ITEM: MenuItem = MenuItem { id: "metadata_display", label: "Metadata Display…" };

/// Items panels register for themselves, after the standard ones.
pub const PANEL_ITEMS: &[PanelItem] = &[PanelItem { panel: "history", item: MenuItem { id: "clear_history", label: "Clear History…" } }];

/// Panels that list files: their menu also gets the Metadata Display item. A panel that lists
/// files adds its id here (none of today's panels do).
pub const FILE_LISTING_PANELS: &[&str] = &[];

/// The menu of `panel`: the standard items, the panel's own, then Metadata Display if it lists
/// files. Empty for an id that is not registered. (`own` and `file_panels` are parameters so
/// the registration can be tested; `menu` passes the real tables.)
pub fn items_for(panel: &str, own: &[PanelItem], file_panels: &[&str]) -> Vec<MenuItem> {
    if by_id(panel).is_none() {
        return Vec::new();
    }
    let mut items: Vec<MenuItem> = STANDARD_ITEMS.to_vec();
    items.extend(own.iter().filter(|p| p.panel == panel).map(|p| p.item));
    if file_panels.contains(&panel) {
        items.push(METADATA_ITEM);
    }
    items
}

/// The menu of `panel` as the window shows it: `items_for` over the real tables, with Maximize
/// reading Restore while `maximized` says the panel is the maximised one (`Layout::maximized`).
pub fn menu(panel: &str, maximized: bool) -> Vec<MenuItem> {
    items_for(panel, PANEL_ITEMS, FILE_LISTING_PANELS)
        .into_iter()
        .map(|i| if maximized && i.id == "maximize" { MenuItem { id: "maximize", label: "Restore" } } else { i })
        .collect()
}

/// Panels v1 rules out (docs/v1/v1.md, "Deliberately not in v1"). A release build does not
/// offer them: they are never shown, and the Window menu does not list them. Their code stays.
pub const OUT_OF_V1: &[&str] = &["freq"];

/// Which panels are shown. All start shown, except in a release build the panels in
/// [`OUT_OF_V1`] (whatever the settings file says: it keeps the user's own choice for the rest).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelSet {
    shown: Vec<bool>,
    /// Whether this is a release build (the out-of-v1 panels are not offered).
    release: bool,
}

impl Default for PanelSet {
    fn default() -> Self {
        PanelSet::for_build(!cfg!(debug_assertions))
    }
}

impl PanelSet {
    /// Every panel shown, for a release build or a debug build (`release`). The out-of-v1 panels
    /// are not offered in a release build.
    pub fn for_build(release: bool) -> PanelSet {
        PanelSet { shown: vec![true; REGISTRY.len()], release }
    }

    /// Whether this build offers the panel at all: false for an out-of-v1 panel in a release build.
    pub fn offers(&self, id: &str) -> bool {
        !(self.release && OUT_OF_V1.contains(&id))
    }

    /// Everything shown except the panels whose ids are in `hidden` (ids not in the registry
    /// are ignored).
    pub fn from_hidden<S: AsRef<str>>(hidden: &[S]) -> PanelSet {
        let mut set = PanelSet::default();
        for h in hidden {
            set.set(h.as_ref().trim(), false);
        }
        set
    }

    /// The ids of the hidden panels, in registry order (what the settings file keeps).
    pub fn hidden_ids(&self) -> Vec<String> {
        REGISTRY.iter().zip(&self.shown).filter(|(_, s)| !**s).map(|(p, _)| p.id.to_string()).collect()
    }

    /// Whether the panel is shown (false for an id that is not registered, or not offered by this build).
    pub fn is_shown(&self, id: &str) -> bool {
        REGISTRY.iter().position(|p| p.id == id).is_some_and(|i| self.shown[i] && self.offers(id))
    }

    /// Show or hide a panel. Returns false for an id that is not registered, and for hiding the
    /// Editor (it can't be closed).
    pub fn set(&mut self, id: &str, shown: bool) -> bool {
        if (!shown && !is_closable(id)) || (shown && !self.offers(id)) {
            return false;
        }
        match REGISTRY.iter().position(|p| p.id == id) {
            Some(i) => {
                self.shown[i] = shown;
                true
            }
            None => false,
        }
    }

    /// Flip a panel. Returns its new state, or `None` for an id that is not registered.
    pub fn toggle(&mut self, id: &str) -> Option<bool> {
        let now = !self.is_shown(id);
        self.set(id, now).then_some(now)
    }

    /// Carry out a control action name: `window.toggle.<id>`, `window.show.<id>` or
    /// `window.hide.<id>`. `None` when the name is not a window action; `Some(Err)` when it is
    /// but names no panel; `Some(Ok(shown))` with the panel's state afterwards.
    pub fn apply_action(&mut self, name: &str) -> Option<Result<bool, String>> {
        let rest = name.strip_prefix("window.")?;
        let (verb, id) = rest.split_once('.')?;
        if !matches!(verb, "toggle" | "show" | "hide") {
            return None;
        }
        if verb != "show" && !is_closable(id) && by_id(id).is_some() {
            return Some(Err("the Editor is always shown and can't be closed".into()));
        }
        let result = match verb {
            "toggle" => self.toggle(id),
            "show" => self.set(id, true).then_some(true),
            _ => self.set(id, false).then_some(false),
        };
        Some(result.ok_or_else(|| format!("no panel with the id {id:?}")))
    }

    /// `waveform=1 spectral=1 history=0`: the control channel's report.
    pub fn report(&self) -> String {
        REGISTRY.iter().map(|p| format!("{}={}", p.id, u8::from(self.is_shown(p.id)))).collect::<Vec<_>>().join(" ")
    }
}
