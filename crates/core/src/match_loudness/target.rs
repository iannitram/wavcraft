//! Target settings, match modes, presets, and loudness-matching constants.

/// Passes at most, when the limiter's loss is made up by more gain.
pub const MAX_PASSES: usize = 4;
/// A limited result this close to the target (LU) or closer needs no further pass.
pub const SETTLE_LU: f64 = 0.1;
/// How far under the asked-for ceiling the limiter aims, dB (its detector is approximate).
pub const LIMITER_MARGIN_DB: f64 = 0.3;

/// What Match Loudness matches the file to (the "Match To" choice in the panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatchTo {
    /// Integrated loudness by ITU-R BS.1770-3, to the target's `lufs`.
    #[default]
    Bs1770,
    /// Integrated loudness by EBU R128; Audition fixes the target at [`EBU_R128_LUFS`].
    EbuR128,
    /// The gain puts the true peak on `max_true_peak_dbtp`; the loudness is not aimed at.
    TruePeak,
}

/// The panel names of the Match To choices, in panel order (the first is the default).
pub const MATCH_TO: [(&str, MatchTo); 3] =
    [("ITU-R BS.1770-3 Loudness", MatchTo::Bs1770), ("EBU R128 Loudness", MatchTo::EbuR128), ("True Peak Amplitude", MatchTo::TruePeak)];

/// The loudness EBU R128 matches to, LUFS.
pub const EBU_R128_LUFS: f64 = -23.0;

/// The settings of Match Loudness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// What to match: loudness (BS.1770 or R128) or the true peak. Default Bs1770.
    pub match_to: MatchTo,
    /// Integrated loudness to reach, LUFS (ignored in True Peak mode).
    pub lufs: f64,
    /// A file already within this many LU of `lufs` is left alone.
    pub tolerance_lu: f64,
    /// Highest true peak allowed, dBTP.
    pub max_true_peak_dbtp: f64,
    /// Use the limiter when the gain would take the true peak over the ceiling.
    pub limit: bool,
    pub look_ahead_ms: f64,
    pub release_ms: f64,
}

impl Target {
    /// "Podcast (-16 LUFS, -1 dBTP)", the default.
    pub const PODCAST: Target = Target {
        match_to: MatchTo::Bs1770,
        lufs: -16.0,
        tolerance_lu: 0.5,
        max_true_peak_dbtp: -1.0,
        limit: true,
        look_ahead_ms: 12.0,
        release_ms: 200.0,
    };
    /// "Broadcast (-23 LUFS, -1 dBTP)".
    pub const BROADCAST: Target = Target { lufs: -23.0, ..Target::PODCAST };
    /// "AES speech (-18 LUFS, -1 dBTP)", Audition's third v1 preset (`docs/v1/audition-behaviour.md`).
    pub const AES_SPEECH: Target = Target { lufs: -18.0, ..Target::PODCAST };

    /// The loudness this target aims at, LUFS: [`EBU_R128_LUFS`] in EBU R128 mode, else `lufs`.
    pub fn goal_lufs(&self) -> f64 {
        match self.match_to {
            MatchTo::EbuR128 => EBU_R128_LUFS,
            MatchTo::Bs1770 | MatchTo::TruePeak => self.lufs,
        }
    }
}

impl Default for Target {
    fn default() -> Self {
        Target::PODCAST
    }
}

/// The presets, with the names the panel shows.
pub const PRESETS: [(&str, Target); 3] = [
    ("Podcast (-16 LUFS, -1 dBTP)", Target::PODCAST),
    ("Broadcast (-23 LUFS, -1 dBTP)", Target::BROADCAST),
    ("AES speech (-18 LUFS, -1 dBTP)", Target::AES_SPEECH),
];
