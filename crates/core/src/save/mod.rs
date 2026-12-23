//! Save (task 06): WAV, AIFF, FLAC, Ogg Vorbis (f93) and MP3 (A3.4, through [`save_mp3`]), and Sony Wave64, Apple CAF and Sun/NeXT AU (f91). The document is streamed out 64 K frames at a time with
//! [`DocState::read`], never flattened, so a three-hour file saves on an 8 GB machine. Integer
//! samples are `round(x · 2^(bits−1))`, clamped (dither and noise shaping, [`crate::dither`], only
//! when the document's `SourceFormat::dither` asks for them, A163): the exact inverse of how they
//! are read, so untouched audio saves bit for bit. Above 4 GiB a WAV is RF64; AIFF (32-bit sizes)
//! is refused there.
//!
//! **A save never damages the target:** it writes a temporary file in the same folder, syncs it,
//! and renames it over the target only when it is complete. Any failure removes that temporary
//! file and leaves the target as it was.
//!
//! **The temporary file is the save's own** (Codex review CX-W2/W6, 2026-10-19): a new name each
//! time, `.<name>.wavcraft-tmp-<16 random hex>`, made with exclusive create (never an existing
//! file, never through a link), locked and kept open while it is written, and removed only by
//! the save that made it. One left by a save that was killed (unlocked, untouched for a minute)
//! is removed by the next save of the same file; one whose save is still running stays.
//!
//! **WAV keeps the source's chunks** (Roadmap A272, A265, A256): only a whole-document WAV save
//! copies the source's chunks through and records where they landed.
//!
//! **FLAC and AIFF keep the source's tags** when the format stays the same: a FLAC its Vorbis
//! comments and pictures, an AIFF its text chunks, ID3 tag and XMP packet (`tags`). Blocks that
//! describe the old audio (seek table, cue sheet, instrument) are left out. Ogg Vorbis and MP3
//! are written from the samples alone (they are lossy: the sample type is ignored there).

#[cfg(unix)]
mod access;
#[cfg(unix)]
mod acl;
mod api;
mod chunks;
mod estimate;
mod flac;
mod formats;
mod headers;
mod mp3;
mod pcm;
mod private_dir;
mod tags;
mod target;
mod temp;
mod vorbis;
mod writer;

// FLAC is written through `craft_audio::flac` (pinned upstream); the FLAC submodule reaches the config type through here.
use craft_audio::flac::EncoderConfig as FlacEncoderConfig;

use self::api::{Hooks, no_hooks};
use self::flac::{check_flac_params, flac_config};
use self::pcm::{cancelled, invalid, stream_samples};

pub use self::api::{
    save, save_aiff_kind, save_as, save_dither_for, save_dithered, save_format_with, save_mp3, save_slice, save_vorbis, save_wav,
    save_wav_transformed, save_wav_with, write_file,
};
#[doc(hidden)]
pub use self::api::{save_failing_after, save_wav_failing_after, save_wav_rf64_over, write_failing_after};
pub use self::estimate::{SizeEstimate, estimate_mp3_size, estimate_size};
pub use self::formats::{
    AiffKind, ApplyFn, Container, ExtraChunk, FileKind, KeptType, Part, SampleType, SaveError, SaveFormat, SaveOptions, Slice, Transform,
    VORBIS_DEFAULT_QUALITY, VORBIS_QUALITY_RANGE,
};
pub(crate) use self::headers::{W64_DATA, W64_FMT, W64_RIFF, W64_WAVE, WavHeaderSpec, write_header};
pub use self::pcm::quantize;
pub use self::private_dir::create_private_dir;
pub(crate) use self::temp::write_file_with;
pub use self::temp::{LEFTOVER_AGE, remove_leftover_temps, temp_files, temp_path, write_file_atomic};
