use std::fmt::Write as _;

use soundcraft_audio_io::{FileFormat, SampleFormat};

use crate::store::Encoding;

/// A token for a free-form string: bytes other than letters, digits and `-_./~` become `%XX`;
/// the empty string is `%%`.
pub(super) fn esc(s: &str) -> String {
    if s.is_empty() {
        return "%%".to_string();
    }
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_./~".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

pub(super) fn unesc(t: &str) -> Result<String, String> {
    if t == "%%" {
        return Ok(String::new());
    }
    let b = t.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = t.get(i + 1..i + 3).ok_or("a damaged escape")?;
            out.push(u8::from_str_radix(hex, 16).map_err(|_| "a damaged escape")?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| "text that is not UTF-8".to_string())
}

/// A block encoding's name in the journal.
pub(super) fn encoding_name(e: Encoding) -> &'static str {
    match e {
        Encoding::F32 => "f32",
        Encoding::I16 => "i16",
        Encoding::I24 => "i24",
    }
}

pub(super) fn encoding_from_name(name: &str) -> Option<Encoding> {
    Some(match name {
        "f32" => Encoding::F32,
        "i16" => Encoding::I16,
        "i24" => Encoding::I24,
        _ => return None,
    })
}

pub(super) fn format_name(f: FileFormat) -> &'static str {
    match f {
        FileFormat::Wav => "Wav",
        FileFormat::Aiff => "Aiff",
        FileFormat::Flac => "Flac",
        FileFormat::Mp3 => "Mp3",
        FileFormat::Ogg => "Ogg",
        FileFormat::Aac => "Aac",
        FileFormat::Alac => "Alac",
        FileFormat::Caf => "Caf",
        _ => "Other",
    }
}

pub(super) fn format_from(n: &str) -> FileFormat {
    match n {
        "Wav" => FileFormat::Wav,
        "Aiff" => FileFormat::Aiff,
        "Flac" => FileFormat::Flac,
        "Mp3" => FileFormat::Mp3,
        "Ogg" => FileFormat::Ogg,
        "Aac" => FileFormat::Aac,
        "Alac" => FileFormat::Alac,
        "Caf" => FileFormat::Caf,
        _ => FileFormat::Other,
    }
}

pub(super) fn sample_name(f: SampleFormat) -> &'static str {
    match f {
        SampleFormat::Int8 => "Int8",
        SampleFormat::Int16 => "Int16",
        SampleFormat::Int24 => "Int24",
        SampleFormat::Int32 => "Int32",
        SampleFormat::Float32 => "Float32",
        SampleFormat::Float64 => "Float64",
        _ => "Compressed",
    }
}

pub(super) fn sample_from(n: &str) -> SampleFormat {
    match n {
        "Int8" => SampleFormat::Int8,
        "Int16" => SampleFormat::Int16,
        "Int24" => SampleFormat::Int24,
        "Int32" => SampleFormat::Int32,
        "Float32" => SampleFormat::Float32,
        "Float64" => SampleFormat::Float64,
        _ => SampleFormat::Compressed,
    }
}
