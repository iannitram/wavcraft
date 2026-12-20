//! Settings encoding, decoding, and control-channel reporting for panel layouts.

use super::super::registry::{DockSide, PanelSet, REGISTRY, ZONES};
use super::floating::clean_rect;
use super::{Float, Layout, ZONE_SIZE_RANGE, is_movable, zone_index};

impl Layout {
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
}
