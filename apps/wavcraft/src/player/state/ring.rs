//! Read-ahead ring buffer constants and worker commands.

use wavcraft_core::DocState;

/// Frames the read-ahead ring holds (a power of two).
pub(in crate::player) const RING_FRAMES: usize = 1 << 17;
/// Channels the ring buffers.
pub(in crate::player) const RING_CHANNELS: usize = 8;
/// Frames read from the store at a time.
pub(in crate::player) const FILL_CHUNK: usize = 8192;
/// Frames that must be in the ring before a play starts sounding.
pub(in crate::player) const PRIME_FRAMES: u64 = 16_384;
/// Frames of the ring kept clear behind the play position, so a write never touches one the
/// callback is still reading (the sinc kernel looks that far back; a resampler wider than this
/// is not used, see [`super::rebuild_resampler`]).
pub(in crate::player) const RING_MARGIN: u64 = 1024;

/// What the read-ahead thread is sent.
pub(in crate::player) enum Command {
    /// The device rate or the conversion quality changed: rebuild the resampler.
    Rebuild,
    /// The document to play (`None`: nothing).
    Document(Option<DocState>),
    /// Prime the ring for the play begun as `generation` (its plan is in the play state).
    Play { generation: u64 },
}
