//! Multitrack recording (f120, roadmap C037, C038, C043): arm a track and choose its input
//! channel, record while the other tracks play (overdub), and place each take as a clip at the
//! record start. Takes on a range that already holds clips are numbered and stacked: each new
//! take goes on a new playlist (SoundCraft's own device for passes, `soundcraft_engine::io`'s
//! `add_recording`), made the active one, so the newest sits on top and the older takes stay
//! on their playlists.
//!
//! Arming reuses SoundCraft's: `mixer.record_arm` plus `mixer.input` as `Route::Hardware("In 3")`
//! (stereo tracks "In 3-4", a 5.1 track "In 3-8": first to last input), the form `plan_takes` in
//! the engine reads.
//!
//! Never lose a take: a take is written straight to its own file as it arrives, and the WAV
//! header's sizes are rewritten and synced every [`PATCH_EVERY`] seconds of audio, so a killed
//! process leaves a file that opens with everything up to the last patch. Takes are 32-bit float.
//!
//! Input: `WAVCRAFT_FAKE_INPUT=1` is a synthetic, clock-paced input (channel `c` is a sine at
//! `220 * (c + 1)` Hz, amplitude 0.25) so no device is opened and no microphone is asked for.
//! Capture from a real device is not built yet (see the PR).

mod punch;
mod recorder;
mod takes;
#[cfg(test)]
mod tests;

pub use punch::{DEFAULT_PREROLL_S, Punch, clip_in_punch};
pub use recorder::{FAKE_BLOCK, FAKE_CHANNELS, PATCH_EVERY, Recorder, StopReport, TakeWriter, Written, fake_input, fake_samples, readable_frames};
pub use takes::{TakeInfo, TakePlan, first_input, input_label};
#[cfg(test)]
pub(crate) use tests::wait_until;

use crate::multitrack::MtError;

fn err<T>(s: impl Into<String>) -> Result<T, MtError> {
    Err(MtError(s.into()))
}
