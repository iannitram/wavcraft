//! Docking layout, zone sizing, floating windows, and panel/divider commands.

use super::registry::{DockSide, PanelSet, REGISTRY, ZONES, by_id, is_closable};
use crate::monitors::{self, Monitor};

/// The least and most a zone may measure (width for left and right, height for bottom), in points.
pub const ZONE_SIZE_RANGE: (f32, f32) = (120.0, 1200.0);
const DEFAULT_ZONE_SIZES: [f32; 3] = [220.0, 240.0, 180.0];

/// The least the editor (centre) keeps when a zone grows, in points: width, then height.
pub const EDITOR_MIN: (f32, f32) = (240.0, 200.0);

fn zone_index(zone: DockSide) -> Option<usize> {
    ZONES.iter().position(|z| *z == zone)
}

/// Whether a panel can leave its place: the editor panels (default dock: centre) cannot.
pub fn is_movable(id: &str) -> bool {
    by_id(id).is_some_and(|p| p.default_dock != DockSide::Center)
}

/// The smallest and largest a floating window may measure, in points.
pub const FLOAT_SIZE_RANGE: (f32, f32) = (120.0, 4000.0);
const FLOAT_POS_LIMIT: f32 = 20000.0;
pub(super) const DEFAULT_FLOAT_SIZE: [f32; 2] = [320.0, 260.0];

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

fn clean_rect(pos: [f32; 2], size: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    if !pos.iter().chain(size.iter()).all(|v| v.is_finite()) {
        return None;
    }
    let c = |v: f32| v.clamp(-FLOAT_POS_LIMIT, FLOAT_POS_LIMIT).round();
    let s = |v: f32| v.clamp(FLOAT_SIZE_RANGE.0, FLOAT_SIZE_RANGE.1).round();
    Some(([c(pos[0]), c(pos[1])], [s(size[0]), s(size[1])]))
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

    fn zone_shown(&self, zone: DockSide, set: &PanelSet) -> bool {
        !self.visible(zone, set).is_empty()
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

    /// Carry out the words after the control verb `DIVIDER`: `drag <zone> <dx> <dy>`,
    /// `corner <dx> <dy> [left|right]` (default: the side zone shown, left first) or
    /// `reset <zone>`. `win` is the window's (width, height).
    pub fn divider_command(&mut self, set: &PanelSet, win: (f32, f32), text: &str) -> Result<(), String> {
        const USAGE: &str = "DIVIDER drag <zone> <dx> <dy> | corner <dx> <dy> [left|right] | reset <zone>";
        let w: Vec<&str> = text.split_whitespace().collect();
        let zone = |s: &str| match DockSide::parse(s) {
            Some(z) if z != DockSide::Center => Ok(z),
            _ => Err(format!("no zone named {s:?}; use left, right or bottom")),
        };
        let num = |s: &str| s.parse::<f32>().ok().filter(|n| n.is_finite()).ok_or_else(|| format!("{s:?} is not a number"));
        match w.as_slice() {
            ["drag", z, dx, dy] => {
                let z = zone(z)?;
                if !self.zone_shown(z, set) {
                    return Err(format!("the {} zone has no shown panel, so no divider", z.name()));
                }
                self.drag_divider(z, num(dx)?, num(dy)?, set, win);
                Ok(())
            }
            ["corner", dx, dy, rest @ ..] => {
                let side = match rest {
                    [] => [DockSide::Left, DockSide::Right].into_iter().find(|z| self.zone_shown(*z, set)).ok_or("no left or right zone is shown")?,
                    [s] => zone(s)?,
                    _ => return Err(USAGE.into()),
                };
                if side == DockSide::Bottom || !self.zone_shown(side, set) || !self.zone_shown(DockSide::Bottom, set) {
                    return Err("a corner needs the bottom zone and a shown side zone".into());
                }
                self.drag_corner(side, num(dx)?, num(dy)?, set, win);
                Ok(())
            }
            ["reset", z] => {
                self.reset_divider(zone(z)?);
                Ok(())
            }
            _ => Err(USAGE.into()),
        }
    }

    /// The two settings lines' values: `left:history*,selection;right:;bottom:` (a `*` marks the
    /// front tab) and `left:220,right:240,bottom:180`. Floating panels add a part to the first:
    /// `;float:history@120_120_320_260_left_main` (x, y, width, height, the zone it came from, and the
    /// name of the monitor it was on, left off when none was known).
    pub fn encode(&self) -> (String, String) {
        let tabs = ZONES
            .iter()
            .enumerate()
            .map(|(i, z)| {
                let ids: Vec<String> =
                    self.tabs[i].iter().map(|t| if self.active[i].as_deref() == Some(t) { format!("{t}*") } else { t.clone() }).collect();
                format!("{}:{}", z.name(), ids.join(","))
            })
            .collect::<Vec<_>>()
            .join(";");
        let sizes = ZONES.iter().enumerate().map(|(i, z)| format!("{}:{}", z.name(), self.sizes[i].round())).collect::<Vec<_>>().join(",");
        if self.floating.is_empty() {
            return (tabs, sizes);
        }
        let floats: Vec<String> = self
            .floating
            .iter()
            .map(|f| {
                let mon = f.monitor.as_deref().map_or(String::new(), |m| format!("_{}", crate::monitors::clean_name(m)));
                format!("{}@{}_{}_{}_{}_{}{mon}", f.id, f.pos[0], f.pos[1], f.size[0], f.size[1], f.from.name())
            })
            .collect();
        (format!("{tabs};float:{}", floats.join(",")), sizes)
    }

    /// The layout from the settings values. Whatever does not make sense is ignored: unknown
    /// ids, editor panels, repeats, unknown zones, sizes outside the range. A movable panel the
    /// text leaves out starts in its default zone.
    pub fn decode(tabs: &str, sizes: &str) -> Layout {
        let mut layout = Layout { tabs: Default::default(), ..Layout::default() };
        let mut seen: Vec<String> = Vec::new();
        for part in tabs.split(';') {
            let Some((zone, ids)) = part.split_once(':') else { continue };
            if zone.trim() == "float" {
                for raw in ids.split(',') {
                    let Some((id, rest)) = raw.trim().split_once('@') else { continue };
                    if !is_movable(id) || seen.iter().any(|s| s == id) {
                        continue;
                    }
                    let mut it = rest.split('_');
                    let nums: Vec<f32> = it.by_ref().take(4).filter_map(|n| n.parse().ok()).collect();
                    let from = it.next().and_then(DockSide::parse).filter(|z| zone_index(*z).is_some()).unwrap_or(DockSide::Right);
                    if let [x, y, w, h] = nums[..]
                        && let Some((pos, size)) = clean_rect([x, y], [w, h])
                    {
                        seen.push(id.to_string());
                        let monitor = it.next().filter(|m| !m.is_empty()).map(String::from);
                        layout.floating.push(Float { id: id.to_string(), pos, size, from, monitor });
                    }
                }
                continue;
            }
            let Some(i) = DockSide::parse(zone).and_then(zone_index) else { continue };
            for raw in ids.split(',') {
                let raw = raw.trim();
                let (id, front) = raw.strip_suffix('*').map_or((raw, false), |r| (r, true));
                if !is_movable(id) || seen.iter().any(|s| s == id) {
                    continue;
                }
                seen.push(id.to_string());
                layout.tabs[i].push(id.to_string());
                if front {
                    layout.active[i] = Some(id.to_string());
                }
            }
        }
        for p in REGISTRY.iter().filter(|p| p.default_dock != DockSide::Center && !seen.iter().any(|s| s == p.id)) {
            if let Some(i) = zone_index(p.default_dock) {
                layout.tabs[i].push(p.id.to_string());
            }
        }
        for part in sizes.split(',') {
            if let Some((zone, n)) = part.split_once(':')
                && let (Some(z), Ok(n)) = (DockSide::parse(zone), n.trim().parse::<f32>())
                && (ZONE_SIZE_RANGE.0..=ZONE_SIZE_RANGE.1).contains(&n)
            {
                layout.set_size(z, n);
            }
        }
        layout
    }

    /// For the control channel: `zone.left=history,selection zone.right=- zone.bottom=-
    /// zone.center=waveform,spectral front.left=history front.right=- front.bottom=- maximized=- floating=history float.history=x,y,w,h`.
    /// Only shown panels are listed, in tab order.
    pub fn report(&self, set: &PanelSet) -> String {
        let list = |v: Vec<&str>| if v.is_empty() { "-".to_string() } else { v.join(",") };
        let mut out: Vec<String> = [DockSide::Left, DockSide::Right, DockSide::Bottom, DockSide::Center]
            .iter()
            .map(|z| format!("zone.{}={}", z.name(), list(self.visible(*z, set))))
            .collect();
        for z in ZONES {
            out.push(format!("size.{}={}", z.name(), self.size(z).unwrap_or(0.0).round()));
        }
        for z in ZONES {
            out.push(format!("front.{}={}", z.name(), self.active_in(z, set).unwrap_or("-")));
        }
        out.push(format!("maximized={}", self.maximized(set).unwrap_or("-")));
        let floats = self.floats(set);
        out.push(format!("floating={}", list(floats.iter().map(|f| f.id.as_str()).collect())));
        for f in floats {
            out.push(format!("float.{}={},{},{},{}", f.id, f.pos[0], f.pos[1], f.size[0], f.size[1]));
            if let Some(m) = &f.monitor {
                out.push(format!("floatmon.{}={m}", f.id));
            }
        }
        out.join(" ")
    }

    /// Carry out `move <id> <zone>`, `maximize <id>`, `close <id>` or `activate <id>` (the words
    /// after the control verb `PANEL`) on the layout and the shown set. Returns the control
    /// channel's answer text, or the reason it was refused.
    pub fn apply_command(&mut self, set: &mut PanelSet, text: &str) -> Result<(), String> {
        let mut words = text.split_whitespace();
        let (verb, id) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let known = |id: &str| by_id(id).map(|_| ()).ok_or_else(|| format!("no panel with the id {id:?}"));
        match verb {
            "move" => {
                let zone = words.next().ok_or("PANEL move <id> <left|right|bottom>")?;
                let zone = DockSide::parse(zone).ok_or_else(|| format!("no zone named {zone:?}; use left, right or bottom"))?;
                self.move_to(id, zone, None)?;
                set.set(id, true);
                Ok(())
            }
            "float" => {
                known(id)?;
                let rest: Vec<&str> = words.collect();
                let rect = match rest[..] {
                    [] => None,
                    [x, y, w, h] => {
                        let n: Vec<f32> = [x, y, w, h].iter().filter_map(|v| v.parse().ok()).collect();
                        let [x, y, w, h] = n[..] else { return Err("PANEL float <id> [<x> <y> <w> <h>], in screen points".into()) };
                        Some(([x, y], [w, h]))
                    }
                    _ => return Err("PANEL float <id> [<x> <y> <w> <h>], in screen points".into()),
                };
                self.float(id, rect)?;
                set.set(id, true);
                Ok(())
            }
            "dock" => {
                known(id)?;
                let zone = match words.next() {
                    Some(z) => Some(
                        DockSide::parse(z)
                            .filter(|z| zone_index(*z).is_some())
                            .ok_or_else(|| format!("no zone named {z:?}; use left, right or bottom"))?,
                    ),
                    None => None,
                };
                self.dock(id, zone)?;
                set.set(id, true);
                Ok(())
            }
            "maximize" => {
                known(id)?;
                if self.is_floating(id) {
                    return Err("dock the panel first; a floating panel is not maximised".into());
                }
                set.set(id, true);
                self.toggle_maximize(id);
                Ok(())
            }
            "close" => {
                known(id)?;
                if !is_closable(id) {
                    return Err("the Editor can't be closed; maximize it instead".into());
                }
                set.set(id, false);
                if self.maximized.as_deref() == Some(id) {
                    self.maximized = None;
                }
                Ok(())
            }
            "activate" => {
                known(id)?;
                if self.is_floating(id) {
                    return Ok(());
                }
                if self.activate(id) { Ok(()) } else { Err("that panel is in the centre".into()) }
            }
            _ => Err("PANEL move <id> <zone> | float <id> [x y w h] | dock <id> [zone] | maximize <id> | close <id> | activate <id>".into()),
        }
    }
}
