//! Parsed `SAVE` command options for the automation control channel.

use std::path::PathBuf;

use wavcraft_core::save::{AiffKind, SampleType};

use crate::save_tokens::{parse_save_args, take_bitrate, take_channels, take_meta, take_quality};

/// The options a `SAVE` line may end with, as the window reads them:
/// - `bits=<16|24|32>` and `float=<0|1>`: together, the sample type;
/// - `aiff=<aiff|aifc|sowt>`;
/// - `quality=<-1..10>` (Ogg Vorbis);
/// - `meta=<0|1>` ("Include markers and other metadata");
/// - `bitrate=<kbps>` (MP3);
/// - `channels=<1|2>` (MP3; 1 mixes a stereo document down).
///
/// `None` is "not given": the save keeps what it would use anyway.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SaveArgs {
    /// From `bits=` and `float=`.
    pub ty: Option<SampleType>,
    /// From `aiff=`; for this save only.
    pub aiff: Option<AiffKind>,
    /// From `quality=`.
    pub quality: Option<f32>,
    /// From `meta=`.
    pub meta: Option<bool>,
    /// From `bitrate=` (MP3, kbps: one of `MP3_BITRATES`).
    pub bitrate: Option<u32>,
    /// From `channels=` (MP3, 1 or 2).
    pub channels: Option<u16>,
}

impl SaveArgs {
    /// `SAVE`'s arguments: a path (may hold spaces, may be empty) then the options in any order.
    /// The errors and their order are the window's: `take_meta`, `take_quality`, `take_bitrate`,
    /// `take_channels`, then `parse_save_args` in `apps/wavcraft/src/app.rs`.
    pub fn parse(rest: &str) -> Result<(Option<PathBuf>, SaveArgs), String> {
        let meta = take_meta(rest)?;
        let quality = take_quality(rest)?;
        let bitrate = take_bitrate(rest)?;
        let channels = take_channels(rest)?;
        let (path, ty, aiff) = parse_save_args(rest)?;
        let path = (!path.is_empty()).then(|| PathBuf::from(path));
        Ok((path, SaveArgs { ty, aiff, quality, meta, bitrate, channels }))
    }

    /// The options as they end a `SAVE` line, each with a space before it; empty when none.
    /// A 64-bit float type is written `bits=64 float=1`, which no save accepts from a line.
    pub(crate) fn line(&self) -> String {
        let mut out = String::new();
        match self.ty {
            None => {}
            Some(SampleType::Int16) => out.push_str(" bits=16"),
            Some(SampleType::Int24) => out.push_str(" bits=24"),
            Some(SampleType::Int32) => out.push_str(" bits=32"),
            Some(SampleType::Float32) => out.push_str(" float=1"),
            Some(SampleType::Float64) => out.push_str(" bits=64 float=1"),
        }
        if let Some(kind) = self.aiff {
            out.push_str(&format!(" aiff={}", kind.key()));
        }
        if let Some(q) = self.quality {
            out.push_str(&format!(" quality={q}"));
        }
        if let Some(b) = self.bitrate {
            out.push_str(&format!(" bitrate={b}"));
        }
        if let Some(c) = self.channels {
            out.push_str(&format!(" channels={c}"));
        }
        if let Some(m) = self.meta {
            out.push_str(&format!(" meta={}", u8::from(m)));
        }
        out
    }
}
