//! Spectrogram colour palettes and waveform colour choices.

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
