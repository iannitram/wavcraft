//! Control-channel command handlers (`DIVIDER` and `PANEL`).

use super::super::registry::{DockSide, PanelSet, by_id, is_closable};
use super::{Layout, zone_index};

impl Layout {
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
