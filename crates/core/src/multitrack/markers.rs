//! Session markers and ranges (f110, roadmap C084): sorted memory locations on [`super::Multitrack`].

use serde_json::json;
use soundcraft_model::MarkerKind;

use super::{MtError, Multitrack, clean_name, err};

impl Multitrack {
    /// Add a marker at `start` seconds, or a range when `end` is given and later than `start`.
    /// `None` names it "Marker N" / "Range N" from its number. Returns its 1-based position.
    pub fn add_marker(&mut self, name: Option<&str>, start: f64, end: Option<f64>) -> Result<usize, MtError> {
        if !start.is_finite() || start < 0.0 || end.is_some_and(|e| !e.is_finite() || e < 0.0) {
            return err("marker times are seconds, 0 or more");
        }
        let rate = self.session.sample_rate;
        let (s0, s1) = (rate.samples(start), rate.samples(end.unwrap_or(start)));
        if s1 < s0 {
            return err("a range ends after it starts");
        }
        let kind = if s1 > s0 { MarkerKind::Selection } else { MarkerKind::Marker };
        let name = match name {
            Some(n) => clean_name(n)?,
            None => {
                let n = self.session.markers.iter().map(|m| m.number).max().unwrap_or(0) + 1;
                format!("{} {n}", if kind == MarkerKind::Selection { "Range" } else { "Marker" })
            }
        };
        let id = self.session.add_marker(&name, kind, s0, s1);
        Ok(self.session.markers.iter().position(|m| m.id == id).map_or(0, |i| i + 1))
    }

    /// A marker at the playhead.
    pub fn add_marker_at_playhead(&mut self) -> Result<usize, MtError> {
        self.add_marker(None, self.playhead_seconds(), None)
    }

    /// A range from the time selection (a marker at the playhead when the selection is a point).
    pub fn add_marker_from_selection(&mut self) -> Result<usize, MtError> {
        match self.selection_seconds() {
            Some((a, b)) => self.add_marker(None, a, Some(b)),
            None => self.add_marker_at_playhead(),
        }
    }

    /// Total markers and ranges in the session.
    pub fn marker_count(&self) -> usize {
        self.session.markers.len()
    }

    /// Convert a 1-based marker position to its 0-based index in `session.markers`.
    fn marker_index(&self, pos: usize) -> Result<usize, MtError> {
        if pos >= 1 && pos <= self.session.markers.len() {
            Ok(pos - 1)
        } else {
            err(format!("no marker {pos}; there are {}", self.session.markers.len()))
        }
    }

    /// Rename the marker at 1-based time-order position `pos`.
    pub fn rename_marker(&mut self, pos: usize, name: &str) -> Result<(), MtError> {
        let name = clean_name(name)?;
        let i = self.marker_index(pos)?;
        self.session.markers[i].name = name;
        Ok(())
    }

    /// Delete the marker at 1-based time-order position `pos`.
    pub fn delete_marker(&mut self, pos: usize) -> Result<(), MtError> {
        let i = self.marker_index(pos)?;
        self.session.markers.remove(i);
        Ok(())
    }

    /// Move the playhead to the next marker's start (after the playhead). Returns the marker's
    /// 1-based position, or an error when there is none (the playhead stays).
    pub fn next_marker(&mut self) -> Result<usize, MtError> {
        let ph = self.session.edit.playhead;
        match self.session.markers.iter().position(|m| m.start > ph) {
            Some(i) => {
                self.session.edit.playhead = self.session.markers[i].start;
                Ok(i + 1)
            }
            None => err("no marker after the playhead"),
        }
    }

    /// Move the playhead to the previous marker's start (before the playhead).
    pub fn prev_marker(&mut self) -> Result<usize, MtError> {
        let ph = self.session.edit.playhead;
        match self.session.markers.iter().rposition(|m| m.start < ph) {
            Some(i) => {
                self.session.edit.playhead = self.session.markers[i].start;
                Ok(i + 1)
            }
            None => err("no marker before the playhead"),
        }
    }

    /// Playhead, selection and markers as one line of JSON (for `SMARKER state`).
    pub fn markers_state_json(&self) -> String {
        json!({"playhead": self.playhead_seconds(), "selection": self.selection_seconds(), "markers": self.markers_json()}).to_string()
    }

    /// The markers as JSON values (position, name, kind, start and end in seconds).
    pub fn markers_json(&self) -> Vec<serde_json::Value> {
        let rate = self.session.sample_rate;
        self.session
            .markers
            .iter()
            .enumerate()
            .map(|(i, m)| {
                json!({"index": i + 1, "name": m.name, "range": m.kind == MarkerKind::Selection, "start": rate.seconds(m.start), "end": rate.seconds(m.end)})
            })
            .collect()
    }
}
