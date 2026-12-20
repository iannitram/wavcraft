//! Marker list export and import (C085): the session's markers as CSV text, and back.
//!
//! The text has the header `name,start_s,end_s` and one line per marker, ending in CRLF
//! (RFC 4180). A name that holds a comma, a quote or a line break is wrapped in quotes with
//! inner quotes doubled. `end_s` is empty for a point marker. Times are seconds.

mod csv;
mod session;
#[cfg(test)]
mod tests;

pub use csv::{markers_csv, parse_markers_csv};

/// One marker as a row of the list: a point marker has no end.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerRow {
    pub name: String,
    pub start_s: f64,
    pub end_s: Option<f64>,
}

/// Why a row cannot become a marker, or `Ok` when it can.
fn check_row(row: &MarkerRow) -> Result<(), &'static str> {
    if row.name.trim().is_empty() {
        return Err("the name is empty");
    }
    if !row.start_s.is_finite() || row.start_s < 0.0 {
        return Err("start_s is not a number of seconds, 0 or more");
    }
    if let Some(end) = row.end_s {
        if !end.is_finite() || end < 0.0 {
            return Err("end_s is not a number of seconds, 0 or more");
        }
        if end < row.start_s {
            return Err("a range ends after it starts");
        }
    }
    Ok(())
}
