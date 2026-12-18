//! Offline loudness measurement (f26, roadmap B125): integrated loudness (ITU-R BS.1770 with its
//! two gates), loudness range (EBU Tech 3342), true peak (4x oversampled) and sample peak, over
//! a range of a document, read in chunks through [`DocState::read_frames`](crate::doc::DocState::read_frames)
//! so a long file is never held in memory.
//!
//! The K-weighting, the 400 ms blocks every 100 ms, the gating and the true-peak interpolator are
//! soundcraft-dsp's [`LoudnessMeter`](soundcraft_dsp::meter::LoudnessMeter). The loudness range is
//! added here from the meter's short-term (3 s) readings, taken every 100 ms once 3 s have been
//! measured.
//!
//! **What the standard says a tone reads.** Loudness is -0.691 + 10 log10 of the K-weighted mean
//! square summed over the channels. K-weighting is built to have about +0.69 dB of gain at 1 kHz,
//! which cancels the -0.691 offset, so a sine of peak amplitude A in one channel reads
//! 10 log10(A^2 / 2) = (peak dBFS) - 3.01 LUFS, and the same sine in both channels of a stereo
//! file (weights 1 + 1) reads 3.01 more: exactly its peak level in dBFS. A 1 kHz stereo sine at
//! -20 dBFS peak therefore reads -20 LUFS.

mod match_volume;
mod measure;
mod types;

pub use self::match_volume::{MATCH_VOLUME_LABEL, MatchVolume, MatchVolumeError, match_gain_db, match_volume};
pub(crate) use self::measure::BlockMeter;
pub use self::measure::measure;
pub use self::types::{Loudness, range_of};
