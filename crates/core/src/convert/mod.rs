//! Convert Sample Type and Interpret Sample Rate (roadmap A136, A160-A162, A164).
//!
//! [`convert`] changes a document's sample rate, channel count and the bit depth a save will
//! use, as **one** [`Edit`] (one History step, so one Undo). It reads the source through
//! [`DocState::read`] a block at a time and writes the result through the store a block at a time:
//! the audio is never held whole in memory, and the source blocks stay where they are for Undo.
//!
//! - **Rate:** a windowed-sinc resampler of our own (Kaiser window, coefficients tabulated at
//!   `phases` fractional offsets and interpolated linearly between two neighbouring phases, each
//!   row normalised to a gain of 1 at DC), streamed: it keeps only the last few thousand input
//!   frames. [`Quality`] picks the number of sinc lobes, the window and how close to the lower
//!   Nyquist frequency the low-pass sits. Going down it low-passes below the new Nyquist
//!   frequency first (no aliasing); going up it low-passes at the old one (no images). The kernel
//!   is centred, so the output is not delayed; the ends see silence beyond the file. The output
//!   has `round(frames × new / old)` frames.
//! - **Channels:** 1 to many duplicates (the copies share the same blocks on disk), many to 1 mixes
//!   with a percentage per source channel (default: equal shares, 50 % each for stereo), any other
//!   change of count is refused. A mix is plain addition in `f32`, so 100 % + 100 % can exceed
//!   full scale: nothing clips until a save does (float headroom is its own row).
//! - **Bit depth:** a label, not a rewrite. It sets the sample format of the new state's
//!   [`SourceFormat`], which [`SampleType::for_source`] reads at save time. The dither settings ride
//!   along the same way (`SourceFormat::dither`, see [`crate::dither`]); off unless asked for. 32-bit integer is saved as 32-bit float (samples are held as `f32`), so the choices are
//!   16-bit, 24-bit and 32-bit float.
//! - **Interpret Sample Rate** ([`interpret_rate`]) only relabels the rate: no sample changes, so
//!   the audio plays faster or slower and is longer or shorter in time.
//! - **Per-document state** (markers, ...) is carried through both ([`DocState::with_parts`], not a
//!   rebuild from shared parts). Convert rescales frame positions by `new / old`
//!   ([`DocState::rescale_positions`]) so they keep their place in time; Interpret keeps them on
//!   the same frames, because the audio itself is what changes in time.
//!
//! Presets ([`Preset`], [`builtin_presets`], [`PresetFile`]) are named settings: a few built in
//! and any number the user saves, kept in `convert-presets.txt` beside `settings.txt`.
//!
//! [`Edit`]: crate::doc::edit::Edit
//! [`DocState::read`]: crate::doc::DocState::read
//! [`DocState::with_parts`]: crate::doc::DocState::with_parts
//! [`DocState::rescale_positions`]: crate::doc::DocState::rescale_positions
//! [`SourceFormat`]: crate::doc::SourceFormat
//! [`SampleType::for_source`]: crate::save::SampleType::for_source

mod engine;
mod presets;
mod resampler;
mod settings;

/// History label of [`convert`].
pub const CONVERT: &str = "Convert Sample Type";
/// History label of [`interpret_rate`].
pub const INTERPRET: &str = "Interpret Sample Rate";

pub use engine::{convert, estimate_bytes, interpret_rate};
pub use presets::{Preset, PresetFile, builtin_presets};
pub use settings::{ConvertSettings, Quality};

#[cfg(test)]
mod carry_tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::doc::{Channel, DocState, Piece, SourceFormat};
    use crate::save::SampleType;
    use crate::store::{Store, StoreOptions};

    fn doc(name: &str, rate: u32, frames: usize) -> DocState {
        let dir = std::env::temp_dir().join(format!("wavcraft-carry-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let s = Store::create_with(&dir, StoreOptions::default()).unwrap();
        let data = vec![0.25f32; frames];
        let ch = Channel::from_pieces([Piece::whole(s.append(&data).unwrap()).unwrap()]);
        DocState::new(s, vec![ch], rate, SourceFormat::synthetic(rate, 1)).unwrap()
    }

    #[test]
    fn convert_carries_per_document_state_and_rescales_it_with_the_rate() {
        let mut d = doc("rescale", 48_000, 4800);
        d.set_standin(vec![0, 2400, 4800]);
        let settings = ConvertSettings { rate: Some(24_000), ..ConvertSettings::default() };
        let e = convert(&d, &settings, &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(e.state.sample_rate(), 24_000);
        assert_eq!(e.state.len_frames(), 2400);
        assert_eq!(e.state.standin(), &[0, 1200, 2400], "kept, and moved with the rate");
    }

    #[test]
    fn convert_without_a_rate_change_keeps_state_untouched() {
        let mut d = doc("bits", 48_000, 4800);
        d.set_standin(vec![7, 99]);
        let settings = ConvertSettings { bits: Some(SampleType::Int16), ..ConvertSettings::default() };
        let e = convert(&d, &settings, &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(e.state.standin(), &[7, 99]);
    }

    #[test]
    fn interpret_carries_state_and_keeps_frame_positions() {
        let mut d = doc("interpret", 48_000, 4800);
        d.set_standin(vec![10, 4000]);
        let e = interpret_rate(&d, 24_000).unwrap();
        assert_eq!(e.state.sample_rate(), 24_000);
        assert_eq!(e.state.standin(), &[10, 4000], "same frames: they move in time with the audio");
    }

    #[test]
    fn parse_rejects_non_finite_mix_percentages() {
        assert!(ConvertSettings::parse("mix=NaN,50").is_err());
        assert!(ConvertSettings::parse("mix=50,inf").is_err());
        assert!(ConvertSettings::parse("mix=-inf,50").is_err());
        assert!(ConvertSettings::parse("mix=50,50").is_ok());
    }
}
