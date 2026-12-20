//! WAV / BWF / RF64 header probing.

use std::fs::File;

use soundcraft_audio_io::{FileFormat, SampleFormat};

use super::{FileInfo, MAX_CHUNKS, TITLE_BYTES, clean_title, pcm_sample_format, read_at};
use crate::io::{OpenError, WAVE_FORMAT_IEEE_FLOAT, WAVE_FORMAT_PCM, check_rate, le_u32, le_u64, malformed, parse_fmt, tag};

/// How far into a LIST chunk the INFO entries are looked for.
const LIST_BYTES: u64 = 4096;

/// `INAM` out of the start of a `LIST` chunk's body, when it is an `INFO` list.
fn info_title(body: &[u8]) -> String {
    if tag(body, 0).is_none_or(|t| &t != b"INFO") {
        return String::new();
    }
    let mut pos = 4usize;
    while let (Some(id), Some(size)) = (tag(body, pos), le_u32(body, pos + 4)) {
        let start = pos + 8;
        let size = size as usize;
        if &id == b"INAM" {
            let end = start.saturating_add(size).min(body.len());
            return clean_title(body.get(start..end).unwrap_or_default());
        }
        pos = start.saturating_add(size).saturating_add(size & 1);
    }
    String::new()
}

/// `(info, title)`; `info` is `None` for a WAV whose codec symphonia has to read (ADPCM …).
pub(super) fn probe_wav(file: &mut File, file_len: u64) -> Result<(Option<FileInfo>, String), OpenError> {
    let first = read_at(file, 0, 12)?;
    let is_rf64 = tag(&first, 0).is_some_and(|t| &t != b"RIFF");
    let (mut ds64_data, mut fmt, mut data) = (None::<u64>, None, None::<u64>);
    let (mut bext_title, mut info_name) = (String::new(), String::new());
    let mut pos: u64 = 12;
    for _ in 0..MAX_CHUNKS {
        let header = read_at(file, pos, 8)?;
        let (Some(id), Some(size32)) = (tag(&header, 0), le_u32(&header, 4)) else { break };
        let body = pos + 8;
        let remaining = file_len.saturating_sub(body);
        let mut size = u64::from(size32);
        if &id == b"data" && is_rf64 && size32 == u32::MAX {
            size = ds64_data.unwrap_or(remaining);
        }
        let declared = size;
        if &id == b"data" {
            if data.is_none() {
                data = Some(if size32 == 0 && !is_rf64 { remaining } else { declared.min(remaining) });
            }
        } else if declared <= remaining {
            match &id {
                b"fmt " => fmt = Some(parse_fmt(&read_at(file, body, declared.min(64))?)?),
                b"bext" => bext_title = clean_title(&read_at(file, body, declared.min(TITLE_BYTES))?),
                b"ds64" => ds64_data = le_u64(&read_at(file, body, declared.min(64))?, 8),
                b"LIST" if info_name.is_empty() => info_name = info_title(&read_at(file, body, declared.min(LIST_BYTES))?),
                _ => {}
            }
        }
        if declared > remaining {
            break;
        }
        pos = body + declared + (declared & 1);
    }
    let title = if info_name.is_empty() { bext_title } else { info_name };
    let fmt = fmt.ok_or_else(|| malformed("WAV has no fmt chunk"))?;
    if fmt.channels == 0 {
        return Err(malformed("WAV declares zero channels"));
    }
    check_rate(fmt.sample_rate, "WAV")?;
    let data_len = data.ok_or_else(|| malformed("WAV has no data chunk"))?;
    let (sample_format, bytes) = match (fmt.tag, fmt.bits) {
        (WAVE_FORMAT_PCM, bits @ 1..=32) => (pcm_sample_format(fmt.valid_bits.min(bits)), u64::from(bits.div_ceil(8))),
        (WAVE_FORMAT_IEEE_FLOAT, 32) => (SampleFormat::Float32, 4),
        (WAVE_FORMAT_IEEE_FLOAT, 64) => (SampleFormat::Float64, 8),
        _ => return Ok((None, title)),
    };
    let block = (bytes * u64::from(fmt.channels)).max(1);
    let info = FileInfo {
        format: FileFormat::Wav,
        sample_format,
        sample_rate: fmt.sample_rate,
        channels: fmt.channels,
        frames: data_len / block,
        estimated: false,
        file_bytes: file_len,
        title: title.clone(),
    };
    Ok((Some(info), title))
}
