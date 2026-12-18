//! Session marker export and import methods on [`Multitrack`].

use soundcraft_model::MarkerKind;

use super::super::{MtError, Multitrack, err};
use super::{MarkerRow, check_row};

impl Multitrack {
    /// The session's markers as rows, in time order (the session keeps them sorted by start).
    pub fn marker_rows(&self) -> Vec<MarkerRow> {
        let rate = self.session.sample_rate;
        self.session
            .markers
            .iter()
            .map(|m| MarkerRow {
                name: m.name.clone(),
                start_s: rate.seconds(m.start),
                end_s: (m.kind == MarkerKind::Selection).then(|| rate.seconds(m.end)),
            })
            .collect()
    }

    /// Add every row through `add_marker`, in the order given. All rows are checked first: when
    /// one is bad nothing is added and the error names its row (1-based). Returns how many
    /// markers were added.
    pub fn import_markers(&mut self, rows: &[MarkerRow]) -> Result<usize, MtError> {
        for (i, row) in rows.iter().enumerate() {
            if let Err(why) = check_row(row) {
                return err(format!("row {}: {why}", i + 1));
            }
        }
        for row in rows {
            self.add_marker(Some(&row.name), row.start_s, row.end_s)?;
        }
        Ok(rows.len())
    }
}
