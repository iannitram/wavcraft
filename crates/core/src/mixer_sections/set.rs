use super::MixerSection;

/// Which mixer sections are shown. The default shows all four.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixerSections {
    pub(super) shown: u8,
}

impl Default for MixerSections {
    fn default() -> Self {
        MixerSections::all_shown()
    }
}

impl MixerSections {
    /// All four sections shown.
    pub fn all_shown() -> MixerSections {
        MixerSections { shown: 0b1111 }
    }

    /// No section shown.
    pub fn none_shown() -> MixerSections {
        MixerSections { shown: 0 }
    }

    /// Whether this section is shown.
    pub fn is_shown(self, section: MixerSection) -> bool {
        self.shown & section.bit() != 0
    }

    /// Show or hide one section. Setting a state it already has changes nothing.
    pub fn set_shown(&mut self, section: MixerSection, on: bool) {
        if on {
            self.shown |= section.bit();
        } else {
            self.shown &= !section.bit();
        }
    }

    /// Flip one section and return its new state (true = now shown).
    pub fn toggle(&mut self, section: MixerSection) -> bool {
        let on = !self.is_shown(section);
        self.set_shown(section, on);
        on
    }

    /// How many sections are shown (0 to 4).
    pub fn shown_count(self) -> usize {
        MixerSection::ALL.into_iter().filter(|s| self.is_shown(*s)).count()
    }

    /// The shown sections, in the fixed order of [`MixerSection::ALL`].
    pub fn shown(self) -> Vec<MixerSection> {
        MixerSection::ALL.into_iter().filter(|s| self.is_shown(*s)).collect()
    }
}
