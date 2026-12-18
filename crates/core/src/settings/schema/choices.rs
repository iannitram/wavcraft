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

            pub fn name(self) -> &'static str {
                match self { $($name::$v => $text),+ }
            }

            pub fn from_name(s: &str) -> Option<$name> {
                $name::ALL.iter().copied().find(|c| c.name() == s)
            }
        }
    };
}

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

choice! {
    /// The spectrogram's colour ramp (quiet to loud); the stops are in [`crate::appearance`].
    SpecPalette {
        /// Black through violet and orange to pale yellow.
        Ember = "ember",
        /// Black through deep blue and teal to ice white.
        Glacier = "glacier",
        /// Black to white.
        Mono = "mono",
        /// Black through dark green to pale lime.
        Forest = "forest",
        /// Navy through plum and rose to cream.
        Dusk = "dusk",
    }
}

choice! {
    /// The waveform colour, from a small palette.
    WaveColour {
        Green = "green",
        Blue = "blue",
        Amber = "amber",
        Rose = "rose",
        Cyan = "cyan",
        White = "white",
    }
}

impl WaveColour {
    /// The colour as red, green, blue.
    pub fn rgb(self) -> [u8; 3] {
        match self {
            WaveColour::Green => [64, 200, 140],
            WaveColour::Blue => [90, 150, 240],
            WaveColour::Amber => [235, 170, 60],
            WaveColour::Rose => [230, 100, 140],
            WaveColour::Cyan => [70, 200, 215],
            WaveColour::White => [235, 235, 235],
        }
    }
}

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

    pub fn name(self) -> &'static str {
        match self {
            SrcQuality::Low => "low",
            SrcQuality::Medium => "medium",
            SrcQuality::High => "high",
            SrcQuality::Best => "best",
        }
    }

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

    pub fn name(self) -> &'static str {
        match self {
            AutoScroll::Pagewise => "pagewise",
            AutoScroll::Centred => "centred",
            AutoScroll::Off => "off",
        }
    }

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

    pub fn get(&self, i: usize) -> bool {
        [self.start, self.end, self.duration, self.kind, self.description].get(i).copied().unwrap_or(false)
    }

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
    fn default() -> Self {
        MarkerColumns { start: true, end: true, duration: true, kind: true, description: false }
    }
}
