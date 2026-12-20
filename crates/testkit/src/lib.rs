//! WavCraft's test kit: synthetic audio files that are the same, byte for byte, every time they
//! are written with the same seed.
//!
//! [`write_kit`] writes every file of the kit into a folder (keep it outside the repo: audio is
//! never committed). The 3-hour file is written only when asked for ([`KitOptions::long`]), and the
//! speech-plus-noise mixes only when a clean speech file and a noise file are given.
//!
//! Every WAV here goes through this crate's own streaming writer ([`WavWriter`]), so even the
//! 2 GB file is written a second at a time. The AIFF and FLAC copies of the tone go through
//! `soundcraft-audio-io`'s encoder, which quantises exactly as its decoder reads, so they hold the
//! same samples as the WAV.
//!
//! Sines come from the platform's `f64::sin`: the bytes are the same run after run on one
//! machine, and should be across machines, but that is not promised.

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod edits;
mod generators;
mod kit;
mod nr;
mod rack_bench;
mod rng;
mod wav;

pub use edits::{RandomEdit, content_hash, random_edit};
pub use generators::{TONE_LIST, click_positions, huge_counter, ramp_value, rms_dbfs};
pub use kit::{
    CLICKS, CLICKS_TXT, Expect, HUGE, HUGE_FRAMES, KitOptions, LONG, LR, PINK, RAMP, SPEECH_CLEAN, SPEECH_SNR10, SPEECH_SNR20, SPEECH_TXT, TONE,
    TONE_AIFF, TONE_FLAC, TONES, TONES_TXT, expected, write_kit,
};
pub use nr::{NrMeasure, NrSettings, nr_measure, nr_time};
pub use rack_bench::{RACK_BENCH_HOUR, RACK_BENCH_RATE, rack_bench_config, rack_bench_line, rack_bench_seconds};
pub use rng::{DEFAULT_SEED, Rng};
pub use wav::{Encoding, WavWriter, quantize};
