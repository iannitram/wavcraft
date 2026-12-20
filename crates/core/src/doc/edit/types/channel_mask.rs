use std::fmt;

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
