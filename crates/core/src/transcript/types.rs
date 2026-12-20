//! Core transcript types, invariants, and error helper.

use std::io;
use std::ops::Range;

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

/// Build an `InvalidData` error prefixed with `transcript:`.
pub(super) fn bad(what: impl Into<String>) -> io::Error {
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
}
