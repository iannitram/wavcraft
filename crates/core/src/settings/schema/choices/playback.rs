//! Sample rate conversion quality, auto-scroll, and marker column choices.

/// Sample rate conversion quality (the default for conversions that don't ask for one).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrcQuality {
    Low,
    Medium,
    High,
    Best,
}

impl SrcQuality {
    pub const ALL: [SrcQuality; 4] = [SrcQuality::Low, SrcQuality::Medium, SrcQuality::High, SrcQuality::Best];

    /// The setting's canonical name in the settings file and `PREF`.
    pub fn name(self) -> &'static str {
        match self {
            SrcQuality::Low => "low",
            SrcQuality::Medium => "medium",
            SrcQuality::High => "high",
            SrcQuality::Best => "best",
        }
    }

    /// Parse a conversion quality from its canonical settings name.
    pub fn from_name(s: &str) -> Option<SrcQuality> {
        SrcQuality::ALL.into_iter().find(|q| q.name() == s)
    }
}

/// How the view follows the playhead while playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoScroll {
    /// Jump a page when the playhead reaches the edge.
    Pagewise,
    /// Keep the playhead in the middle.
    Centred,
    Off,
}

impl AutoScroll {
    pub const ALL: [AutoScroll; 3] = [AutoScroll::Pagewise, AutoScroll::Centred, AutoScroll::Off];

    /// The setting's canonical name in the settings file and `PREF`.
    pub fn name(self) -> &'static str {
        match self {
            AutoScroll::Pagewise => "pagewise",
            AutoScroll::Centred => "centred",
            AutoScroll::Off => "off",
        }
    }

    /// Parse an auto-scroll mode from its canonical settings name.
    pub fn from_name(s: &str) -> Option<AutoScroll> {
        AutoScroll::ALL.into_iter().find(|a| a.name() == s)
    }
}

/// Which columns the Markers panel shows besides the name (A181).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkerColumns {
    pub start: bool,
    pub end: bool,
    pub duration: bool,
    pub kind: bool,
    pub description: bool,
}

impl MarkerColumns {
    /// The columns' settings names, in display order.
    pub const NAMES: [&'static str; 5] = ["start", "end", "duration", "type", "description"];

    /// Return whether column `i` (in [`Self::NAMES`] order) is visible.
    pub fn get(&self, i: usize) -> bool {
        [self.start, self.end, self.duration, self.kind, self.description].get(i).copied().unwrap_or(false)
    }

    /// Enable or disable column `i` (in [`Self::NAMES`] order).
    pub fn set(&mut self, i: usize, on: bool) {
        match i {
            0 => self.start = on,
            1 => self.end = on,
            2 => self.duration = on,
            3 => self.kind = on,
            4 => self.description = on,
            _ => {}
        }
    }

    /// `start,end,duration,type` style list of the columns that are on.
    pub fn to_list(&self) -> String {
        (0..Self::NAMES.len()).filter(|&i| self.get(i)).map(|i| Self::NAMES[i]).collect::<Vec<_>>().join(",")
    }

    /// The columns named in `list` (unknown names are ignored).
    pub fn from_list(list: &str) -> MarkerColumns {
        let mut c = MarkerColumns { start: false, end: false, duration: false, kind: false, description: false };
        for name in list.split(',').map(str::trim) {
            if let Some(i) = Self::NAMES.iter().position(|n| *n == name) {
                c.set(i, true);
            }
        }
        c
    }
}

impl Default for MarkerColumns {
    /// Default marker columns: everything except `description`.
    fn default() -> Self {
        MarkerColumns { start: true, end: true, duration: true, kind: true, description: false }
    }
}
