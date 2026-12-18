use std::fs::File;
use std::io;
use std::path::Path;

use soundcraft_dsp::meter::LoudnessMeter;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{self as sc, DecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

use super::summary;

/// The decoded result of an exported MP3, from `verify_export`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportVerification {
    /// Gated integrated loudness of the decoded audio, LUFS.
    pub integrated_lufs: f64,
    /// True peak of the decoded audio, dBTP.
    pub true_peak_dbtp: f64,
    /// Integrated-loudness target for the decoded channel count (see `summary::target_lufs`).
    pub target_lufs: f64,
    /// `|integrated_lufs - target_lufs| <= 0.3 && true_peak_dbtp <= -0.8`.
    pub pass: bool,
    /// `Some(message naming "-1.5 dBTP")` when `true_peak_dbtp > -0.8`, else `None`.
    pub suggestion: Option<String>,
}

/// The loudness tolerance, dB (LU), for `pass`.
pub const EXPORT_LUFS_TOLERANCE: f64 = 0.3;
/// The decoded true-peak limit for `pass` and the overshoot warning, dBTP.
pub const EXPORT_PEAK_LIMIT_DBTP: f64 = -0.8;
/// The lower ceiling the overshoot suggestion names, dBTP.
pub const EXPORT_SUGGESTED_PEAK_DBTP: f64 = -1.5;

/// A level from the meter, as minus infinity for silence (and anything else not finite).
fn decoded_level(v: f32) -> f64 {
    if v.is_finite() && v > -143.0 { f64::from(v) } else { f64::NEG_INFINITY }
}

/// Stream-decode the MP3 at `path` and verify its decoded loudness and true peak.
///
/// The file is decoded packet by packet into a single [`LoudnessMeter`], the same meter
/// [`crate::loudness::measure`] uses, so a long export never sits in RAM and the numbers match
/// a re-open. `pass` needs the decoded integrated loudness within [`EXPORT_LUFS_TOLERANCE`] of
/// the channel target and the decoded true peak at or below [`EXPORT_PEAK_LIMIT_DBTP`]; an MP3
/// whose quantization overshoots the ceiling gets an overshoot [`ExportVerification::suggestion`].
pub fn verify_export(path: &Path) -> io::Result<ExportVerification> {
    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext.trim_start_matches('.'));
    }
    let fmt_opts = FormatOptions { enable_gapless: true, ..FormatOptions::default() };
    let probed = symphonia::default::get_probe().format(&hint, mss, &fmt_opts, &MetadataOptions::default()).map_err(decode_error)?;
    let mut reader = probed.format;
    let Some(track) = reader.tracks().iter().find(|t| t.codec_params.codec != sc::CODEC_TYPE_NULL) else {
        return Err(decode_error("no decodable audio track"));
    };
    let track_id = track.id;
    let params = track.codec_params.clone();
    let rate = params.sample_rate.filter(|&r| r > 0).ok_or_else(|| decode_error("unknown sample rate"))?;
    let mut decoder = symphonia::default::get_codecs().make(&params, &DecoderOptions::default()).map_err(decode_error)?;

    let mut meter: Option<LoudnessMeter> = None;
    let mut planar: Vec<Vec<f32>> = Vec::new();
    let mut sbuf: Option<SampleBuffer<f32>> = None;
    let mut frames: u64 = 0;
    loop {
        let packet = match reader.next_packet() {
            Ok(p) => p,
            Err(SymError::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => return Err(decode_error(e)),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(SymError::DecodeError(_)) | Err(SymError::IoError(_)) => continue,
            Err(e) => return Err(decode_error(e)),
        };
        let spec = *decoded.spec();
        let ch = spec.channels.count();
        if ch == 0 {
            continue;
        }
        let got = decoded.frames();
        if got == 0 {
            continue;
        }
        if meter.is_none() {
            meter = Some(LoudnessMeter::new(rate as f32, ch));
            planar = vec![Vec::new(); ch];
        }
        if planar.len() != ch {
            return Err(decode_error("the channel count changed mid-stream"));
        }
        let sb = match &mut sbuf {
            Some(sb) if sb.capacity() >= decoded.capacity() * ch => sb,
            _ => sbuf.insert(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec)),
        };
        sb.copy_interleaved_ref(decoded);
        for plane in &mut planar {
            plane.resize(got, 0.0);
        }
        for (i, frame) in sb.samples().chunks_exact(ch).enumerate().take(got) {
            for (plane, &s) in planar.iter_mut().zip(frame) {
                if let Some(v) = plane.get_mut(i) {
                    *v = if s.is_finite() { s } else { 0.0 };
                }
            }
        }
        let Some(m) = meter.as_mut() else { break };
        m.process(&planar, got);
        frames += got as u64;
    }

    if frames == 0 {
        return Err(decode_error("the file holds no decodable audio"));
    }
    let Some(meter) = meter else {
        return Err(decode_error("the file holds no decodable audio"));
    };
    let integrated_lufs = decoded_level(meter.integrated_lufs());
    let true_peak_dbtp = decoded_level(meter.true_peak_db());
    let target_lufs = summary::target_lufs(planar.len());
    let pass = (integrated_lufs - target_lufs).abs() <= EXPORT_LUFS_TOLERANCE && true_peak_dbtp <= EXPORT_PEAK_LIMIT_DBTP;
    let suggestion = if true_peak_dbtp > EXPORT_PEAK_LIMIT_DBTP {
        Some(format!(
            "decoded true peak {true_peak_dbtp:.1} dBTP is above {EXPORT_PEAK_LIMIT_DBTP:.1} dBTP; try a {EXPORT_SUGGESTED_PEAK_DBTP:.1} dBTP ceiling"
        ))
    } else {
        None
    };
    Ok(ExportVerification { integrated_lufs, true_peak_dbtp, target_lufs, pass, suggestion })
}

/// A decode failure as an [`io::Error`]: a missing path comes from [`File::open`], and bytes that
/// are not decodable audio come from here.
fn decode_error(what: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("cannot decode the export: {what}"))
}
