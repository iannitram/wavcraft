//! Zone sizing and divider drag geometry.

use super::super::registry::{DockSide, PanelSet, ZONES};
use super::{DEFAULT_ZONE_SIZES, EDITOR_MIN, Layout, ZONE_SIZE_RANGE, zone_index};

impl Layout {
    /// A zone's width (left, right) or height (bottom); the centre has none.
    pub fn size(&self, zone: DockSide) -> Option<f32> {
        zone_index(zone).map(|i| self.sizes[i])
    }

    /// Set a zone's size, kept within [`ZONE_SIZE_RANGE`]. True when it changed by over a point.
    pub fn set_size(&mut self, zone: DockSide, size: f32) -> bool {
        let Some(i) = zone_index(zone) else { return false };
        let size = if size.is_finite() { size.clamp(ZONE_SIZE_RANGE.0, ZONE_SIZE_RANGE.1) } else { return false };
        let changed = (self.sizes[i] - size).abs() > 1.0;
        if changed {
            self.sizes[i] = size;
        }
        changed
    }

    /// A zone's default size (what a double-click on its divider restores).
    pub fn default_size(zone: DockSide) -> Option<f32> {
        zone_index(zone).map(|i| DEFAULT_ZONE_SIZES[i])
    }

    /// The most a zone may measure in a window of `win` (width, height) points: what is left once
    /// the editor keeps [`EDITOR_MIN`] and the other shown zones on the same axis keep their sizes.
    /// Never below the zone minimum, never above [`ZONE_SIZE_RANGE`].
    pub fn max_size(&self, zone: DockSide, set: &PanelSet, win: (f32, f32)) -> f32 {
        let Some(i) = zone_index(zone) else { return ZONE_SIZE_RANGE.0 };
        let (total, keep, peers): (f32, f32, &[usize]) =
            if zone == DockSide::Bottom { (win.1, EDITOR_MIN.1, &[]) } else { (win.0, EDITOR_MIN.0, if i == 0 { &[1] } else { &[0] }) };
        let others: f32 = peers.iter().filter(|j| self.zone_shown(ZONES[**j], set)).map(|j| self.sizes[*j]).sum();
        (total - keep - others).max(ZONE_SIZE_RANGE.0).min(ZONE_SIZE_RANGE.1)
    }

    /// The size to draw a zone at: the stored size, held to what the window allows (the stored
    /// size is kept, so a bigger window brings it back).
    pub fn effective_size(&self, zone: DockSide, set: &PanelSet, win: (f32, f32)) -> f32 {
        self.size(zone).unwrap_or(ZONE_SIZE_RANGE.0).min(self.max_size(zone, set, win))
    }

    /// Drag the divider of `zone` by (`dx`, `dy`) points: the left zone grows with `dx`, the right
    /// one shrinks with it, the bottom one shrinks with `dy` (dragging up grows it). Held to the
    /// zone minimum and to the window. True when the size changed.
    pub fn drag_divider(&mut self, zone: DockSide, dx: f32, dy: f32, set: &PanelSet, win: (f32, f32)) -> bool {
        let Some(now) = self.size(zone) else { return false };
        let delta = match zone {
            DockSide::Left => dx,
            DockSide::Right => -dx,
            DockSide::Bottom => -dy,
            DockSide::Center => return false,
        };
        if !delta.is_finite() {
            return false;
        }
        let top = self.max_size(zone, set, win);
        self.set_size(zone, (now + delta).clamp(ZONE_SIZE_RANGE.0, top))
    }

    /// Drag the corner where the divider of the side zone `side` (left or right) meets the
    /// bottom zone's: both are resized at once. True when either changed.
    pub fn drag_corner(&mut self, side: DockSide, dx: f32, dy: f32, set: &PanelSet, win: (f32, f32)) -> bool {
        if !matches!(side, DockSide::Left | DockSide::Right) {
            return false;
        }
        let a = self.drag_divider(side, dx, 0.0, set, win);
        let b = self.drag_divider(DockSide::Bottom, 0.0, dy, set, win);
        a || b
    }

    /// Put a zone back to its default size. True when it changed.
    pub fn reset_divider(&mut self, zone: DockSide) -> bool {
        match Layout::default_size(zone) {
            Some(d) => self.set_size(zone, d),
            None => false,
        }
    }
}
