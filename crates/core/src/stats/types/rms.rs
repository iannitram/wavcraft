//! RMS reference and window settings for [`super::Stats`].

/// Default RMS window.
pub const DEFAULT_RMS_WINDOW_MS: u32 = 50;

/// Which wave reads 0 dB in the RMS figures (roadmap A315). A full-scale square wave has RMS 1.0;
/// a full-scale sine has RMS 1/sqrt(2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RmsReference {
    /// 0 dB is a full-scale square wave, i.e. plain dBFS of the RMS value (the default).
    #[default]
    Square,
    /// 0 dB is a full-scale sine wave: a full-scale sine reads 0 dB, a full-scale square +3.01 dB.
    Sine,
}

impl RmsReference {
    /// dB to add to a plain dBFS RMS figure so that this reference wave reads 0 dB.
    pub fn offset_db(self) -> f64 {
        match self {
            RmsReference::Square => 0.0,
            RmsReference::Sine => 20.0 * std::f64::consts::FRAC_1_SQRT_2.recip().log10(),
        }
    }

    /// An RMS value (linear, 1.0 = full-scale square) in dB relative to this reference
    /// (`-inf` for 0).
    pub fn db(self, rms: f64) -> f64 {
        super::to_db(rms) + self.offset_db()
    }
}

/// RMS settings (roadmap A315). The window and the DC option change what [`scan_with`](super::super::scan_with)
/// measures; the reference only changes how the RMS values are shown ([`RmsReference::db`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RmsSettings {
    pub window_ms: u32,
    /// Remove the mean (the window's own mean for window RMS, the whole range's for the total)
    /// before taking the RMS.
    pub account_for_dc: bool,
    pub reference: RmsReference,
}

impl Default for RmsSettings {
    /// Default 50 ms window, DC retained, square-wave 0 dB reference.
    fn default() -> RmsSettings {
        RmsSettings { window_ms: DEFAULT_RMS_WINDOW_MS, account_for_dc: false, reference: RmsReference::Square }
    }
}
