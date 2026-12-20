//! Live/rack streaming seam (`EffectStream`, `open_stream`, `can_stream`, `NO_STREAM`).

use super::{Effect, validate};

/// An effect running block by block over a live or streamed signal (f31): it keeps whatever
/// state it needs per channel (filter memory, delay lines), so successive blocks join up. Built
/// by [`open_stream`] with all its memory allocated, so [`EffectStream::process_block`] can run
/// on an audio thread.
pub trait EffectStream: Send {
    /// Process one block: `input` and `output` hold one slice per channel, all the same length.
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]);
    /// Clear the state a play leaves behind (delay lines, filter memory, envelopes, counters), as
    /// a freshly made stream has it. Allocation-free, so it is safe on the audio thread.
    fn reset(&mut self);
}

/// The stream of an effect that keeps no state between blocks: each block goes through
/// [`Effect::process`]. Only an effect that can stream and has no [`Effect::stream`] of its own
/// reaches it (see [`can_stream`]): Invert, Gain and Channel Mixer. Its `process` must succeed for
/// every block, or the copy below would pass audio through silently.
struct Stateless {
    effect: &'static dyn Effect,
    params: Vec<f64>,
    frame: u64,
}

impl EffectStream for Stateless {
    fn process_block(&mut self, input: &[&[f32]], output: &mut [&mut [f32]]) {
        if self.effect.process(&self.params, self.frame, input, output).is_err() {
            for (i, o) in input.iter().zip(output.iter_mut()) {
                o.copy_from_slice(i);
            }
        }
        self.frame += input.first().map_or(0, |c| c.len() as u64);
    }

    fn reset(&mut self) {
        self.frame = 0;
    }
}

/// Open `effect` for streaming over `channels` channels at `rate` Hz with these settings
/// (checked first). An effect with its own state supplies it through [`Effect::stream`]; the
/// stateless ones run block by block through [`Effect::process`]. An effect that cannot stream
/// (see [`NO_STREAM`]) gives an error, since block by block it could not match
/// [`apply`](super::apply).
pub fn open_stream(effect: &'static dyn Effect, params: &[f64], channels: usize, rate: u32) -> Result<Box<dyn EffectStream>, String> {
    validate(effect, params)?;
    if !can_stream(effect) {
        return Err(format!("{} cannot run in the Effects Rack", effect.name()));
    }
    Ok(match effect.stream(params, channels, rate)? {
        Some(stream) => stream,
        None => Box::new(Stateless { effect, params: params.to_vec(), frame: 0 }),
    })
}

/// Effects that cannot run block by block in the Effects Rack: each needs a measurement of the
/// whole range, the sample rate or a [`Run`](super::Run) from [`Effect::begin`], so a
/// block-by-block stream cannot give the offline result.
pub const NO_STREAM: &[&str] = &[
    "dc_offset",
    "normalize",
    "fade_in",
    "fade_out",
    "noise_reduction",
    "graphic_eq",
    "speech_leveler",
    "reverb",
    "plate",
    "pitch_shift",
    "saturator",
    "fft_filter",
    "time_shift",
    "dehummer",
    "dereverb",
    "phase_correction",
];

/// Whether `effect` can run in the Effects Rack: it is not in [`NO_STREAM`].
pub fn can_stream(effect: &dyn Effect) -> bool {
    !NO_STREAM.contains(&effect.id())
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::super::{Invert, find};
    use super::*;

    #[test]
    fn can_stream_matches_the_list() {
        assert!(can_stream(&Invert));
        assert!(!can_stream(find("normalize").unwrap()));
        for id in NO_STREAM {
            assert!(find(id).is_some(), "{id} is not an effect");
        }
    }

    /// Writes the document frame into every sample, so the stream's frame counter shows.
    struct Frames;

    impl Effect for Frames {
        fn id(&self) -> &'static str {
            "test_frames"
        }
        fn name(&self) -> &'static str {
            "Test Frames"
        }
        fn process(&self, _: &[f64], first_frame: u64, _: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
            for o in output {
                for (i, b) in o.iter_mut().enumerate() {
                    *b = (first_frame + i as u64) as f32;
                }
            }
            Ok(())
        }
    }

    #[test]
    fn a_stateless_stream_counts_its_frames_from_zero_again_after_reset() {
        static FRAMES: Frames = Frames;
        let mut stream = open_stream(&FRAMES, &[], 1, 48_000).unwrap();
        let input = [0.0f32; 4];
        let mut out = [0.0f32; 4];
        stream.process_block(&[&input], &mut [&mut out]);
        assert_eq!(out, [0.0, 1.0, 2.0, 3.0]);
        stream.process_block(&[&input], &mut [&mut out]);
        assert_eq!(out, [4.0, 5.0, 6.0, 7.0]);
        stream.reset();
        stream.process_block(&[&input], &mut [&mut out]);
        assert_eq!(out, [0.0, 1.0, 2.0, 3.0], "reset starts the frame count over");
    }
}
