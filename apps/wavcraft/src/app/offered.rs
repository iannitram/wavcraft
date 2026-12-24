//! The Preferences pages and languages a build lists.

use wavcraft_core::i18n;

use super::PrefPage;
use crate::v1::{self, Feature};

/// `pages` in their order, without those a release build leaves out: the pages of features v1
/// rules out, and the two that have no settings yet.
pub(super) fn pref_pages(pages: &[PrefPage], release: bool) -> Vec<PrefPage> {
    let listed = |p: &PrefPage| match p {
        PrefPage::Multitrack | PrefPage::MultitrackClips => v1::offered_in(release, Feature::Multitrack),
        PrefPage::Video => v1::offered_in(release, Feature::Video),
        PrefPage::ControlSurface | PrefPage::Effects => !release,
        _ => true,
    };
    pages.iter().copied().filter(listed).collect()
}

/// Whether View offers a choice of editor: a build with neither Multitrack nor CD Layout has one
/// editor only, and no radio for it.
pub(super) fn editor_choice(release: bool) -> bool {
    v1::offered_in(release, Feature::Multitrack) || v1::offered_in(release, Feature::CdLayout)
}

/// The language codes View > Language offers: a release build leaves out the pseudo-locale,
/// which is a developer's test language.
pub(super) fn languages(release: bool) -> Vec<&'static str> {
    i18n::language_codes().into_iter().filter(|c| !(release && *c == i18n::PSEUDO)).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_release_build_offers_no_choice_of_editor() {
        assert!(super::editor_choice(false));
        assert!(!super::editor_choice(true));
    }
}
