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

/// The language codes View > Language offers: a release build leaves out the pseudo-locale,
/// which is a developer's test language.
pub(super) fn languages(release: bool) -> Vec<&'static str> {
    i18n::language_codes().into_iter().filter(|c| !(release && *c == i18n::PSEUDO)).collect()
}
