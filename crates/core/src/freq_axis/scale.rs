/// Lowest frequency of a logarithmic axis, in Hz.
pub const MIN_LOG_HZ: f32 = 1.0;
/// The log axis can't be zoomed to a band narrower than this ratio (high / low).
pub const MIN_LOG_RATIO: f32 = 1.05;
/// The linear axis can't be zoomed to a band narrower than this, in Hz.
pub const MIN_LINEAR_SPAN_HZ: f32 = 10.0;
/// Lowest frequency of the default (reset) logarithmic view, in Hz.
pub const DEFAULT_LOG_MIN_HZ: f32 = 40.0;
/// The knee of the partly logarithmic scale, in Hz: linear (1 Hz a unit) below, logarithmic above.
pub const PARTIAL_KNEE_HZ: f32 = 1_000.0;

/// How frequency maps to height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    /// Equal Hz are equal heights.
    Linear,
    /// Linear up to [`PARTIAL_KNEE_HZ`], logarithmic above it (the two meet without a jump or a
    /// change of slope).
    LogPartial,
    /// Equal ratios are equal heights.
    LogFull,
}

impl Scale {
    /// `lin`, `log_partial` or `log_full` (`log` also means full).
    pub fn parse(word: &str) -> Option<Scale> {
        match word {
            "lin" => Some(Scale::Linear),
            "log_partial" => Some(Scale::LogPartial),
            "log" | "log_full" => Some(Scale::LogFull),
            _ => None,
        }
    }

    /// The word `STATE` and the settings file use: `lin`, `log_partial` or `log`.
    pub fn word(self) -> &'static str {
        match self {
            Scale::Linear => "lin",
            Scale::LogPartial => "log_partial",
            Scale::LogFull => "log",
        }
    }

    /// One step more logarithmic: linear to partly logarithmic, partly to fully; fully stays put.
    pub fn more_log(self) -> Scale {
        match self {
            Scale::Linear => Scale::LogPartial,
            Scale::LogPartial => Scale::LogFull,
            Scale::LogFull => Scale::LogFull,
        }
    }

    /// One step more linear: fully logarithmic to partly, partly to linear; linear stays put.
    pub fn more_linear(self) -> Scale {
        match self {
            Scale::LogFull => Scale::LogPartial,
            Scale::LogPartial => Scale::Linear,
            Scale::Linear => Scale::Linear,
        }
    }
}
