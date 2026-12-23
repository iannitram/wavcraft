//! Marker colours and descriptions as a journal record (the `mark` line has no place for them):
//! one `<id> <colour> <description>` line per marker that has either.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::Arc;

use super::super::format::{esc, unesc};
use crate::doc::DocState;
use crate::markers::{Markers, PALETTE};

/// A record longer than this is not parsed.
const MAX_BYTES: usize = 16 << 20;

/// Colour and description by marker id.
type Styles = HashMap<u64, (u8, String)>;

/// The lines for the markers of `m` that have a colour or a description.
fn encode(m: &Markers) -> String {
    let mut o = String::new();
    for k in m.iter().filter(|k| k.color != 0 || !k.description.is_empty()) {
        let _ = writeln!(o, "{} {} {}", k.id, k.color, esc(&k.description));
    }
    o
}

/// The record for `now`, unless its styles are those of the step before.
pub(super) fn changed(before: Option<&Markers>, now: &Markers) -> Option<String> {
    let data = encode(now);
    (data != before.map(encode).unwrap_or_default()).then_some(data)
}

/// The styles a record holds.
pub(super) fn read(data: &str) -> Result<Styles, String> {
    if data.len() > MAX_BYTES {
        return Err("it is too long".to_string());
    }
    let mut out = Styles::new();
    for line in data.lines() {
        let mut t = line.split(' ');
        let id = t.next().and_then(|x| x.parse().ok()).ok_or("a marker id is wrong")?;
        let color: u8 = t.next().and_then(|x| x.parse().ok()).ok_or("a colour is wrong")?;
        if usize::from(color) > PALETTE.len() {
            return Err("a colour is out of range".to_string());
        }
        out.insert(id, (color, unesc(t.next().ok_or("a line is too short")?)?));
    }
    Ok(out)
}

/// Give `state`'s markers their colours and descriptions.
pub(super) fn put(styles: &Styles, state: &mut DocState) {
    let markers = state.markers();
    if !markers.iter().any(|k| styles.contains_key(&k.id)) {
        return;
    }
    let mut list = markers.as_slice().to_vec();
    for k in &mut list {
        if let Some((color, description)) = styles.get(&k.id) {
            k.color = *color;
            k.description.clone_from(description);
        }
    }
    let next_id = markers.next_id();
    *state = state.with_markers(Arc::new(Markers::from_raw(list, next_id)));
}
