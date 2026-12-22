//! The state a journal keeps beside the piece table (metadata, marker colours and descriptions,
//! the transcript), as [`Extra`] records. A record holds from its step until the next record of
//! its key, so a value shared by many steps is written once; an older journal has none.

mod marks;
mod meta;
mod rebuild;
mod transcript;

use std::collections::HashMap;
use std::sync::Arc;

use super::super::{Extra, Snapshot};
use crate::doc::DocState;

const META: &str = "doc-meta";
const STYLE: &str = "marker-style";
const TRANSCRIPT: &str = "doc-transcript";
/// The version of all three records.
const VERSION: u32 = 1;

/// The records of `snap`, each with its step index: one wherever a value differs from the step before.
pub(super) fn records(snap: &Snapshot) -> Vec<(usize, Extra)> {
    let mut out = Vec::new();
    let mut before: Option<&Arc<DocState>> = None;
    for (i, (_, st)) in snap.steps.iter().enumerate() {
        let mut add = |key: &str, data: String| out.push((i, Extra { key: key.to_string(), version: VERSION, data }));
        if let Some(data) = meta::changed(before.map(|b| b.source()), st.source()) {
            add(META, data);
        }
        if let Some(data) = marks::changed(before.map(|b| b.markers().as_ref()), st.markers()) {
            add(STYLE, data);
        }
        if let Some(data) = transcript::changed(before.and_then(|b| b.transcript()), st.transcript()) {
            add(TRANSCRIPT, data);
        }
        before = Some(st);
    }
    out
}

/// Put the records back onto the rebuilt `steps`, taking them out of `extras` (parallel to
/// `steps`). A record that cannot be read leaves nothing in force (never an earlier value) and
/// the audio still comes back. Returns what could not be restored, for the user to be told.
pub(in super::super) fn apply(steps: &mut [(String, DocState)], extras: &mut [Vec<Extra>], cursor: usize) -> Vec<&'static str> {
    let mut meta = meta::Restore::default();
    let mut styles = HashMap::new();
    let mut words = Vec::new();
    let (mut bad_meta, mut bad_style) = (false, false);
    for (i, ((_, state), list)) in steps.iter_mut().zip(extras).enumerate() {
        list.retain_mut(|x| {
            let ours = x.version == VERSION && [META, STYLE, TRANSCRIPT].contains(&x.key.as_str());
            if ours {
                let read = match x.key.as_str() {
                    META => meta.read(&x.data).inspect_err(|_| bad_meta = true),
                    STYLE => marks::read(&x.data).map(|s| styles = s).inspect_err(|_| {
                        styles.clear();
                        bad_style = true;
                    }),
                    _ => {
                        words.push((i, std::mem::take(&mut x.data)));
                        Ok(())
                    }
                };
                if let Err(why) = read {
                    log::warn!(target: "wavcraft", "recovery: a {} record was skipped: {why}", x.key);
                }
            }
            !ours
        });
        meta.put(state);
        marks::put(&styles, state);
    }
    let mut lost = Vec::new();
    if bad_meta {
        lost.push("some metadata");
    }
    if bad_style {
        lost.push("some marker colours and descriptions");
    }
    lost.extend(rebuild::apply(steps, &words, cursor, rebuild::MAX_REBUILT_BYTES));
    lost
}
