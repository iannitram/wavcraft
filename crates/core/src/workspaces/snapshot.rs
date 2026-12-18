//! Workspace layout snapshots and text serialization.

use super::builtin::{DEFAULT, builtin_snapshot};
use crate::panels::{Layout, PanelSet};

/// A layout as a workspace keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Ids of the hidden panels, in registry order.
    pub hidden: Vec<String>,
    /// As `Layout::encode` writes the tab order.
    pub tabs: String,
    /// As `Layout::encode` writes the zone sizes.
    pub sizes: String,
}

impl Snapshot {
    pub fn capture(set: &PanelSet, layout: &Layout) -> Snapshot {
        let (tabs, sizes) = layout.encode();
        Snapshot { hidden: set.hidden_ids(), tabs, sizes }
    }

    /// The layout of [`DEFAULT`].
    pub fn builtin() -> Snapshot {
        builtin_snapshot(DEFAULT)
    }

    /// The panels and layout this snapshot stands for (what makes no sense is ignored).
    pub fn restore(&self) -> (PanelSet, Layout) {
        (PanelSet::from_hidden(&self.hidden), Layout::decode(&self.tabs, &self.sizes))
    }

    pub(super) fn to_text(&self, name: &str) -> String {
        format!(
            "# A WavCraft workspace: the panel layout under a name.\nname = {name}\nhidden_panels = {}\npanel_layout = {}\nzone_sizes = {}\n",
            self.hidden.join(","),
            self.tabs,
            self.sizes
        )
    }

    pub(super) fn parse(text: &str) -> Option<(String, Snapshot)> {
        let (mut name, mut hidden, mut tabs, mut sizes) = (None, String::new(), String::new(), String::new());
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "name" => name = Some(v.to_string()),
                "hidden_panels" => hidden = v.to_string(),
                "panel_layout" => tabs = v.to_string(),
                "zone_sizes" => sizes = v.to_string(),
                _ => {}
            }
        }
        let hidden: Vec<String> = hidden.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
        // Round through the decoders so a hand-edited file settles to something valid.
        let (set, layout) = Snapshot { hidden, tabs, sizes }.restore();
        Some((name?, Snapshot::capture(&set, &layout)))
    }
}
