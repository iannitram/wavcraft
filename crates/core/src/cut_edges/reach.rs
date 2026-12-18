use std::ops::Range;

/// How far an edge may move to find a quieter moment: long enough to span the move from a
/// voiced sound to silence at a word edge, short enough not to reach into the next syllable.
pub const ENERGY_REACH_MS: u32 = 20;
/// How far from the quiet moment the zero crossing may be: less than one voice period.
pub const ZERO_REACH_MS: u32 = 5;
/// Length of the loudness measure: about one voice period, long enough to ignore a single
/// sample of noise.
pub const ENERGY_FRAME_MS: u32 = 2;

/// The three reaches in frames at one sample rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// Frames either side of the edge searched for the quietest measure.
    pub energy: u64,
    /// Frames either side of the quietest point searched for a zero crossing.
    pub zero: u64,
    /// Half the loudness measure's length (the measure is `2 * half` frames).
    pub half: u64,
}

impl Reach {
    /// Zero reach: keeps every cut edge exact without searching or reading audio.
    pub const fn zero() -> Reach {
        Reach { energy: 0, zero: 0, half: 0 }
    }

    /// The default reaches ([`ENERGY_REACH_MS`], [`ZERO_REACH_MS`], [`ENERGY_FRAME_MS`]) at
    /// `rate`; each at least one frame, the measure at least 4 frames.
    pub fn at_rate(rate: u32) -> Reach {
        let frames = |ms: u32| (u64::from(rate) * u64::from(ms) / 1000).max(1);
        Reach { energy: frames(ENERGY_REACH_MS), zero: frames(ZERO_REACH_MS), half: (frames(ENERGY_FRAME_MS) / 2).max(2) }
    }

    /// Frames either side of an edge that [`super::quiet_edge`] may look at.
    pub(super) fn span(&self) -> u64 {
        self.energy + self.half + self.zero + 1
    }
}

/// The frames to read (all enabled channels summed to one) for the edge at `edge` in a file of
/// `len` frames.
pub fn window(edge: u64, reach: &Reach, len: u64) -> Range<u64> {
    let edge = edge.min(len);
    edge.saturating_sub(reach.span())..edge.saturating_add(reach.span()).min(len)
}
