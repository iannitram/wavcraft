/// One group of rows on a mixer strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixerSection {
    Eq,
    Effects,
    Sends,
    Io,
}

impl MixerSection {
    /// Every section, in the fixed order used for drawing and for the text form.
    pub const ALL: [MixerSection; 4] = [MixerSection::Eq, MixerSection::Effects, MixerSection::Sends, MixerSection::Io];

    /// The short lower-case id used in the text form.
    pub fn id(self) -> &'static str {
        match self {
            MixerSection::Eq => "eq",
            MixerSection::Effects => "effects",
            MixerSection::Sends => "sends",
            MixerSection::Io => "io",
        }
    }

    /// The name shown on the menu.
    pub fn label(self) -> &'static str {
        match self {
            MixerSection::Eq => "EQ",
            MixerSection::Effects => "Effects",
            MixerSection::Sends => "Sends",
            MixerSection::Io => "I/O",
        }
    }

    /// The section with this id (any case, spaces around it ignored), or `None`.
    pub fn from_id(text: &str) -> Option<MixerSection> {
        let t = text.trim();
        MixerSection::ALL.into_iter().find(|s| s.id().eq_ignore_ascii_case(t))
    }

    pub(super) fn bit(self) -> u8 {
        match self {
            MixerSection::Eq => 1,
            MixerSection::Effects => 2,
            MixerSection::Sends => 4,
            MixerSection::Io => 8,
        }
    }
}
