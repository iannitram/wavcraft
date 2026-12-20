//! Named choice enums and column selection types used by [`super::Settings`].

/// A preference that is one of a few named choices: `ALL`, `name`, `from_name`, `NAMES`.
macro_rules! choice {
    ($(#[$m:meta])* $name:ident { $($(#[$vm:meta])* $v:ident = $text:literal),+ $(,)? }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($(#[$vm])* $v),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$v),+];
            /// The choices as the settings file and `PREF` spell them, for messages.
            pub const NAMES: &'static str = concat!($($text, ", "),+);

            /// The setting's canonical name in the settings file and `PREF`.
            pub fn name(self) -> &'static str {
                match self { $($name::$v => $text),+ }
            }

            /// Parse a choice from its canonical settings name.
            pub fn from_name(s: &str) -> Option<$name> {
                $name::ALL.iter().copied().find(|c| c.name() == s)
            }
        }
    };
}

mod palette;
mod playback;

pub use self::palette::{SpecPalette, WaveColour};
pub use self::playback::{AutoScroll, MarkerColumns, SrcQuality};

choice! {
    /// The window function of the spectral display's FFT.
    SpecWindow {
        Hann = "hann",
        Hamming = "hamming",
        Blackman = "blackman",
        BlackmanHarris = "blackman-harris",
        Rectangular = "rectangular",
    }
}

choice! {
    /// Which edge Shift-click moves when it extends a selection.
    ExtendSelection {
        /// The edge nearest the click.
        Nearest = "nearest",
        /// The edge away from the anchor, so the anchor never moves.
        Anchor = "anchor",
    }
}

choice! {
    /// The interface theme.
    Theme {
        /// Follow the operating system (dark when it can't say).
        System = "system",
        Light = "light",
        Dark = "dark",
        /// Modern dark charcoal chrome with deep canvas and emerald waveform.
        Charcoal = "charcoal",
        /// Retro neutral-gray desktop chrome with pure black canvas and phosphor green waveform.
        Classic = "classic",
    }
}

choice! {
    /// Overall window panel arrangement.
    LayoutStyle {
        /// Three-zone dock layout (left, right, bottom).
        Standard = "standard",
        /// Two-pane workbench layout: left column, full-width Editor/Mixer, integrated
        /// transport/timecode/zoom strip, and side-by-side Levels + Selection/View bottom strip.
        Workbench = "workbench",
    }
}

choice! {
    /// Accent colour for active tabs, toolbar buttons, playhead cap, and highlights.
    UiAccent {
        Blue = "blue",
        Green = "green",
    }
}

choice! {
    /// Which editor view opens when launched without a file argument.
    StartupView {
        Waveform = "waveform",
        Multitrack = "multitrack",
    }
}

choice! {
    /// The interface's face: the studio or the podcast.
    Face {
        /// The studio's look (the default).
        Studio = "studio",
        Podcast = "podcast",
    }
}
