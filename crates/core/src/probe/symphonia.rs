//! Fallback header probing via symphonia for compressed and other container formats.

use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use soundcraft_audio_io::FileFormat;
use symphonia::core::codecs::CODEC_TYPE_NULL;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;

use super::{FileInfo, clean_title};
use crate::io::{OpenError, check_container, check_rate, format_from_codec, malformed, sample_format_of, sym_err};
use crate::space::frames_from_file_size;

fn revision_title(rev: &MetadataRevision) -> Option<String> {
    rev.tags().iter().find(|t| t.std_key == Some(StandardTagKey::TrackTitle)).map(|t| clean_title(t.value.to_string().as_bytes()))
}

pub(super) fn probe_symphonia(path: &Path, file_len: u64, ext: Option<&str>, detected: FileFormat) -> Result<FileInfo, OpenError> {
    let file = File::open(path)?;
    check_container(&file, file_len)?;
    let ext = ext.map(str::to_string);
    let result = catch_unwind(AssertUnwindSafe(move || {
        let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
        let mut hint = Hint::new();
        if let Some(ext) = &ext {
            hint.with_extension(ext.trim_start_matches('.'));
        }
        let mut probed =
            symphonia::default::get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default()).map_err(sym_err)?;
        let params = probed
            .format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .map(|t| t.codec_params.clone())
            .ok_or_else(|| malformed("no audio track"))?;
        let rate = params.sample_rate.filter(|&r| r > 0).ok_or_else(|| malformed("unknown sample rate"))?;
        check_rate(rate, "the file")?;
        let channels = params.channels.map_or(0, |c| c.count());
        let (frames, estimated) = match params.n_frames {
            Some(n) if n > 0 => (n, false),
            _ => (frames_from_file_size(file_len, rate), true),
        };
        let mut title = probed.format.metadata().current().and_then(revision_title);
        if title.is_none() {
            title = probed.metadata.get().and_then(|m| m.current().and_then(revision_title));
        }
        Ok(FileInfo {
            format: format_from_codec(params.codec, detected),
            sample_format: sample_format_of(&params),
            sample_rate: rate,
            channels: u16::try_from(channels).unwrap_or(0),
            frames,
            estimated,
            file_bytes: file_len,
            title: title.unwrap_or_default(),
        })
    }));
    result.unwrap_or_else(|_| Err(malformed("the decoder failed on malformed input")))
}
