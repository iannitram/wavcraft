//! Conversion quality, settings parsing/formatting, and validation helpers.

use soundcraft_audio_io::SampleFormat;

use crate::dither::{DEFAULT_SEED, DitherSettings, DitherType, Shaping};
use crate::doc::edit::EditError;
use crate::io::MAX_SAMPLE_RATE_HZ;
use crate::save::SampleType;

/// How good the resampling is, and how slow. All four are free of audible aliasing in normal use;
/// the higher ones keep more of the top octave and reject more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quality {
    Draft,
    Normal,
    #[default]
    High,
    Best,
}

impl Quality {
    pub const ALL: [Quality; 4] = [Quality::Draft, Quality::Normal, Quality::High, Quality::Best];

    pub fn name(self) -> &'static str {
        match self {
            Quality::Draft => "draft",
            Quality::Normal => "normal",
            Quality::High => "high",
            Quality::Best => "best",
        }
    }

    pub fn parse(s: &str) -> Option<Quality> {
        Quality::ALL.into_iter().find(|q| q.name().eq_ignore_ascii_case(s.trim()))
    }

    /// Sinc lobes (zero crossings) on each side of the centre, in units of the lower rate.
    pub(super) fn lobes(self) -> f64 {
        match self {
            Quality::Draft => 8.0,
            Quality::Normal => 16.0,
            Quality::High => 32.0,
            Quality::Best => 64.0,
        }
    }

    /// Kaiser window shape: higher rejects more and widens the transition.
    pub(super) fn beta(self) -> f64 {
        match self {
            Quality::Draft => 6.0,
            Quality::Normal => 8.0,
            Quality::High => 9.5,
            Quality::Best => 11.0,
        }
    }

    /// Where the low-pass sits, as a share of the lower Nyquist frequency.
    pub(super) fn rolloff(self) -> f64 {
        match self {
            Quality::Draft => 0.90,
            Quality::Normal => 0.94,
            Quality::High => 0.96,
            Quality::Best => 0.98,
        }
    }

    /// Fractional offsets tabulated per input frame.
    pub(super) fn phases(self) -> usize {
        match self {
            Quality::Draft => 128,
            Quality::Normal => 256,
            Quality::High => 512,
            Quality::Best => 1024,
        }
    }
}

/// What to change. `None` keeps the document's own value.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConvertSettings {
    /// New sample rate in Hz.
    pub rate: Option<u32>,
    /// New channel count.
    pub channels: Option<u16>,
    /// Percent of each source channel in a mix to one channel; empty is equal shares.
    pub mix_pct: Vec<f32>,
    /// The sample type a save will use.
    pub bits: Option<SampleType>,
    /// Dither and noise shaping a save uses when it reduces the depth; `None` keeps the
    /// document's own (off for a file just opened).
    pub dither: Option<DitherSettings>,
    pub quality: Quality,
}

impl ConvertSettings {
    /// Settings from `key=value` words: `rate=44100 channels=1 bits=16 quality=high mix=50,50`.
    /// `bits` is 16, 24 or 32 (32-bit float); `mix` is finite percent values per source channel.
    pub fn parse(text: &str) -> Result<ConvertSettings, String> {
        let mut s = ConvertSettings::default();
        let mut dither: Option<DitherSettings> = None;
        for word in text.split_whitespace() {
            let (k, v) = word.split_once('=').ok_or_else(|| format!("{word:?} is not key=value"))?;
            match k {
                "rate" => s.rate = Some(v.parse().map_err(|_| format!("rate={v}: not a number of Hz"))?),
                "channels" => s.channels = Some(v.parse().map_err(|_| format!("channels={v}: not a number"))?),
                "bits" => {
                    s.bits = Some(match v {
                        "16" => SampleType::Int16,
                        "24" => SampleType::Int24,
                        "32" | "32f" | "float" => SampleType::Float32,
                        "64" | "64f" | "double" => SampleType::Float64,
                        _ => return Err(format!("bits={v}: use 16, 24 or 32 (32-bit float)")),
                    })
                }
                "dither" => {
                    dither.get_or_insert_with(DitherSettings::default).dither =
                        DitherType::parse(v).ok_or_else(|| format!("dither={v}: use none, triangular (tpdf) or rectangular"))?
                }
                "shaping" => {
                    dither.get_or_insert_with(DitherSettings::default).shaping =
                        Shaping::parse(v).ok_or_else(|| format!("shaping={v}: use none, light or strong"))?
                }
                "seed" => dither.get_or_insert_with(DitherSettings::default).seed = v.parse().map_err(|_| format!("seed={v}: not a number"))?,
                "quality" => s.quality = Quality::parse(v).ok_or_else(|| format!("quality={v}: use draft, normal, high or best"))?,
                "mix" => {
                    s.mix_pct = v
                        .split(',')
                        .map(|p| p.parse::<f32>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("mix={v}: percentages separated by commas")))
                        .collect::<Result<_, _>>()?
                }
                _ => return Err(format!("unknown setting {k:?}")),
            }
        }
        s.dither = dither;
        Ok(s)
    }

    /// The settings as [`parse`](Self::parse) reads them.
    pub fn to_text(&self) -> String {
        let mut parts = Vec::new();
        if let Some(r) = self.rate {
            parts.push(format!("rate={r}"));
        }
        if let Some(c) = self.channels {
            parts.push(format!("channels={c}"));
        }
        if let Some(b) = self.bits {
            parts.push(format!("bits={}", bits_word(b)));
        }
        if let Some(d) = self.dither {
            parts.push(format!("dither={}", d.dither.name()));
            parts.push(format!("shaping={}", d.shaping.name()));
            if d.seed != DEFAULT_SEED {
                parts.push(format!("seed={}", d.seed));
            }
        }
        parts.push(format!("quality={}", self.quality.name()));
        if !self.mix_pct.is_empty() {
            parts.push(format!("mix={}", self.mix_pct.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",")));
        }
        parts.join(" ")
    }
}

fn bits_word(t: SampleType) -> &'static str {
    match t {
        SampleType::Int16 => "16",
        SampleType::Int24 => "24",
        SampleType::Int32 | SampleType::Float32 => "32",
        SampleType::Float64 => "64",
    }
}

/// The sample format a save of `t` reads back from a [`crate::doc::SourceFormat`] (32-bit integer
/// saves as float, so it is stored as float).
pub(super) fn format_for(t: SampleType) -> SampleFormat {
    match t {
        SampleType::Int16 => SampleFormat::Int16,
        SampleType::Int24 => SampleFormat::Int24,
        SampleType::Int32 | SampleType::Float32 => SampleFormat::Float32,
        SampleType::Float64 => SampleFormat::Float64,
    }
}

pub(super) fn unsupported(why: impl Into<String>) -> EditError {
    EditError::Unsupported(why.into())
}

pub(super) fn check_rate(rate: u32) -> Result<(), EditError> {
    if rate == 0 || rate > MAX_SAMPLE_RATE_HZ {
        return Err(unsupported(format!("{rate} Hz is not a usable sample rate (1 to {MAX_SAMPLE_RATE_HZ})")));
    }
    Ok(())
}
