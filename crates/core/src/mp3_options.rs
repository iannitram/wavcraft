//! MP3 export options and the check that a sample rate, channel count and options can be
//! encoded as MP3. Pure: no file, no encoder. The bitrates and rates are the MP3 values the
//! encoder in `craft-mp3` takes; non-MP3 document rates are resampled to a matching MPEG-1 rate
//! during export; the channel rule is the v1 decision (mono or stereo only).

/// The bitrates an MP3 export may use, in kbps.
pub const MP3_BITRATES: [u32; 14] = [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];

/// The bitrate a new MP3 export starts with, in kbps.
pub const MP3_DEFAULT_BITRATE: u32 = 192;

/// The choices for an MP3 export: the bitrate in kbps, and whether to mix down to mono.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mp3Options {
    pub bitrate_kbps: u32,
    pub mono: bool,
}

impl Default for Mp3Options {
    fn default() -> Self {
        Self { bitrate_kbps: MP3_DEFAULT_BITRATE, mono: false }
    }
}

/// The MPEG-1 Layer III sample rate an MP3 export writes for a document at `rate` Hz (`None` when
/// `rate` is zero). Native MP3 rates (`32000`, `44100`, `48000` Hz) stay unchanged; integer
/// multiples or divisors (such as `88200 -> 44100` or `96000 -> 48000`) map to their exact family
/// rate; any other non-zero rate picks the nearest MPEG-1 rate.
pub fn mp3_target_rate(rate: u32) -> Option<u32> {
    if rate == 0 {
        return None;
    }
    if matches!(rate, 32_000 | 44_100 | 48_000) {
        return Some(rate);
    }
    if rate.is_multiple_of(44_100) || 44_100_u32.is_multiple_of(rate) {
        return Some(44_100);
    }
    if rate <= 32_000 && 32_000_u32.is_multiple_of(rate) {
        return Some(32_000);
    }
    if rate.is_multiple_of(48_000) || 48_000_u32.is_multiple_of(rate) {
        return Some(48_000);
    }
    if rate < 38_050 {
        Some(32_000)
    } else if rate < 46_050 {
        Some(44_100)
    } else {
        Some(48_000)
    }
}

/// Checks that a source of `rate` Hz and `channels` channels can be exported as MP3 with
/// `options`. Gives the channel count the file will have (1 when `mono` is set, else the
/// source's), or the reason it cannot be exported.
pub fn mp3_check(rate: u32, channels: u16, options: Mp3Options) -> Result<u16, String> {
    if mp3_target_rate(rate).is_none() {
        return Err("MP3 cannot export a 0 Hz document".to_string());
    }
    if channels != 1 && channels != 2 {
        return Err(format!("MP3 export takes mono or stereo; this has {channels} channels"));
    }
    if !MP3_BITRATES.contains(&options.bitrate_kbps) {
        return Err(format!("{} kbps is not an MP3 bitrate; choose one of {:?}", options.bitrate_kbps, MP3_BITRATES));
    }
    Ok(if options.mono { 1 } else { channels })
}
