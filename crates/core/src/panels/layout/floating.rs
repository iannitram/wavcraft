//! Floating panel windows and monitor reconciliation.

use super::super::registry::{DockSide, PanelSet, by_id};
use super::{DEFAULT_FLOAT_SIZE, FLOAT_POS_LIMIT, FLOAT_SIZE_RANGE, Layout, is_movable, zone_index};
use crate::monitors::{self, Monitor};

/// A panel in a window of its own: where the window is (screen points) and how big, and the zone
/// the panel came from (where a plain "Dock" puts it back).
#[derive(Debug, Clone, PartialEq)]
pub struct Float {
    pub id: String,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub from: DockSide,
    /// The monitor (by name) the window was on when last placed; `None` until one is known.
    pub monitor: Option<String>,
}

pub(super) fn clean_rect(pos: [f32; 2], size: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    if !pos.iter().chain(size.iter()).all(|v| v.is_finite()) {
        return None;
    }
    let c = |v: f32| v.clamp(-FLOAT_POS_LIMIT, FLOAT_POS_LIMIT).round();
    let s = |v: f32| v.clamp(FLOAT_SIZE_RANGE.0, FLOAT_SIZE_RANGE.1).round();
    Some(([c(pos[0]), c(pos[1])], [s(size[0]), s(size[1])]))
}

impl Layout {
    /// Whether a panel is in a window of its own.
    pub fn is_floating(&self, id: &str) -> bool {
        self.floating.iter().any(|f| f.id == id)
    }

    /// The floating panels that are shown, in the order they were floated.
    pub fn floats<'a>(&'a self, set: &PanelSet) -> Vec<&'a Float> {
        self.floating.iter().filter(|f| set.is_shown(&f.id)).collect()
    }

    /// Take a panel out of its zone into a window. `rect` is (position, size) in screen points;
    /// without it the window cascades from the top left. A panel that already floats is left
    /// alone. The editor panels are refused.
    pub fn float(&mut self, id: &str, rect: Option<([f32; 2], [f32; 2])>) -> Result<(), String> {
        let info = by_id(id).ok_or_else(|| format!("no panel with the id {id:?}"))?;
        if !is_movable(id) {
            return Err(format!("{} is part of the editor and cannot float", info.title));
        }
        if self.is_floating(id) {
            return Ok(());
        }
        let from = self.zone_of(id).filter(|z| zone_index(*z).is_some()).unwrap_or(DockSide::Right);
        for tabs in &mut self.tabs {
            tabs.retain(|t| t != id);
        }
        if self.maximized.as_deref() == Some(id) {
            self.maximized = None;
        }
        let n = self.floating.len() as f32 * 28.0;
        let (pos, size) = rect.and_then(|(p, s)| clean_rect(p, s)).unwrap_or(([120.0 + n, 120.0 + n], DEFAULT_FLOAT_SIZE));
        self.floating.push(Float { id: id.to_string(), pos, size, from, monitor: None });
        Ok(())
    }

    /// Float every shown tab of a zone ("Undock Frame"). Returns how many floated.
    pub fn float_group(&mut self, zone: DockSide, set: &PanelSet) -> usize {
        let ids: Vec<String> = self.visible(zone, set).into_iter().map(String::from).collect();
        ids.iter().filter(|id| self.float(id, None).is_ok()).count()
    }

    /// Put a floating panel's window at a place and size (as the window reports them). True when
    /// it changed by over a point.
    pub fn set_float_rect(&mut self, id: &str, pos: [f32; 2], size: [f32; 2]) -> bool {
        let Some((pos, size)) = clean_rect(pos, size) else { return false };
        let Some(f) = self.floating.iter_mut().find(|f| f.id == id) else { return false };
        let moved = f.pos.iter().zip(pos).chain(f.size.iter().zip(size)).any(|(a, b)| (a - b).abs() > 1.0);
        if moved {
            (f.pos, f.size) = (pos, size);
        }
        moved
    }

    /// Note which monitor each floating window is on (by its centre), for the workspace to keep.
    /// True when any tag changed.
    pub fn tag_monitors(&mut self, mons: &[Monitor]) -> bool {
        let mut changed = false;
        for f in &mut self.floating {
            let centre = [f.pos[0] + f.size[0] / 2.0, f.pos[1] + f.size[1] / 2.0];
            let name = monitors::monitor_at(mons, centre).map(|m| m.name.clone());
            if name.is_some() && f.monitor != name {
                f.monitor = name;
                changed = true;
            }
        }
        changed
    }

    /// Put floating windows right for the monitors there are now (the first is the primary). A
    /// window whose monitor is gone moves onto the primary monitor; one with no monitor noted is
    /// given the one it is nearest; every window is clamped wholly inside its monitor. Returns how
    /// many windows changed.
    pub fn reconcile_monitors(&mut self, mons: &[Monitor]) -> usize {
        let Some(primary) = mons.first() else { return 0 };
        let mut changed = 0;
        for f in &mut self.floating {
            let centre = [f.pos[0] + f.size[0] / 2.0, f.pos[1] + f.size[1] / 2.0];
            let home = match &f.monitor {
                Some(name) => mons.iter().find(|m| &m.name == name).unwrap_or(primary),
                None => monitors::monitor_at(mons, centre).unwrap_or(primary),
            };
            let (pos, size) = monitors::clamp_into(f.pos, f.size, home);
            if f.monitor.as_deref() != Some(home.name.as_str()) || pos != f.pos || size != f.size {
                changed += 1;
            }
            (f.pos, f.size, f.monitor) = (pos, size, Some(home.name.clone()));
        }
        changed
    }

    /// Dock a floating panel back into `zone` (its old one when `None`) at the end of the tabs.
    pub fn dock(&mut self, id: &str, zone: Option<DockSide>) -> Result<(), String> {
        let from = self.floating.iter().find(|f| f.id == id).map(|f| f.from);
        self.move_to(id, zone.or(from).unwrap_or(DockSide::Right), None)
    }
}
