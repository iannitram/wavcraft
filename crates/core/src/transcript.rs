//! The word-timed transcript of a document (v1 section L, roadmap L1, #1057).
//!
//! A [`Transcript`] is the words in order, each with its start and end **frame** at the
//! document's sample rate (end exclusive). Words never overlap: each starts at or after the
//! previous one's end. It is written as JSON ([`Transcript::to_json`]) and read back strictly
//! ([`Transcript::from_json`]): an unknown version, a missing field, a number that is not a
//! whole frame, an empty or backwards word or an overlap is an error, never a guess.
//!
//! The transcript is kept beside the audio file as `<file name>.transcript.json`
//! ([`sidecar_path`], [`save_beside`], [`load_beside`]).

use std::ffi::OsString;
use std::io::{self, Read};
use std::ops::Range;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::cut_edges::{Reach, quiet_ranges};
use crate::doc::DocState;
use crate::doc::edit::{self, Change, ChannelMask, Crossfades, Edit, EditError};
use crate::markers::Shift;

pub mod align;
pub mod export;
pub mod filler;
pub mod mel;
pub mod models;
mod run;
pub mod search;
pub mod windows;

pub use run::{FakeEngine, SpeechEngine, transcribe};
#[cfg(feature = "whisper")]
pub use run::{WhisperEngine, map_asr_words};

/// The JSON layout this build writes and reads.
pub const VERSION: u32 = 1;

/// One word: its text and its frames `start..end` (end exclusive, `start < end`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub start: u64,
    pub end: u64,
}

/// The words of a document, in order, with frame times at `sample_rate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    /// Always [`VERSION`] for a transcript this build made or read.
    pub version: u32,
    pub sample_rate: u32,
    pub words: Vec<Word>,
}

/// The frames of `w` once `range` is replaced by `len` frames; None when the word lies wholly
/// inside a non-empty `range`. An empty `range` is an insert at its start: a word starting there
/// moves, and a word spanning it grows.
fn after_edit(w: &Word, range: &Range<u64>, len: u64) -> Option<(u64, u64)> {
    let n = range.end - range.start;
    if n == 0 {
        let start = if w.start < range.start { w.start } else { w.start + len };
        let end = if w.end <= range.start { w.end } else { w.end + len };
        return Some((start, end));
    }
    if w.start >= range.start && w.end <= range.end {
        return None;
    }
    let map = |p: u64, is_start: bool| {
        if p <= range.start {
            p
        } else if p >= range.end {
            p - n + len
        } else if is_start {
            range.start + len
        } else {
            range.start
        }
    };
    Some((map(w.start, true), map(w.end, false)))
}

fn bad(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("transcript: {}", what.into()))
}

impl Transcript {
    /// A transcript of the current version.
    pub fn new(sample_rate: u32, words: Vec<Word>) -> Transcript {
        Transcript { version: VERSION, sample_rate, words }
    }

    /// The index of the word that covers `frame`: its start is at or before `frame` and its end
    /// after it (start inclusive, end exclusive). `None` for a frame in a gap between words, before
    /// the first word, after the last, or in an empty transcript. Found by binary search, so the
    /// words must be in order and not overlap, as [`Transcript::check`] requires.
    pub fn word_at(&self, frame: u64) -> Option<usize> {
        // The words starting at or before `frame` form a prefix; the last of them is the only
        // candidate, since no earlier word can reach past a later word's start.
        let after = self.words.partition_point(|w| w.start <= frame);
        let i = after.checked_sub(1)?;
        (frame < self.words[i].end).then_some(i)
    }

    /// A copy with the words an edit leaves at the frames it moves them to, in the same rules as
    /// [`crate::markers::Markers::moved_by`]: a word wholly inside a removed range goes, one that
    /// straddles an edge is cut to what is left, a later word moves with the audio. An insert at a
    /// word's start moves that word, and a word spanning the insert grows. A crop keeps only the
    /// words inside its range, cut to it.
    pub fn moved_by(&self, shift: &Shift) -> Transcript {
        let words = self
            .words
            .iter()
            .filter_map(|w| {
                let (start, end) = match shift {
                    Shift::None => (w.start, w.end),
                    Shift::Delete(r) => after_edit(w, r, 0)?,
                    Shift::Insert { at, len } => after_edit(w, &(*at..*at), *len)?,
                    Shift::Replace { range, len } => after_edit(w, range, *len)?,
                    Shift::Crop(r) => {
                        if w.end <= r.start || w.start >= r.end {
                            return None;
                        }
                        (w.start.max(r.start) - r.start, w.end.min(r.end) - r.start)
                    }
                };
                Some(Word { text: w.text.clone(), start, end })
            })
            .collect();
        Transcript { version: self.version, sample_rate: self.sample_rate, words }
    }

    /// The frames from the start of the word at `first` to the end of the word at `last`, for a
    /// selection dragged either way: the two indices may come in either order. An index past the
    /// last word gives the empty range `0..0`, never a panic.
    pub fn range_of(&self, first: usize, last: usize) -> Range<u64> {
        let (Some(a), Some(b)) = (self.words.get(first.min(last)), self.words.get(first.max(last))) else {
            return 0..0;
        };
        a.start..b.end
    }

    /// Whether this transcript is one [`Transcript::from_json`] would accept: the current
    /// version, a sample rate above 0, every word `start < end`, none starting before the
    /// previous one's end.
    pub fn check(&self) -> io::Result<()> {
        if self.version != VERSION {
            return Err(bad(format!("version {} (this build reads {VERSION})", self.version)));
        }
        if self.sample_rate == 0 {
            return Err(bad("sample rate 0"));
        }
        let mut prev_end = 0u64;
        for (i, w) in self.words.iter().enumerate() {
            if w.start >= w.end {
                return Err(bad(format!("word {i} starts at {} and ends at {}", w.start, w.end)));
            }
            if w.start < prev_end {
                return Err(bad(format!("word {i} starts at {}, before the previous word ends at {prev_end}", w.start)));
            }
            prev_end = w.end;
        }
        Ok(())
    }

    /// The JSON form: `{"version":1,"sample_rate":…,"words":[{"text":…,"start":…,"end":…},…]}`.
    pub fn to_json(&self) -> String {
        let words: Vec<Value> = self
            .words
            .iter()
            .map(|w| {
                let mut m = Map::new();
                m.insert("text".into(), Value::from(w.text.as_str()));
                m.insert("start".into(), Value::from(w.start));
                m.insert("end".into(), Value::from(w.end));
                Value::Object(m)
            })
            .collect();
        let mut m = Map::new();
        m.insert("version".into(), Value::from(self.version));
        m.insert("sample_rate".into(), Value::from(self.sample_rate));
        m.insert("words".into(), Value::Array(words));
        Value::Object(m).to_string()
    }

    /// Read the JSON form back. Anything [`Transcript::check`] refuses, or that is not that
    /// layout, is an `InvalidData` error.
    pub fn from_json(text: &str) -> io::Result<Transcript> {
        let v: Value = serde_json::from_str(text).map_err(|e| bad(format!("not JSON ({e})")))?;
        let obj = v.as_object().ok_or_else(|| bad("not an object"))?;
        let version = u32_field(obj, "version")?;
        if version != VERSION {
            return Err(bad(format!("version {version} (this build reads {VERSION})")));
        }
        let sample_rate = u32_field(obj, "sample_rate")?;
        let list = obj.get("words").and_then(Value::as_array).ok_or_else(|| bad("no word list"))?;
        let mut words = Vec::new();
        words.try_reserve_exact(list.len()).map_err(|_| io::Error::new(io::ErrorKind::OutOfMemory, "transcript: too many words"))?;
        for (i, w) in list.iter().enumerate() {
            let w = w.as_object().ok_or_else(|| bad(format!("word {i} is not an object")))?;
            let text = w.get("text").and_then(Value::as_str).ok_or_else(|| bad(format!("word {i} has no text")))?;
            let frame = |key: &str| w.get(key).and_then(Value::as_u64).ok_or_else(|| bad(format!("word {i} has no whole-frame {key}")));
            words.push(Word { text: text.to_string(), start: frame("start")?, end: frame("end")? });
        }
        let t = Transcript { version, sample_rate, words };
        t.check()?;
        Ok(t)
    }
}

/// `t` with every shift in `shifts` folded in, in order. A [`Shift::None`] leaves the
/// transcript exactly as it was; an empty list returns `t` unchanged. This is the same
/// result as calling [`Transcript::moved_by`] once per shift.
pub fn fold_shifts(t: &Transcript, shifts: &[Shift]) -> Transcript {
    let mut out = t.clone();
    for shift in shifts {
        if matches!(shift, Shift::None) {
            continue;
        }
        out = out.moved_by(shift);
    }
    out
}

/// The pixel boxes of the words a transcript lane `width_px` wide shows for the frames
/// `view_start..view_end`: one `(x0, x1, index)` per word that overlaps the view, in word
/// order, with the clipped edge at the lane edge. A word wholly outside the view, an empty
/// view and a zero width give no box.
pub fn lane_boxes(words: &[Word], view_start: u64, view_end: u64, width_px: u32) -> Vec<(u32, u32, usize)> {
    if view_end <= view_start || width_px == 0 {
        return Vec::new();
    }
    let span = u128::from(view_end - view_start);
    let width = u128::from(width_px);
    let x = |frame: u64| ((u128::from(frame - view_start) * width) / span) as u32;
    words
        .iter()
        .enumerate()
        .filter(|(_, w)| w.end > view_start && w.start < view_end)
        .map(|(index, w)| (x(w.start.max(view_start)), x(w.end.min(view_end)), index))
        .collect()
}

/// Delete the words from `first` through `last`, inclusive, as one ordinary edit. The indices
/// may be dragged in either direction; an invalid index gives the empty range and a no-op edit.
/// Keeps exact `range_of` bounds (no quiet-edge snapping).
pub fn delete_words(doc: &DocState, first: usize, last: usize, crossfades: Crossfades) -> Result<Edit, EditError> {
    let range = doc.transcript().map_or(0..0, |transcript| transcript.range_of(first, last));
    delete_ranges(doc, &[range], crossfades, edit::DELETE)
}

/// Delete the words from `first` through `last`, inclusive, snapping each cut edge to the
/// quietest nearby zero crossing via [`cut_edges::quiet_ranges`](crate::cut_edges::quiet_ranges)
/// at `Reach::at_rate(doc.sample_rate())` so cuts avoid mid-phoneme clicks.
pub fn delete_words_quiet(doc: &DocState, first: usize, last: usize, crossfades: Crossfades) -> Result<Edit, EditError> {
    let range = doc.transcript().map_or(0..0, |transcript| transcript.range_of(first, last));
    delete_ranges_quiet(doc, &[range], &Reach::at_rate(doc.sample_rate()), crossfades, edit::DELETE)
}

fn validate_non_overlapping(ranges: &[Range<u64>]) -> Result<Vec<Range<u64>>, EditError> {
    let mut cuts: Vec<Range<u64>> = ranges.iter().filter(|r| r.start < r.end).cloned().collect();
    cuts.sort_by_key(|r| r.start);
    for (a, b) in cuts.iter().zip(cuts.iter().skip(1)) {
        if b.start < a.end {
            return Err(EditError::Unsupported(format!("ranges {}..{} and {}..{} overlap", a.start, a.end, b.start, b.end)));
        }
    }
    Ok(cuts)
}

/// Reads only the short `frames` window across all channels summed to mono (never loads the
/// whole document into RAM).
fn read_mono_window(doc: &DocState, frames: Range<u64>) -> Option<Vec<f32>> {
    let len = usize::try_from(frames.end.checked_sub(frames.start)?).ok()?;
    let channels = doc.channel_count();
    if len == 0 || channels == 0 {
        return None;
    }
    let mut mono = vec![0.0f32; len];
    let mut scratch = vec![0.0f32; len];
    for ch in 0..channels {
        let got = doc.read(ch, frames.start, &mut scratch).ok()?;
        if got != len {
            return None;
        }
        for (dst, src) in mono.iter_mut().zip(scratch.iter()) {
            *dst += *src;
        }
    }
    Some(mono)
}

/// Cut several ranges from every channel as one [`Edit`], the way Delete Silence does, so
/// removing every filler is one History step (L4.3, #1060). The ranges may come in any order and
/// empty ranges are ignored: the rest are sorted by start, refused with
/// [`EditError::Unsupported`] when two overlap (touching edges do not overlap), and cut last to
/// first through [`edit::delete`] so the frame numbers of the cuts still to come stay true. The
/// result is a no-op edit when no non-empty range is left.
pub fn delete_ranges(doc: &DocState, ranges: &[Range<u64>], crossfades: Crossfades, label: &str) -> Result<Edit, EditError> {
    let cuts = validate_non_overlapping(ranges)?;
    let mut state = doc.clone();
    let mut shifts: Vec<Shift> = Vec::new();
    for r in cuts.iter().rev() {
        let e = edit::delete(&state, r.clone(), ChannelMask::ALL, crossfades)?;
        shifts.extend(e.shifts);
        state = e.state;
    }
    let change = cuts.first().map_or(Change::None, |r| Change::LengthFrom { frame: r.start });
    Ok(Edit { state, label: label.to_string(), change, shifts })
}

/// Variant of [`delete_ranges`] that snaps each cut edge through
/// [`cut_edges::quiet_ranges`](crate::cut_edges::quiet_ranges) using `reach` before cutting
/// last to first (L3.6). Passing `Reach::zero()` preserves exact un-snapped bounds.
pub fn delete_ranges_quiet(doc: &DocState, ranges: &[Range<u64>], reach: &Reach, crossfades: Crossfades, label: &str) -> Result<Edit, EditError> {
    let cuts = validate_non_overlapping(ranges)?;
    if cuts.is_empty() {
        return Ok(Edit::noop(doc, label));
    }
    let snapped = quiet_ranges(&cuts, doc.len_frames(), reach, |frames| read_mono_window(doc, frames));
    delete_ranges(doc, &snapped, crossfades, label)
}

/// Remove the transcript words at `indices` (for example from [`filler::fillers`] or
/// [`filler::repeats`]) in one undoable edit with quiet-edge splice snapping (L3.6). Adjacent
/// selected words are merged before snapping so consecutive fillers do not snap an internal edge.
pub fn delete_fillers(doc: &DocState, indices: &[usize], crossfades: Crossfades, label: &str) -> Result<Edit, EditError> {
    delete_fillers_and_ranges(doc, indices, &[], crossfades, label)
}

/// [`delete_fillers`] with extra frame `ranges` cut in the same one edit (the finder's pause rows,
/// L4.5): words and ranges that touch or overlap are merged before the quiet-edge snapping.
pub fn delete_fillers_and_ranges(
    doc: &DocState,
    indices: &[usize],
    ranges: &[Range<u64>],
    crossfades: Crossfades,
    label: &str,
) -> Result<Edit, EditError> {
    let Some(transcript) = doc.transcript() else {
        return Ok(Edit::noop(doc, label));
    };
    let mut all: Vec<Range<u64>> = indices
        .iter()
        .filter_map(|&i| transcript.words.get(i))
        .map(|w| w.start..w.end)
        .chain(ranges.iter().cloned())
        .filter(|r| r.start < r.end)
        .collect();
    all.sort_unstable_by_key(|r| (r.start, r.end));
    let mut merged: Vec<Range<u64>> = Vec::with_capacity(all.len());
    for r in all {
        if let Some(prev) = merged.last_mut()
            && r.start <= prev.end
        {
            prev.end = prev.end.max(r.end);
        } else {
            merged.push(r);
        }
    }
    delete_ranges_quiet(doc, &merged, &Reach::at_rate(doc.sample_rate()), crossfades, label)
}

/// The largest sidecar [`load_beside`] reads: 64 MiB, hundreds of hours of words.
pub const MAX_SIDECAR_BYTES: u64 = 64 << 20;

/// The sidecar of `audio`: the same folder, its file name with `.transcript.json` added
/// (`episode.wav` gives `episode.wav.transcript.json`).
pub fn sidecar_path(audio: &Path) -> PathBuf {
    let mut name = audio.file_name().map(OsString::from).unwrap_or_default();
    name.push(".transcript.json");
    audio.with_file_name(name)
}

/// Write `transcript` as the sidecar of `audio`, atomically (a temporary file renamed over the
/// old one, [`crate::save::write_file_atomic`]). A transcript [`Transcript::check`] refuses is
/// not written.
pub fn save_beside(audio: &Path, transcript: &Transcript) -> io::Result<()> {
    transcript.check()?;
    crate::save::write_file_atomic(&sidecar_path(audio), transcript.to_json().as_bytes(), false)
}

/// Read the sidecar of `audio`. `Ok(None)` when there is none; an error when it exists but
/// cannot be read, is larger than [`MAX_SIDECAR_BYTES`], or is not a valid transcript.
pub fn load_beside(audio: &Path) -> io::Result<Option<Transcript>> {
    let path = sidecar_path(audio);
    let file = match std::fs::File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut text = String::new();
    file.take(MAX_SIDECAR_BYTES + 1).read_to_string(&mut text)?;
    if text.len() as u64 > MAX_SIDECAR_BYTES {
        return Err(bad(format!("{} is larger than {MAX_SIDECAR_BYTES} bytes", path.display())));
    }
    Transcript::from_json(&text).map(Some)
}

fn u32_field(obj: &Map<String, Value>, key: &str) -> io::Result<u32> {
    let n = obj.get(key).and_then(Value::as_u64).ok_or_else(|| bad(format!("no whole-number {key}")))?;
    u32::try_from(n).map_err(|_| bad(format!("{key} {n} is too large")))
}
