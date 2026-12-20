//! Uncompressed audio size and sample-format label formatting helpers for the status bar.

use soundcraft_audio_io::SampleFormat;

/// Bytes a sample takes uncompressed in the file's own sample type. A compressed source counts
/// as the 4 bytes a sample the editor holds it in.
pub fn bytes_per_sample(format: SampleFormat) -> u64 {
    match format {
        SampleFormat::Int8 => 1,
        SampleFormat::Int16 => 2,
        SampleFormat::Int24 => 3,
        SampleFormat::Int32 | SampleFormat::Float32 | SampleFormat::Compressed => 4,
        SampleFormat::Float64 => 8,
    }
}

/// "16-bit", "32-bit float", "compressed": the sample type for the status bar.
pub fn sample_label(format: SampleFormat) -> &'static str {
    match format {
        SampleFormat::Int8 => "8-bit",
        SampleFormat::Int16 => "16-bit",
        SampleFormat::Int24 => "24-bit",
        SampleFormat::Int32 => "32-bit",
        SampleFormat::Float32 => "32-bit float",
        SampleFormat::Float64 => "64-bit float",
        SampleFormat::Compressed => "compressed",
    }
}

/// The size of `frames` of `channels` channels uncompressed, in bytes (saturates on overflow).
pub fn uncompressed_bytes(frames: u64, channels: u64, format: SampleFormat) -> u64 {
    frames.saturating_mul(channels).saturating_mul(bytes_per_sample(format))
}
