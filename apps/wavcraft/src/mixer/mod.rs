//! The Mixer panel (roadmap C152): a channel strip per track and a master strip, built on
//! SoundCraft's crates. The strip state is `soundcraft_model::Mixer` (fader in dB, pan, mute,
//! solo), the fader taper is the model's `fader_pos_to_db` / `fader_db_to_pos`, the pan law is
//! `soundcraft_dsp::pan` and the meters are the mix engine's `StripMeter`s.
//!
//! The panel owns no session: every call is given the multitrack session's `Session` (f113), one
//! strip per audio track plus the master, so a fader, pan, mute or solo writes the session model
//! itself and a track added or removed there shows up here on the next frame.

mod model;
mod strip;
#[cfg(test)]
mod tests;
mod ui;

pub use model::MixerModel;
