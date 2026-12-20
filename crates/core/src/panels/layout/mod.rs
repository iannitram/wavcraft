//! Docking layout, zone sizing, floating windows, and panel/divider commands.

mod codec;
mod commands;
mod dividers;
mod floating;
#[cfg(test)]
mod tests;

pub use floating::Float;

use super::registry::{DockSide, PanelSet, REGISTRY, ZONES, by_id};

/// The least and most a zone may measure (width for left and right, height for bottom), in points.
pub const ZONE_SIZE_RANGE: (f32, f32) = (120.0, 1200.0);
const DEFAULT_ZONE_SIZES: [f32; 3] = [220.0, 240.0, 180.0];

/// The least the editor (centre) keeps when a zone grows, in points: width, then height.
pub const EDITOR_MIN: (f32, f32) = (240.0, 200.0);

/// The smallest and largest a floating window may measure, in points.
pub const FLOAT_SIZE_RANGE: (f32, f32) = (120.0, 4000.0);
const FLOAT_POS_LIMIT: f32 = 20000.0;
pub(super) const DEFAULT_FLOAT_SIZE: [f32; 2] = [320.0, 260.0];

fn zone_index(zone: DockSide) -> Option<usize> {
    ZONES.iter().position(|z| *z == zone)
}

/// Whether a panel can leave its place: the editor panels (default dock: centre) cannot.
pub fn is_movable(id: &str) -> bool {
    by_id(id).is_some_and(|p| p.default_dock != DockSide::Center)
}

/// Where every panel sits: the tab order of each zone, which tab is in front, the zone sizes, and
/// the panel maximised (not kept between runs).
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Panel ids per zone (`ZONES` order), hidden panels included so they come back in place.
    tabs: [Vec<String>; 3],
    /// The tab in front per zone (the first shown tab when it is `None` or hidden).
    pub(super) active: [Option<String>; 3],
    sizes: [f32; 3],
    maximized: Option<String>,
    /// Panels in windows of their own (not in `tabs`), in the order they were floated.
    pub(super) floating: Vec<Float>,
}

impl Default for Layout {
    fn default() -> Self {
        let mut tabs: [Vec<String>; 3] = Default::default();
        for p in REGISTRY {
            if let Some(i) = zone_index(p.default_dock) {
                tabs[i].push(p.id.to_string());
            }
        }
        Layout { tabs, active: Default::default(), sizes: DEFAULT_ZONE_SIZES, maximized: None, floating: Vec::new() }
    }
}

impl Layout {
    /// The zone a panel sits in: `Center` for the editor panels, `None` for an unknown id or a floating panel.
    pub fn zone_of(&self, id: &str) -> Option<DockSide> {
        if self.is_floating(id) {
            return None;
        }
        if let Some(i) = self.tabs.iter().position(|t| t.iter().any(|t| t == id)) {
            return Some(ZONES[i]);
        }
        by_id(id).map(|_| DockSide::Center)
    }

    /// The zone and tab position (among all its tabs, hidden ones included) of a docked panel.
    pub fn position(&self, id: &str) -> Option<(DockSide, usize)> {
        self.tabs.iter().enumerate().find_map(|(z, t)| t.iter().position(|t| t == id).map(|i| (ZONES[z], i)))
    }

    /// The shown tabs of a zone, in order. The centre lists the shown editor panels.
    pub fn visible(&self, zone: DockSide, set: &PanelSet) -> Vec<&str> {
        match zone_index(zone) {
            Some(i) => self.tabs[i].iter().map(String::as_str).filter(|id| set.is_shown(id)).collect(),
            None => REGISTRY.iter().filter(|p| p.default_dock == DockSide::Center && set.is_shown(p.id)).map(|p| p.id).collect(),
        }
    }

    /// The tab in front in a zone: the one last chosen if it is shown, else the first shown.
    pub fn active_in(&self, zone: DockSide, set: &PanelSet) -> Option<&str> {
        let i = zone_index(zone)?;
        let vis = self.visible(zone, set);
        self.active[i].as_deref().and_then(|a| vis.iter().copied().find(|v| *v == a)).or_else(|| vis.first().copied())
    }

    /// Put a panel's tab in front in its zone. False for an unknown or centre panel.
    pub fn activate(&mut self, id: &str) -> bool {
        match self.zone_of(id).and_then(zone_index) {
            Some(i) => {
                self.active[i] = Some(id.to_string());
                true
            }
            None => false,
        }
    }

    /// Step the front tab of a zone by `delta` among the shown tabs, wrapping round.
    pub fn cycle(&mut self, zone: DockSide, set: &PanelSet, delta: i32) {
        let Some(i) = zone_index(zone) else { return };
        let vis: Vec<String> = self.visible(zone, set).into_iter().map(String::from).collect();
        if vis.len() < 2 {
            return;
        }
        let now = self.active_in(zone, set).and_then(|a| vis.iter().position(|v| v == a)).unwrap_or(0) as i32;
        self.active[i] = Some(vis[(now + delta).rem_euclid(vis.len() as i32) as usize].clone());
    }

    /// Move a panel to `zone`, to tab position `index` among that zone's tabs (the end when
    /// `None`), and bring it to the front there. The editor panels and the centre are refused.
    pub fn move_to(&mut self, id: &str, zone: DockSide, index: Option<usize>) -> Result<(), String> {
        let info = by_id(id).ok_or_else(|| format!("no panel with the id {id:?}"))?;
        if !is_movable(id) {
            return Err(format!("{} is part of the editor and stays in the centre", info.title));
        }
        let to = zone_index(zone).ok_or_else(|| "a panel can be moved to left, right or bottom".to_string())?;
        for tabs in &mut self.tabs {
            tabs.retain(|t| t != id);
        }
        self.floating.retain(|f| f.id != id);
        let at = index.unwrap_or(usize::MAX).min(self.tabs[to].len());
        self.tabs[to].insert(at, id.to_string());
        self.active[to] = Some(id.to_string());
        Ok(())
    }

    /// Maximise a panel, or restore if it already is. Returns whether it is maximised now, or
    /// `None` for an unknown id (or a floating panel: dock it first).
    pub fn toggle_maximize(&mut self, id: &str) -> Option<bool> {
        by_id(id)?;
        if self.is_floating(id) {
            return None;
        }
        if self.maximized.as_deref() == Some(id) {
            self.maximized = None;
            Some(false)
        } else {
            self.activate(id);
            self.maximized = Some(id.to_string());
            Some(true)
        }
    }

    /// The maximised panel, if any, unless it has been hidden since.
    pub fn maximized<'a>(&'a self, set: &PanelSet) -> Option<&'a str> {
        self.maximized.as_deref().filter(|id| set.is_shown(id))
    }

    /// Back to the normal layout.
    pub fn restore(&mut self) {
        self.maximized = None;
    }

    fn zone_shown(&self, zone: DockSide, set: &PanelSet) -> bool {
        !self.visible(zone, set).is_empty()
    }
}
