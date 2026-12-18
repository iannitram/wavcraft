use wavcraft_core::convert::{ConvertSettings, Quality};
use wavcraft_core::dither::{DEFAULT_SEED, DitherSettings, DitherType, Shaping};
use wavcraft_core::save::SampleType;
use wavcraft_core::settings::Settings;

/// Rates offered in the list; any other whole number can be typed.
pub(super) const RATES: [u32; 11] = [8_000, 11_025, 16_000, 22_050, 32_000, 44_100, 48_000, 88_200, 96_000, 176_400, 192_000];

/// The dither types offered when Dithering is ticked; Triangular is first and is the default.
pub(super) const DITHER_TYPES: [DitherType; 2] = [DitherType::Triangular, DitherType::Rectangular];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Chans {
    Keep,
    Mono,
    Stereo,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bits {
    Keep,
    B16,
    B24,
    F32,
}

/// What the person did this frame.
pub enum Outcome {
    Open,
    Cancel,
    Apply(ConvertSettings),
}

/// The Convert Sample Type dialog's state.
pub struct ConvertDialog {
    pub(super) rate: String,
    pub(super) chans: Chans,
    /// Percent of each source channel in a mix to mono.
    pub(super) mix: Vec<f32>,
    pub(super) bits: Bits,
    /// The Dithering checkbox: off by default.
    pub(super) dithering: bool,
    /// The Dither Type combo, used only while `dithering` is on.
    pub(super) dither_type: DitherType,
    pub(super) shaping: Shaping,
    /// The seed of the dither noise; kept from a loaded preset so it is written back out unchanged.
    pub(super) seed: u64,
    pub(super) quality: Quality,
    pub(super) preset_name: String,
    pub(super) message: Option<String>,
    pub(super) src_rate: u32,
    pub(super) src_channels: usize,
}

impl ConvertDialog {
    pub fn new(src_rate: u32, src_channels: usize) -> ConvertDialog {
        ConvertDialog {
            rate: src_rate.to_string(),
            chans: Chans::Keep,
            mix: vec![100.0 / src_channels.max(1) as f32; src_channels],
            bits: Bits::Keep,
            dithering: false,
            dither_type: DitherType::Triangular,
            shaping: Shaping::None,
            seed: DEFAULT_SEED,
            quality: Quality::default(),
            preset_name: String::new(),
            message: None,
            src_rate,
            src_channels,
        }
    }

    /// Fill the dither controls from the settings the app keeps (the dialog opens with them).
    pub fn restore(&mut self, s: &Settings) {
        self.dithering = s.dither;
        self.dither_type = match s.dither_type {
            DitherType::None => DitherType::Triangular,
            t => t,
        };
        self.shaping = s.dither_shaping;
    }

    /// Write the dither controls into the settings (OK). Cancel never calls this.
    pub fn remember(&self, s: &mut Settings) {
        s.dither = self.dithering;
        s.dither_type = self.dither_type;
        s.dither_shaping = self.shaping;
    }

    /// Fill the controls from `s`.
    pub(super) fn load(&mut self, s: &ConvertSettings) {
        self.rate = s.rate.unwrap_or(self.src_rate).to_string();
        self.chans = match s.channels {
            None => Chans::Keep,
            Some(1) => Chans::Mono,
            Some(_) => Chans::Stereo,
        };
        if s.mix_pct.len() == self.src_channels {
            self.mix = s.mix_pct.clone();
        }
        self.bits = match s.bits {
            None => Bits::Keep,
            Some(SampleType::Int16) => Bits::B16,
            Some(SampleType::Int24) => Bits::B24,
            Some(SampleType::Int32 | SampleType::Float32 | SampleType::Float64) => Bits::F32,
        };
        let d = s.dither.unwrap_or_default();
        self.dithering = d.dither != DitherType::None;
        self.dither_type = if d.dither == DitherType::None { DitherType::Triangular } else { d.dither };
        self.shaping = d.shaping;
        self.seed = d.seed;
        self.quality = s.quality;
    }

    /// The settings the controls describe, or why they can't be used.
    pub(super) fn settings(&self) -> Result<ConvertSettings, String> {
        let rate: u32 = self.rate.trim().parse().map_err(|_| "Sample rate: type a whole number of Hz".to_string())?;
        let channels = match self.chans {
            Chans::Keep => None,
            Chans::Mono => Some(1),
            Chans::Stereo => Some(2),
        };
        let bits = match self.bits {
            Bits::Keep => None,
            Bits::B16 => Some(SampleType::Int16),
            Bits::B24 => Some(SampleType::Int24),
            Bits::F32 => Some(SampleType::Float32),
        };
        let mix_pct = if self.chans == Chans::Mono && self.src_channels > 1 { self.mix.clone() } else { Vec::new() };
        Ok(ConvertSettings {
            rate: (rate != self.src_rate).then_some(rate),
            channels,
            mix_pct,
            bits,
            dither: Some(DitherSettings {
                dither: if self.dithering { self.dither_type } else { DitherType::None },
                shaping: self.shaping,
                seed: self.seed,
            }),
            quality: self.quality,
        })
    }
}
