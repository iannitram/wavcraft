//! Table view state: sort order, filter text, visible columns, and expanded file rows.

use super::{Col, Line, Row};

/// How the table is ordered and narrowed. Not saved with a session.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// The sort column and whether it ascends; `None` is the order opened.
    pub sort: Option<(Col, bool)>,
    pub filter: String,
    /// The columns shown, left to right.
    pub columns: Vec<Col>,
    /// Files shown with a row per channel, by `Row::key`. Kept for the session.
    pub expanded: std::collections::BTreeSet<String>,
}

impl Default for View {
    fn default() -> Self {
        View { sort: None, filter: String::new(), columns: Col::DEFAULT.to_vec(), expanded: Default::default() }
    }
}

impl View {
    /// A header click: sort by `col` ascending; again, descending; again, back to the order opened.
    pub fn click_header(&mut self, col: Col) {
        self.sort = match self.sort {
            Some((c, true)) if c == col => Some((col, false)),
            Some((c, false)) if c == col => None,
            _ => Some((col, true)),
        };
    }

    /// The rows to show, in order: those matching the filter (case-insensitive text anywhere in
    /// the name, path, format or title), sorted. Ties keep the order opened.
    pub fn arrange<'a>(&self, rows: &'a [Row]) -> Vec<&'a Row> {
        let needle = self.filter.trim().to_lowercase();
        let mut out: Vec<&Row> = rows
            .iter()
            .filter(|r| needle.is_empty() || [&r.name, &r.path, &r.format, &r.title].iter().any(|s| s.to_lowercase().contains(&needle)))
            .collect();
        if let Some((col, asc)) = self.sort {
            out.sort_by(|a, b| {
                let o = col.compare(a, b);
                (if asc { o } else { o.reverse() }).then(a.doc.cmp(&b.doc))
            });
        }
        out
    }

    pub fn is_expanded(&self, row: &Row) -> bool {
        !row.imported && self.expanded.contains(&row.key())
    }

    /// Expand or collapse a file. An imported file (not open) cannot be expanded.
    pub fn set_expanded(&mut self, row: &Row, on: bool) -> Result<(), String> {
        if row.imported {
            return Err("open the file first: only an open file shows its channels".to_string());
        }
        if on {
            self.expanded.insert(row.key());
        } else {
            self.expanded.remove(&row.key());
        }
        Ok(())
    }

    /// `arrange`, with a channel line under each expanded file.
    pub fn lines<'a>(&self, rows: &'a [Row]) -> Vec<Line<'a>> {
        let mut out = Vec::new();
        for r in self.arrange(rows) {
            out.push(Line::File(r));
            if self.is_expanded(r) {
                out.extend((0..r.channels).map(|ch| Line::Channel { row: r, ch }));
            }
        }
        out
    }

    /// `name:asc`, `rate:desc` or `none`, for the control channel.
    pub fn sort_text(&self) -> String {
        self.sort.map_or_else(|| "none".to_string(), |(c, asc)| format!("{}:{}", c.key(), if asc { "asc" } else { "desc" }))
    }
}
