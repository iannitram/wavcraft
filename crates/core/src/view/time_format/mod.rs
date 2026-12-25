mod format;
mod ruler;
mod scrub;
#[cfg(test)]
mod tests;

pub use format::format_time;

use crate::smpte::{CUSTOM_DEFAULT_FPS, SmpteRate};

/// How times are written (View › Time Display). Roadmap A099 and A098.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeFormat {
    /// `m:ss.mmm` / `h:mm:ss.mmm` ([`format_time`]).
    #[default]
    Decimal,
    /// `m:ss` with only the fraction digits that are needed (`1:02.5`, `0:03`).
    Compact,
    /// The frame (sample) number.
    Samples,
    /// SMPTE `hh:mm:ss:ff` at 24 frames a second.
    Smpte24,
    /// SMPTE at 25 frames a second.
    Smpte25,
    /// SMPTE at 29.97 frames a second, drop-frame (`hh:mm:ss;ff`).
    Smpte2997Df,
    /// SMPTE at 29.97 frames a second, non-drop.
    Smpte2997Ndf,
    /// SMPTE at 30 frames a second.
    Smpte30,
    /// SMPTE at 59.94 frames a second.
    Smpte5994,
    /// `hh:mm:ss:ff` at a whole rate the user sets, 2 to 1000 frames a second (A102).
    Custom(u16),
    /// Compact Disc `mm:ss:ff` at 75 frames a second (A103).
    Cd75,
    /// `bar:beat.tick` at the document's tempo and time signature ([`Tempo`](crate::tempo::Tempo)). Roadmap A101.
    BarsBeats,
}

impl TimeFormat {
    /// Every format once; `Custom` carries the default rate (the settings file keeps the user's).
    pub const ALL: [TimeFormat; 12] = [
        TimeFormat::Decimal,
        TimeFormat::Compact,
        TimeFormat::Samples,
        TimeFormat::Smpte24,
        TimeFormat::Smpte25,
        TimeFormat::Smpte2997Df,
        TimeFormat::Smpte2997Ndf,
        TimeFormat::Smpte30,
        TimeFormat::Smpte5994,
        TimeFormat::Custom(CUSTOM_DEFAULT_FPS),
        TimeFormat::Cd75,
        TimeFormat::BarsBeats,
    ];

    /// The SMPTE rate, for the SMPTE formats.
    pub fn smpte(self) -> Option<SmpteRate> {
        match self {
            TimeFormat::Smpte24 => Some(SmpteRate::Fps24),
            TimeFormat::Smpte25 => Some(SmpteRate::Fps25),
            TimeFormat::Smpte2997Df => Some(SmpteRate::Fps2997Df),
            TimeFormat::Smpte2997Ndf => Some(SmpteRate::Fps2997Ndf),
            TimeFormat::Smpte30 => Some(SmpteRate::Fps30),
            TimeFormat::Smpte5994 => Some(SmpteRate::Fps5994),
            TimeFormat::Custom(n) => Some(SmpteRate::Custom(n)),
            TimeFormat::Cd75 => Some(SmpteRate::Cd75),
            _ => None,
        }
    }

    /// Snap `frame` to the nearest frame boundary of this format (A128): only the SMPTE formats
    /// have frames; any other format returns `frame` unchanged. Kept at or below `total`.
    /// The snapping switch (`snap.rs`, PR #95) calls this when it is on and the display is SMPTE.
    pub fn snap_to_frame(self, frame: usize, sample_rate: u32, total: usize) -> usize {
        self.smpte().map_or(frame, |r| r.snap(frame, sample_rate, total))
    }

    /// The name used in the settings file, the control channel and action names.
    pub fn name(self) -> &'static str {
        match self {
            TimeFormat::Decimal => "decimal",
            TimeFormat::Compact => "compact",
            TimeFormat::Samples => "samples",
            TimeFormat::Smpte24 => "smpte_24",
            TimeFormat::Smpte25 => "smpte_25",
            TimeFormat::Smpte2997Df => "smpte_2997df",
            TimeFormat::Smpte2997Ndf => "smpte_2997ndf",
            TimeFormat::Smpte30 => "smpte_30",
            TimeFormat::Smpte5994 => "smpte_5994",
            TimeFormat::Custom(_) => "custom",
            TimeFormat::Cd75 => "cd75",
            TimeFormat::BarsBeats => "bars_beats",
        }
    }

    /// The menu text.
    pub fn menu(self) -> &'static str {
        match self {
            TimeFormat::Decimal => "Decimal (mm:ss.ddd)",
            TimeFormat::Compact => "Compact",
            TimeFormat::Samples => "Samples",
            TimeFormat::Smpte24 => "SMPTE 24 fps",
            TimeFormat::Smpte25 => "SMPTE 25 fps",
            TimeFormat::Smpte2997Df => "SMPTE 29.97 fps Drop",
            TimeFormat::Smpte2997Ndf => "SMPTE 29.97 fps Non-Drop",
            TimeFormat::Smpte30 => "SMPTE 30 fps",
            TimeFormat::Smpte5994 => "SMPTE 59.94 fps",
            TimeFormat::Custom(_) => "Custom Frame Rate…",
            TimeFormat::Cd75 => "Compact Disc (mm:ss:ff, 75 fps)",
            TimeFormat::BarsBeats => "Bars and Beats",
        }
    }

    /// The menu text with the rate a custom format is set to.
    pub fn menu_with_rate(self) -> String {
        match self {
            TimeFormat::Custom(n) => format!("Custom Frame Rate ({n} fps)…"),
            other => other.menu().to_string(),
        }
    }

    pub fn from_name(name: &str) -> Option<TimeFormat> {
        let name = name.trim();
        // "smpte30" is how the 30 fps format was written before the other rates came.
        let name = if name == "smpte30" { "smpte_30" } else { name };
        TimeFormat::ALL.into_iter().find(|f| f.name() == name)
    }
}
