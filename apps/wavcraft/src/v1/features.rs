//! Features ruled out of v1 and their build-level availability gates.

/// A feature of the window that v1 rules out. Its menu text is the entry a release build does not list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    /// The Multitrack menu, and its File entries (New Multitrack Session, the Session saves and open).
    Multitrack,
    /// View › CD Layout (and the Multitrack editor's View entry).
    CdLayout,
    /// The Video menu.
    Video,
    /// File › Batch Process….
    Batch,
    /// Edit › Mix Paste….
    MixPaste,
    /// Effects › Diagnostics…, and the DeClipper, DeClicker and Automatic Click Remover entries.
    Diagnostics,
    /// Third-party plugins in the Effects Rack: the Scan VST3 button and the slot picker's VST3 plugins.
    Plugins,
}

impl Feature {
    #[cfg(test)]
    pub const ALL: [Feature; 7] =
        [Feature::Multitrack, Feature::CdLayout, Feature::Video, Feature::Batch, Feature::MixPaste, Feature::Diagnostics, Feature::Plugins];

    /// The menu text the feature is listed under.
    pub const fn menu_text(self) -> &'static str {
        match self {
            Feature::Multitrack => "Multitrack",
            Feature::CdLayout => "CD Layout",
            Feature::Video => "Video",
            Feature::Batch => "Batch Process…",
            Feature::MixPaste => "Mix Paste…",
            Feature::Diagnostics => "Diagnostics…",
            Feature::Plugins => "VST3 plugins",
        }
    }
}

/// Whether a build offers `f`: a debug build offers every feature, a release build none of them.
pub fn offered_in(release: bool, _feature: Feature) -> bool {
    !release
}

/// Whether this build offers `f`.
pub fn offered(feature: Feature) -> bool {
    offered_in(super::RELEASE, feature)
}
