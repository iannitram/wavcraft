//! How far the media of a clip may be upsampled.

use crate::multitrack::{MtError, err};

/// The most times a clip's sample rate may be multiplied to reach the session's: 768 kHz from
/// 4 kHz. Past this a file of a few kilobytes resamples to the largest clip there is.
const MAX_UPSAMPLE_RATIO: u64 = 192;

/// Refuse audio at `from` Hz that would have to be upsampled too far to reach `to` Hz.
pub(super) fn check_upsampling(from: u32, to: u32) -> Result<(), MtError> {
    if u64::from(to) <= u64::from(from) * MAX_UPSAMPLE_RATIO {
        return Ok(());
    }
    err(format!("audio at {from} Hz is too slow for a {to} Hz session: a clip is upsampled at most {MAX_UPSAMPLE_RATIO} times"))
}
