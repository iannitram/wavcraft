use std::ops::Range;

use super::{Marker, Markers};

/// The markers picked in the Markers panel: ids (they survive edits that reorder the list) and
/// the row Shift-click extends from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkerPick {
    pub ids: Vec<u64>,
    anchor: Option<u64>,
}

impl MarkerPick {
    /// A click on row `index`: plain picks only it; `ctrl` toggles it; `shift` picks the rows
    /// from the last plain/ctrl click to it (added to the pick when `ctrl` is also held).
    pub fn click(&mut self, markers: &Markers, index: usize, shift: bool, ctrl: bool) {
        let Some(id) = markers.id_at(index) else { return };
        let anchor = self.anchor.and_then(|a| markers.index_of(a));
        match (shift, anchor) {
            (true, Some(a)) => {
                let (lo, hi) = (a.min(index), a.max(index));
                let rows: Vec<u64> = (lo..=hi).filter_map(|i| markers.id_at(i)).collect();
                if !ctrl {
                    self.ids.clear();
                }
                for r in rows {
                    if !self.ids.contains(&r) {
                        self.ids.push(r);
                    }
                }
            }
            (_, _) if ctrl => {
                if let Some(p) = self.ids.iter().position(|&i| i == id) {
                    self.ids.remove(p);
                } else {
                    self.ids.push(id);
                }
                self.anchor = Some(id);
            }
            _ => {
                self.ids = vec![id];
                self.anchor = Some(id);
            }
        }
    }

    /// The picked ids that still exist, as positions in list order.
    pub fn indices(&self, markers: &Markers) -> Vec<usize> {
        let mut v: Vec<usize> = self.ids.iter().filter_map(|&i| markers.index_of(i)).collect();
        v.sort_unstable();
        v
    }

    /// The span of the picked markers (the time selection a click makes): the first start to the
    /// last end. `None` when nothing is picked.
    pub fn span(&self, markers: &Markers) -> Option<Range<u64>> {
        let picked: Vec<&Marker> = markers.iter().filter(|m| self.ids.contains(&m.id)).collect();
        let start = picked.iter().map(|m| m.start).min()?;
        let end = picked.iter().map(|m| m.end.max(m.start)).max()?;
        Some(start..end)
    }
}
