//! Filler and pause finder data model and transcript row extraction.

use wavcraft_core::check::list::time_text;
use wavcraft_core::transcript::{Transcript, filler};

/// One row of the filler and pause finder (L4.5): the filler word's text or `"Pause"`, and where
/// it starts.
pub struct FinderRow {
    /// The filler word's text, or `"Pause"`.
    pub label: String,
    /// Where the filler or the pause starts, as `m:ss.mmm` ([`wavcraft_core::check::list::time_text`]).
    pub time: String,
}

/// One row per filler of `t` ([`filler::fillers`] with [`filler::DEFAULT_FILLERS`], in word order),
/// then one per pause ([`filler::pauses`] with [`filler::default_pause_frames`], in time order). A
/// filler's time is its word's start; a pause's time is where it starts.
pub fn finder_rows(t: &Transcript) -> Vec<FinderRow> {
    let rate = t.sample_rate;
    let mut rows: Vec<FinderRow> = filler::fillers(t, &filler::DEFAULT_FILLERS)
        .into_iter()
        .map(|index| {
            let word = &t.words[index];
            FinderRow { label: word.text.clone(), time: time_text(word.start, rate) }
        })
        .collect();
    rows.extend(
        filler::pauses(t, filler::default_pause_frames(rate))
            .into_iter()
            .map(|range| FinderRow { label: "Pause".to_string(), time: time_text(range.start, rate) }),
    );
    rows
}

/// The finder's state, kept by the window from frame to frame: the ticks and the Shorten Pauses To
/// value.
pub struct Finder {
    /// One tick per row; [`super::show_finder`] resizes it to the row count.
    pub ticked: Vec<bool>,
    /// The Shorten Pauses To field, in milliseconds.
    pub shorten_ms: u64,
}

/// The pause Shorten Pauses To starts at, in milliseconds: never 0, which would cut every pause out.
const DEFAULT_SHORTEN_MS: u64 = 500;

impl Default for Finder {
    /// No ticks, and half a second in the Shorten Pauses To field.
    fn default() -> Self {
        Self { ticked: Vec::new(), shorten_ms: DEFAULT_SHORTEN_MS }
    }
}

/// What the finder asked for this frame.
#[derive(Debug, PartialEq, Eq)]
pub enum FinderAction {
    /// Remove the listed rows, in row order: the ticked rows (Remove Selected) or every row
    /// (Remove All).
    Remove(Vec<usize>),
    /// Shorten every pause longer than the field's milliseconds.
    Shorten(u64),
}
