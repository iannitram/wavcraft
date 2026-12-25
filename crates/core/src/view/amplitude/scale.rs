/// How the amplitude ruler labels the scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AmpScale {
    /// The default, as in Audition: decibels from 0 dB at the lane edges.
    #[default]
    Db,
    Percent,
    Samples,
    Normalized,
}

impl AmpScale {
    pub const ALL: [AmpScale; 4] = [AmpScale::Db, AmpScale::Percent, AmpScale::Samples, AmpScale::Normalized];

    /// The name in the settings file and on the control channel.
    pub fn name(self) -> &'static str {
        match self {
            AmpScale::Db => "db",
            AmpScale::Percent => "percent",
            AmpScale::Samples => "samples",
            AmpScale::Normalized => "normalized",
        }
    }

    /// The menu text.
    pub fn menu(self) -> &'static str {
        match self {
            AmpScale::Db => "Decibels",
            AmpScale::Percent => "Percentage",
            AmpScale::Samples => "Sample Values",
            AmpScale::Normalized => "Normalized (-1 to 1)",
        }
    }

    pub fn parse(name: &str) -> Option<AmpScale> {
        Self::ALL.into_iter().find(|s| s.name() == name.trim().to_ascii_lowercase())
    }

    /// Full scale in this scale's unit (a linear scale only).
    pub(super) fn full_scale(self) -> f64 {
        match self {
            AmpScale::Percent => 100.0,
            AmpScale::Samples => 32768.0,
            _ => 1.0,
        }
    }

    /// The text for a level `amp` (signed, 1 is full scale).
    pub fn label(self, amp: f32) -> String {
        let a = f64::from(amp);
        match self {
            AmpScale::Db => {
                if a == 0.0 {
                    "-inf".to_string()
                } else {
                    format!("{:.0}", 20.0 * a.abs().log10())
                }
            }
            AmpScale::Normalized => linear_text(a),
            _ => linear_text(a * self.full_scale()),
        }
    }
}

/// A number for the ruler: whole when it is, else with up to three decimals.
pub(super) fn linear_text(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
