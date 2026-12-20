//! Document metadata accessors and Properties panel formatting.

use soundcraft_audio_io::{AudioBuffer, SampleFormat};

use super::Document;

impl Document {
    /// The whole document as one in-memory buffer: for tests, the bench, and a multitrack clip
    /// (which holds its audio in memory by design). The waveform, the spectrogram and the player
    /// read the store in chunks and never call this.
    pub fn audio_buffer(&self) -> std::io::Result<AudioBuffer> {
        self.state.to_audio_buffer()
    }

    /// Length in frames.
    pub fn frames(&self) -> usize {
        usize::try_from(self.state.len_frames()).unwrap_or(usize::MAX)
    }

    /// Sample rate in Hz (never 0 for an open document).
    pub fn sample_rate(&self) -> u32 {
        self.state.sample_rate()
    }

    /// Number of channels.
    pub fn channels(&self) -> usize {
        self.state.channel_count()
    }

    /// Length in seconds.
    pub fn duration_secs(&self) -> f64 {
        self.state.len_frames() as f64 / f64::from(self.state.sample_rate().max(1))
    }

    /// What was wrong with the file that still opened (a header claiming more data than is
    /// there, an unusual sample size…), for the app to show. Empty for a sound file or a
    /// document made in memory.
    pub fn warnings(&self) -> &[String] {
        self.state.source().warnings.as_slice()
    }

    /// The Properties panel's rows, `(label, value)`: the file's path, format, sample rate,
    /// channels, bit depth, duration and size on disk, then what the file carries (Broadcast Wave
    /// fields when present, and what was wrong with it). Audio made in memory has no path or size.
    pub fn properties(&self) -> Vec<(&'static str, String)> {
        let info = &self.info;
        let on_disk = (!self.path.as_os_str().is_empty()).then(|| std::fs::metadata(&self.path).ok()).flatten();
        let mut rows = vec![
            ("Path", if self.path.as_os_str().is_empty() { "(not saved)".to_string() } else { self.path.display().to_string() }),
            ("Format", format!("{:?}", info.format).to_uppercase()),
            ("Sample rate", format!("{} Hz", self.sample_rate())),
            ("Channels", self.channels().to_string()),
            ("Bit depth", bit_depth_text(info.sample_format).to_string()),
            ("Duration", format!("{} ({} frames)", crate::view::format_time(self.frames(), self.sample_rate()), self.frames())),
            ("Size", on_disk.map_or_else(|| "(no file)".to_string(), |m| format!("{} ({} bytes)", crate::space::format_bytes(m.len()), m.len()))),
        ];
        if let Some(b) = &info.bwf {
            for (label, v) in [
                ("BWF description", &b.description),
                ("BWF originator", &b.originator),
                ("BWF originator reference", &b.originator_reference),
                ("BWF origination date", &b.origination_date),
                ("BWF origination time", &b.origination_time),
            ] {
                if !v.is_empty() {
                    rows.push((label, v.clone()));
                }
            }
            if b.time_reference != 0 {
                rows.push(("BWF time reference", format!("{} samples", b.time_reference)));
            }
        }
        for w in self.warnings() {
            rows.push(("Warning", w.clone()));
        }
        rows
    }

    /// File name for a title bar ("Untitled" for a document made in memory).
    pub fn name(&self) -> String {
        self.path.file_name().map_or_else(|| "Untitled".to_string(), |n| n.to_string_lossy().into_owned())
    }
}

/// The bit depth as the Properties panel says it.
fn bit_depth_text(f: SampleFormat) -> &'static str {
    match f {
        SampleFormat::Int8 => "8-bit integer",
        SampleFormat::Int16 => "16-bit integer",
        SampleFormat::Int24 => "24-bit integer",
        SampleFormat::Int32 => "32-bit integer",
        SampleFormat::Float32 => "32-bit float",
        SampleFormat::Float64 => "64-bit float",
        SampleFormat::Compressed => "compressed (no fixed depth)",
    }
}
