//! Tests for recording setup, start arguments, monitoring, take status, and clip detection.

pub(super) use super::Recording;
pub(super) use super::monitor::NullSink;
pub(super) use super::status::{clock, sample_clips, status_numbers};
pub(super) use super::{Active, Source, StartOpts, mic_blocked_hint, open_error_text, parse_start_args, record_dir_from};

mod start_and_monitor;
mod status_and_clip;
mod take_meter_and_hint;
