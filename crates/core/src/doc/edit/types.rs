use std::fmt;
use std::io;
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

use soundcraft_audio_io::SampleFormat;

use crate::doc::{Channel, DocError, DocState, Piece, SourceFormat};
use crate::markers::Shift;
use crate::store::{BLOCK_FRAMES, Store};

/// History labels.
pub const DELETE: &str = "Delete";
/// A Delete with only some channels active: a silence in those channels (Audition's label).
pub const DELETE_AUDIO: &str = "Delete Audio";
pub const CUT: &str = "Cut";
pub const PASTE: &str = "Paste";
/// The step Insert > Audio from File makes (Audition's wording was not seen; our choice).
pub const INSERT_FILE: &str = "Insert Audio from File";
/// Edit › Mix Paste (every mode).
pub const MIX_PASTE: &str = "Mix Paste";
pub const SILENCE: &str = "Silence";
pub const INSERT_SILENCE: &str = "Insert Silence";
pub const CROP: &str = "Crop";
/// Cut, Paste and Crop with only some channels active (Audition's labels).
pub const CUT_AUDIO: &str = "Cut Audio";
pub const PASTE_AUDIO: &str = "Paste Audio";
pub const CROP_AUDIO: &str = "Crop Audio";

/// Which channels an edit acts on: bit `n` of `low` is channel `n` for `n` below 64, and `high`
/// says whether every channel from 64 up is in the mask.
///
/// [`ALL`](ChannelMask::ALL) means every channel, whatever the document's count. Channels 64 and up
/// are all in or all out together, so a 65-channel document with channel 1 off is `low` without
/// bit 0 and `high` set. Channels past 63 cannot be switched one at a time: [`only`](ChannelMask::only),
/// [`with`](ChannelMask::with) and [`without`](ChannelMask::without) ignore them, so `ALL.without(70)`
/// stays `ALL`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChannelMask {
    low: u64,
    high: bool,
}

impl ChannelMask {
    /// Every channel, whatever the count.
    pub const ALL: ChannelMask = ChannelMask { low: u64::MAX, high: true };
    pub const NONE: ChannelMask = ChannelMask { low: 0, high: false };

    /// Only channel `ch`; channels past 63 are not addressable and give [`NONE`](ChannelMask::NONE).
    pub fn only(ch: usize) -> ChannelMask {
        ChannelMask { low: if ch < 64 { 1 << ch } else { 0 }, high: false }
    }

    /// The mask of channels 0-63 given as bits. `u64::MAX` is [`ALL`](ChannelMask::ALL).
    pub fn from_bits(bits: u64) -> ChannelMask {
        ChannelMask { low: bits, high: bits == u64::MAX }
    }

    /// Bits of channels 0-63 (bit `n` is channel `n`). `ALL` gives `u64::MAX`; this does not show
    /// whether channels 64 and up are in.
    pub fn bits(self) -> u64 {
        self.low
    }

    /// This mask plus channel `ch`. `ALL` stays `ALL`, and channels past 63 are ignored.
    pub fn with(self, ch: usize) -> ChannelMask {
        if ch < 64 { ChannelMask { low: self.low | (1 << ch), high: self.high } } else { self }
    }

    /// This mask without channel `ch`. On `ALL` it clears channel `ch` and keeps the rest, channels
    /// 64 and up included. Channels past 63 cannot be removed one at a time, so `ALL.without(70)`
    /// is `ALL`.
    pub fn without(self, ch: usize) -> ChannelMask {
        if ch < 64 { ChannelMask { low: self.low & !(1 << ch), high: self.high } } else { self }
    }

    /// Whether `ch` is in the mask. [`ALL`](ChannelMask::ALL) contains every channel, whatever its
    /// number.
    pub fn contains(self, ch: usize) -> bool {
        if ch < 64 { self.low & (1 << ch) != 0 } else { self.high }
    }

    /// The channels of a `channels`-channel document in this mask, in order. `ALL` gives `0..channels`.
    pub fn active(self, channels: usize) -> Vec<usize> {
        (0..channels).filter(|&c| self.contains(c)).collect()
    }

    /// Every channel of a `channels`-channel document is in the mask. `ALL` covers every count.
    pub fn covers_all(self, channels: usize) -> bool {
        (0..channels).all(|c| self.contains(c))
    }

    /// This mask limited to a `channels`-channel document (no bits past its last channel). `ALL`
    /// stays `ALL` from 64 channels up; below that it becomes the mask of every channel up to the
    /// document's last, which means the same for that document.
    pub fn within(self, channels: usize) -> ChannelMask {
        if channels >= 64 {
            return self;
        }
        ChannelMask { low: self.low & ((1u64 << channels) - 1), high: false }
    }
}

impl fmt::Debug for ChannelMask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ChannelMask({:#b}, high: {})", self.low, self.high)
    }
}

/// Edit crossfade lengths (Audition's Preferences > Data). 0 turns one off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crossfades {
    /// Where Delete or Cut closes a gap ("Smooth delete/cut boundaries with crossfades of 2 ms").
    pub cut_join: Duration,
    /// Every other boundary an edit makes ("Smooth all edit boundaries by crossfading 5 ms").
    pub edge: Duration,
}

impl Crossfades {
    /// No crossfades: every splice is exact.
    pub const NONE: Crossfades = Crossfades { cut_join: Duration::ZERO, edge: Duration::ZERO };

    /// A duration in frames at `sample_rate`, to the nearest frame.
    pub fn frames(d: Duration, sample_rate: u32) -> u64 {
        (d.as_secs_f64() * f64::from(sample_rate)).round() as u64
    }
}

impl Default for Crossfades {
    fn default() -> Self {
        Crossfades { cut_join: Duration::from_millis(2), edge: Duration::from_millis(5) }
    }
}

/// The two gains of a crossfade `n` frames long at frame `i`: `(outgoing, incoming)`. A raised
/// cosine whose gains sum to 1, so audio that is the same on both sides passes unchanged.
pub fn crossfade_gain(i: u64, n: u64) -> (f64, f64) {
    let t = (i as f64 + 0.5) / n as f64;
    let incoming = 0.5 - 0.5 * (std::f64::consts::PI * t).cos();
    (1.0 - incoming, incoming)
}

/// What an edit changed, for the views (task 05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Nothing (an empty range, an empty clip).
    None,
    /// The length is the same; only `range` of `channels` changed.
    SameLength { range: Range<u64>, channels: ChannelMask },
    /// Everything from `frame` on may have moved.
    LengthFrom { frame: u64 },
}

/// The result of an edit.
#[derive(Debug, Clone)]
pub struct Edit {
    pub state: DocState,
    pub label: String,
    pub change: Change,
    /// The audio-position shifts the edit applied, in order (a compound edit stores each of its
    /// cuts). Empty for an edit that does not move time.
    pub shifts: Vec<Shift>,
}

impl Edit {
    /// Nothing changed: the state is the one the edit started from.
    pub fn is_noop(&self) -> bool {
        self.change == Change::None
    }

    pub(crate) fn noop(doc: &DocState, label: &str) -> Edit {
        Edit { state: doc.clone(), label: label.to_string(), change: Change::None, shifts: Vec::new() }
    }
}

/// Why an edit could not be made. The document is unchanged.
#[derive(Debug)]
pub enum EditError {
    /// The range runs past the end (or starts after it ends).
    OutOfRange {
        range: Range<u64>,
        len: u64,
    },
    /// A clip at another sample rate (Audition converts; WavCraft refuses for now).
    SampleRate {
        clip: u32,
        doc: u32,
    },
    /// A clip whose channels don't map onto the document's (equal counts, mono into any, or any
    /// into mono are the cases that do).
    Channels {
        clip: usize,
        doc: usize,
    },
    /// The cancel flag was set. Blocks already written die with the pieces that held them.
    Cancelled,
    /// A conversion that can't be made (a setting out of range, a channel layout with no mapping).
    Unsupported(String),
    Io(io::Error),
    Doc(DocError),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::OutOfRange { range, len } => write!(f, "frames {}..{} are outside a document of {len} frames", range.start, range.end),
            EditError::SampleRate { clip, doc } => {
                write!(f, "the clipboard is at {clip} Hz and the document at {doc} Hz; converting sample rates is not supported yet")
            }
            EditError::Channels { clip, doc } => write!(f, "a {clip}-channel clip can't be pasted into a {doc}-channel document"),
            EditError::Cancelled => write!(f, "cancelled"),
            EditError::Unsupported(why) => write!(f, "{why}"),
            EditError::Io(e) => write!(f, "{e}"),
            EditError::Doc(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<io::Error> for EditError {
    fn from(e: io::Error) -> Self {
        EditError::Io(e)
    }
}

impl From<DocError> for EditError {
    fn from(e: DocError) -> Self {
        EditError::Doc(e)
    }
}

/// Audio copied out of a document: pieces per channel (sharing the document's blocks, no sample
/// copy) and the sample rate.
#[derive(Debug, Clone)]
pub struct Clip {
    pub(super) store: Store,
    pub(super) channels: Vec<Arc<Channel>>,
    pub(super) sample_rate: u32,
    /// The sample type of the document it was copied from (a new document made from the clip
    /// saves in it).
    pub(super) sample_format: SampleFormat,
}

impl Clip {
    pub fn sample_format(&self) -> SampleFormat {
        self.sample_format
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn channel(&self, ch: usize) -> Option<&Arc<Channel>> {
        self.channels.get(ch)
    }

    pub fn len_frames(&self) -> u64 {
        self.channels.first().map_or(0, |c| c.len())
    }

    /// A clip of new audio (one `Vec` per channel, all one length), written into `store` in
    /// blocks (f127: length-changing processes build their result this way).
    pub fn from_samples(store: &Store, sample_rate: u32, samples: &[Vec<f32>]) -> io::Result<Clip> {
        let mut channels = Vec::with_capacity(samples.len());
        for s in samples {
            let mut ch = Channel::new();
            for part in s.chunks(BLOCK_FRAMES) {
                if let Some(p) = Piece::whole(store.append(part)?) {
                    ch.push_merged(p);
                }
            }
            channels.push(Arc::new(ch));
        }
        Ok(Clip { store: store.clone(), channels, sample_rate, sample_format: SampleFormat::Float32 })
    }

    /// The clip as a document state sharing its blocks (no sample copy), for writing it out.
    pub fn to_doc(&self) -> Result<DocState, DocError> {
        let source = Arc::new(SourceFormat::synthetic(self.sample_rate, self.channels.len() as u16));
        DocState::from_shared(self.store.clone(), self.channels.clone(), self.sample_rate, source)
    }

    /// All of `doc` as a clip (shares its blocks; no sample copy).
    pub fn of_document(doc: &DocState) -> Clip {
        Clip {
            store: doc.store().clone(),
            channels: doc.channels().to_vec(),
            sample_rate: doc.sample_rate(),
            sample_format: doc.source().sample_format,
        }
    }

    /// Copy frames of channel `ch` from `start` into `out`, as [`DocState::read`].
    pub fn read(&self, ch: usize, start: u64, out: &mut [f32]) -> io::Result<usize> {
        let channel = self.channels.get(ch).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, format!("no channel {ch}")))?;
        channel.read(&self.store, start, out)
    }
}

/// Where a paste goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteAt {
    /// Insert at this frame; the rest moves later.
    Insert(u64),
    /// Replace this range.
    Replace(Range<u64>),
}

#[cfg(test)]
mod tests {
    use super::ChannelMask;

    #[test]
    fn all_covers_every_channel_past_sixty_four() {
        for n in [65, 100] {
            assert!(ChannelMask::ALL.contains(64), "{n} channels");
            assert!(ChannelMask::ALL.contains(n - 1), "{n} channels");
            assert!(ChannelMask::ALL.covers_all(n), "{n} channels");
            assert_eq!(ChannelMask::ALL.active(n), (0..n).collect::<Vec<_>>(), "{n} channels");
            assert_eq!(ChannelMask::ALL.within(n), ChannelMask::ALL, "{n} channels");
        }
        assert!(ChannelMask::ALL.contains(0));
        assert_eq!(ChannelMask::ALL.within(3).active(3), (0..3).collect::<Vec<_>>());
    }

    #[test]
    fn without_on_all_cannot_drop_a_channel_past_sixty_three() {
        assert_eq!(ChannelMask::ALL.without(70), ChannelMask::ALL);
        assert!(ChannelMask::ALL.without(70).contains(64));
        assert!(!ChannelMask::ALL.without(0).contains(0));
        assert!(ChannelMask::ALL.without(0).contains(1));
        assert!(ChannelMask::ALL.without(0).contains(64), "channels past 63 stay when one below 64 is removed");
        assert_eq!(ChannelMask::ALL.without(0).without(0), ChannelMask::ALL.without(0));
    }
}
