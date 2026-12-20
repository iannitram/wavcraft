//! Preference defaults, numeric limits, and allowed ranges.

/// The journal is written at most this often by default (seconds).
pub const DEFAULT_INTERVAL_SECS: u64 = 2;
/// Allowed journal intervals, seconds.
pub const INTERVAL_RANGE: std::ops::RangeInclusive<u64> = 1..=3600;
/// The default age, in days, at which "Clean up old sessions" may remove a session.
pub const DEFAULT_KEEP_DAYS: u32 = 30;
/// Allowed values for the keep-days setting.
pub const KEEP_DAYS_RANGE: std::ops::RangeInclusive<u32> = 1..=3650;
/// Allowed block cache budgets, megabytes.
pub const CACHE_MB_RANGE: std::ops::RangeInclusive<u64> = 64..=65_536;

/// Spectral display resolutions (FFT lengths in frames) the page offers, and the default.
pub const SPEC_RESOLUTIONS: [u32; 6] = [256, 512, 1024, 2048, 4096, 8192];
pub const DEFAULT_SPEC_RESOLUTION: u32 = 2048;
/// The spectral display's dB range (top is 0 dBFS): whole dB, limits and default.
pub const MIN_SPEC_DB_RANGE: u32 = 40;
pub const MAX_SPEC_DB_RANGE: u32 = 160;
pub const DEFAULT_SPEC_DB_RANGE: u32 = 100;
/// The spectral display's share of the height the waveform keeps when both show, in percent: limits and default.
pub const MIN_SPEC_SPLIT_PCT: u32 = 10;
pub const MAX_SPEC_SPLIT_PCT: u32 = 90;
pub const DEFAULT_SPEC_SPLIT_PCT: u32 = 50;
/// Default loudness target (LUFS) and true-peak ceiling (dBTP), and their limits.
pub const DEFAULT_LOUDNESS_TARGET_LUFS: f32 = -16.0;
pub const MIN_LOUDNESS_TARGET_LUFS: f32 = -70.0;
pub const MAX_LOUDNESS_TARGET_LUFS: f32 = 0.0;
pub const DEFAULT_TRUE_PEAK_DBTP: f32 = -1.0;
pub const MIN_TRUE_PEAK_DBTP: f32 = -20.0;
pub const MAX_TRUE_PEAK_DBTP: f32 = 0.0;
/// Zoom In/Out multiplies the view by this much: limits and default.
pub const MIN_ZOOM_FACTOR: f32 = 1.1;
pub const MAX_ZOOM_FACTOR: f32 = 8.0;
pub const DEFAULT_ZOOM_FACTOR: f32 = 2.0;
/// Interface brightness (1 is the theme as drawn): limits and default.
pub const MIN_BRIGHTNESS: f32 = 0.5;
pub const MAX_BRIGHTNESS: f32 = 1.5;
pub const DEFAULT_BRIGHTNESS: f32 = 1.0;
/// Interface contrast (1 is the theme as drawn): limits and default.
pub const MIN_CONTRAST: f32 = 0.5;
pub const MAX_CONTRAST: f32 = 1.5;
pub const DEFAULT_CONTRAST: f32 = 1.0;

/// The default marker name pattern (`{n}` is the marker's number).
pub const DEFAULT_MARKER_PATTERN: &str = "Marker {n}";
/// The longest marker name pattern accepted, in characters.
pub const MAX_MARKER_PATTERN_CHARS: usize = 64;
/// Playback speeds the J/K/L keys step through, by default.
pub const DEFAULT_JKL_STEPS: [f32; 4] = [0.5, 1.0, 2.0, 4.0];
/// The most speeds, and the slowest and fastest speed, the JKL list accepts.
pub const MAX_JKL_STEPS: usize = 8;
pub const MIN_JKL_SPEED: f32 = 0.05;
pub const MAX_JKL_SPEED: f32 = 16.0;
/// Pre-roll and post-roll defaults and ceiling, in seconds.
pub const DEFAULT_ROLL_S: f32 = 2.0;
pub const MAX_ROLL_S: f32 = 60.0;
/// The record offset (latency compensation) is within plus or minus this many ms.
pub const MAX_RECORD_OFFSET_MS: i32 = 1000;

/// What the buffer size preference shows (and accepts) for "the device's own default".
pub const DEVICE_DEFAULT: &str = "Device default";
/// The largest buffer size (frames) the preference accepts.
pub const MAX_BUFFER_FRAMES: u32 = 65_536;

/// What a device preference shows (and accepts) for "no device chosen: use the system's".
pub const SYSTEM_DEFAULT: &str = "System default";

/// The edit crossfade defaults, in milliseconds (Audition's Preferences > Data).
pub const DEFAULT_CUT_JOIN_MS: u32 = 2;
pub const DEFAULT_EDGE_MS: u32 = 5;
/// The longest crossfade the preferences accept.
pub const MAX_CROSSFADE_MS: u32 = 1000;
