//! Episode Check detectors (K2): clipped runs, true peak over a ceiling, DC offset, dead air,
//! loudness drift, mains hum and plosives.
//!
//! Each scan reads its channels through [`Samples`](crate::spectrogram::Samples), a chunk at a
//! time, so an hour of audio never sits in RAM, and returns [`Finding`]s in frame order. The scans
//! are pure: they change no document. The fixes that answer a finding are other tools (K4).
//!
//! - Clipping: runs of at least [`Config::min_clip_run`] samples at or above
//!   [`Config::clip_level`] in magnitude (the same level as [`crate::stats`]).
//! - True peak: 4x oversampled (windowed-sinc interpolation) positions above
//!   [`Config::true_peak_ceiling_dbtp`]. Nearby stretches within [`Config::true_peak_merge_ms`]
//!   merge into one finding.
//! - DC offset: windows of [`Config::dc_window_ms`] whose mean is at least
//!   [`Config::dc_threshold`] in magnitude, with one sign, for at least [`Config::dc_min_ms`].
//! - Dead air: stretches where every channel stays under [`Config::silence_threshold_db`] for at
//!   least [`Config::silence_min_ms`].
//! - Loudness drift (`drift`): short-term (3 s) loudness more than [`Config::drift_lu`] from the
//!   integrated loudness for at least [`Config::drift_min_s`] seconds.
//! - Mains hum (`hum`): at least [`Config::hum_harmonics`] of the first five harmonics of 50 or
//!   60 Hz stand [`Config::hum_margin_db`] over their neighbouring bins in long STFT windows.
//! - Plosives (`plosive`): frames whose energy under [`Config::plosive_band_hz`] is
//!   [`Config::plosive_ratio`] times both the rest of the spectrum and the low band's local median.
//!
//! [`scan_with`] (K1) is the same scan with a cancel flag and progress: the main chunk loop
//! reports 0 to 0.5 and the per-channel passes (DC, hum, plosive) and the drift pass 0.5 to 1.0,
//! checking the flag once per chunk or window. [`scan_doc`] scans a document from its store.

mod dc;
mod drift;
mod export;
pub mod fix;
mod hum;
pub mod list;
mod plosive;
mod scan;
pub mod summary;
mod true_peak;
mod types;

pub use export::{EXPORT_LUFS_TOLERANCE, EXPORT_PEAK_LIMIT_DBTP, EXPORT_SUGGESTED_PEAK_DBTP, ExportVerification, verify_export};
pub use scan::{scan, scan_doc, scan_with};
#[cfg(test)]
pub(crate) use true_peak::HALF_TAPS;
pub use types::{CHUNK_FRAMES, Config, Finding, Kind, MAX_FINDINGS, Report, Severity};

use scan::{Sink, Ticker, db, read_padded};
