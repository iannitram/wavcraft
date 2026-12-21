//! Journal decoder for autosave recovery.

mod records;

use super::super::Extra;
use super::MAGIC;
use super::checksum::fnv1a;
use crate::doc::SourceFormat;
use crate::markers::Marker;
use crate::store::BlockRef;

/// A journal read back, not yet tied to a store.
pub(in super::super) struct Parsed {
    pub(in super::super) next_id: u64,
    pub(in super::super) sources: Vec<SourceFormat>,
    pub(in super::super) blocks: Vec<BlockRef>,
    pub(in super::super) chans: Vec<Vec<(u64, u32, u32)>>,
    pub(in super::super) steps: Vec<ParsedStep>,
    /// Per step with a `marks` line: its step index and next marker id.
    pub(in super::super) marks: Vec<(usize, u64)>,
    /// Per `mark` line: its step index and the marker.
    pub(in super::super) mark_items: Vec<(usize, Marker)>,
    pub(in super::super) extras: Vec<(usize, Extra)>,
    pub(in super::super) cursor: usize,
}

/// A step as read: label, sample rate, source index, channel indexes.
pub(in super::super) struct ParsedStep {
    pub(in super::super) label: String,
    pub(in super::super) rate: u32,
    pub(in super::super) source: usize,
    pub(in super::super) chans: Vec<usize>,
}

/// Parse an unsigned integer token from a journal line.
fn num(t: Option<&str>) -> Result<u64, String> {
    t.ok_or("a line is too short")?.parse::<u64>().map_err(|_| "a number is wrong".to_string())
}

/// Decode and validate a journal text into a `Parsed` snapshot.
pub(in super::super) fn decode(text: &str) -> Result<Parsed, String> {
    let sum_at = text.rfind("sum ").ok_or("no checksum line (the journal is cut short)")?;
    let (body, tail) = text.split_at(sum_at);
    if tail.trim_end().strip_prefix("sum ").map(str::trim) != Some(&format!("{:016x}", fnv1a(body.as_bytes()))) {
        return Err("the checksum does not match (the journal is damaged)".to_string());
    }
    let mut lines = body.lines();
    if lines.next() != Some(MAGIC) {
        return Err("not a journal this version reads".to_string());
    }
    let mut p = Parsed {
        next_id: 0,
        sources: Vec::new(),
        blocks: Vec::new(),
        chans: Vec::new(),
        steps: Vec::new(),
        marks: Vec::new(),
        mark_items: Vec::new(),
        extras: Vec::new(),
        cursor: usize::MAX,
    };
    for line in lines {
        records::apply_line(&mut p, line)?;
    }
    if p.steps.is_empty() || p.cursor >= p.steps.len() || p.next_id == 0 || p.steps.iter().any(|s| s.rate == 0) {
        return Err("the journal is incomplete".to_string());
    }
    if p.steps.iter().any(|s| s.source >= p.sources.len()) {
        return Err("a step names a source that is not there".to_string());
    }
    if p.extras.iter().any(|(i, _)| *i >= p.steps.len()) {
        return Err("an extra record names a step that is not there".to_string());
    }
    if p.marks.iter().any(|(i, _)| *i >= p.steps.len()) || p.mark_items.iter().any(|(i, _)| *i >= p.steps.len()) {
        return Err("a marker names a step that is not there".to_string());
    }
    Ok(p)
}
