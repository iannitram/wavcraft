//! AIFF / AIFF-C header probing.

use std::fs::File;

use soundcraft_audio_io::{FileFormat, SampleFormat};

use super::{FileInfo, MAX_CHUNKS, TITLE_BYTES, clean_title, pcm_sample_format, read_at};
use crate::io::{MAX_SAMPLE_RATE_HZ, OpenError, be_u16, be_u32, extended_to_f64, malformed, tag};

pub(super) fn probe_aiff(file: &mut File, file_len: u64) -> Result<(Option<FileInfo>, String), OpenError> {
    let first = read_at(file, 0, 12)?;
    let is_aifc = tag(&first, 8).is_some_and(|t| &t == b"AIFC");
    let mut comm: Option<(i16, u32, i16, f64, [u8; 4])> = None;
    let mut title = String::new();
    let mut pos: u64 = 12;
    for _ in 0..MAX_CHUNKS {
        let header = read_at(file, pos, 8)?;
        let (Some(id), Some(size32)) = (tag(&header, 0), be_u32(&header, 4)) else { break };
        let body = pos + 8;
        let remaining = file_len.saturating_sub(body);
        let declared = u64::from(size32);
        let len = declared.min(remaining);
        match &id {
            b"COMM" => {
                let c = read_at(file, body, len.min(4096))?;
                let short = || malformed("COMM chunk too short");
                let channels = be_u16(&c, 0).ok_or_else(short)? as i16;
                let frames = be_u32(&c, 2).ok_or_else(short)?;
                let bits = be_u16(&c, 6).ok_or_else(short)? as i16;
                let rate = extended_to_f64(c.get(8..18).ok_or_else(short)?).ok_or_else(|| malformed("invalid sample rate"))?;
                let compression = if is_aifc { tag(&c, 18).ok_or_else(short)? } else { *b"NONE" };
                comm = Some((channels, frames, bits, rate, compression));
            }
            b"NAME" if title.is_empty() => title = clean_title(&read_at(file, body, len.min(TITLE_BYTES))?),
            _ => {}
        }
        if declared > remaining {
            break;
        }
        pos = body + declared + (declared & 1);
    }
    let (channels, frames, bits, rate, compression) = comm.ok_or_else(|| malformed("AIFF has no COMM chunk"))?;
    if channels <= 0 {
        return Err(malformed("AIFF declares zero or negative channels"));
    }
    if !(1.0..=f64::from(MAX_SAMPLE_RATE_HZ)).contains(&rate) {
        return Err(malformed(format!("AIFF sample rate {rate} out of range")));
    }
    let sample_format = match &compression {
        b"NONE" | b"twos" | b"sowt" if (1..=32).contains(&bits) => pcm_sample_format(bits as u16),
        b"fl32" | b"FL32" => SampleFormat::Float32,
        b"fl64" | b"FL64" => SampleFormat::Float64,
        _ => return Ok((None, title)),
    };
    let info = FileInfo {
        format: FileFormat::Aiff,
        sample_format,
        sample_rate: rate.round() as u32,
        channels: channels as u16,
        frames: u64::from(frames),
        estimated: false,
        file_bytes: file_len,
        title: title.clone(),
    };
    Ok((Some(info), title))
}
