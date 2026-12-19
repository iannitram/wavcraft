//! Tempo: tap tempo, and a document's tempo and time signature with Bars and Beats times.
//!
//! Tap tempo calculates BPM from tap measurements. A document's tempo and time signature
//! give its times as `bar:beat.tick`, bars and beats counted from 1, ticks from 0: `1:1.000`
//! is the start, `2:3.480` bar 2, beat 3, 480 ticks in. The mapping is `soundcraft-time`'s
//! `TempoMap` (a constant tempo and meter here; 960 ticks to a quarter note). Roadmap A101.

mod bar_beat;
mod bpm;
mod doc_tempo;
mod tap;

#[cfg(test)]
mod doc_tempo_tests;
#[cfg(test)]
mod tests;

pub use bpm::bpm_from_taps;
pub use doc_tempo::{BPM_RANGE, MAX_PARSE_SECONDS, Tempo};
pub use tap::{TAP_RESET_GAP_MS, TAP_WINDOW, TapTempo};
