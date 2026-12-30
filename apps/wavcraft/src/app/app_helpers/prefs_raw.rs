//! Preference reset helper, raw-audio dialog state, and `IMPORT_RAW` parser.

use crate::app::*;

/// The one reset of the preferences on disk, for every path (the dialog's button, Shift at launch,
/// `--reset-preferences`, File › Restore Preference Defaults and `PREF reset`). The settings and
/// settings file in `dir` is moved aside as `.reset-N` (see `bundle::reset_preferences`). Custom
/// keyboard shortcuts are kept: `shortcuts.txt` and the active shortcut set are left as they are.
/// Returns what to say; an error leaves the files as they were.
pub(in crate::app) fn reset_preference_files(dir: &Path) -> Result<String, String> {
    let moved = bundle::reset_preferences(dir).map_err(|e| {
        log::warn!(target: "wavcraft", "could not reset the preferences in {}: {e}", dir.display());
        format!("could not reset the preferences: {e}")
    })?;
    if moved.is_empty() {
        return Ok("Preferences were already the defaults".to_string());
    }
    log::info!(target: "wavcraft", "preferences reset in {}: {}", dir.display(), moved.join(", "));
    Ok(format!("Preferences reset to their defaults; the old files were kept beside them as .reset-N ({})", moved.join(", ")))
}

/// The sample formats the Raw Data dialog offers.
pub(in crate::app) const RAW_CHOICES: [(&str, RawEncoding); 7] = [
    ("8-bit unsigned", RawEncoding::U8),
    ("8-bit signed", RawEncoding::S8),
    ("16-bit integer", RawEncoding::S16),
    ("24-bit integer", RawEncoding::S24),
    ("32-bit integer", RawEncoding::S32),
    ("32-bit float", RawEncoding::F32),
    ("64-bit float", RawEncoding::F64),
];

/// The Raw Data dialog's fields, as typed.
pub(in crate::app) struct RawDialog {
    pub(in crate::app) path: PathBuf,
    pub(in crate::app) rate: String,
    pub(in crate::app) channels: String,
    pub(in crate::app) encoding: usize,
    pub(in crate::app) big_endian: bool,
    pub(in crate::app) offset: String,
}

impl RawDialog {
    /// Construct a new instance.
    pub(in crate::app) fn new(path: PathBuf) -> RawDialog {
        RawDialog { path, rate: "44100".into(), channels: "2".into(), encoding: 2, big_endian: false, offset: "0".into() }
    }

    /// Validate and build a [`RawSpec`] from the typed dialog fields.
    pub(in crate::app) fn spec(&self) -> Result<RawSpec, String> {
        let rate = self.rate.trim().parse::<u32>().ok().filter(|r| (1..=wavcraft_core::io::RAW_MAX_RATE_HZ).contains(r));
        let channels = self.channels.trim().parse::<u16>().ok().filter(|c| (1..=wavcraft_core::io::RAW_MAX_CHANNELS).contains(c));
        let offset = self.offset.trim().parse::<u64>().ok();
        match (rate, channels, offset) {
            (Some(sample_rate), Some(channels), Some(offset)) => {
                Ok(RawSpec { sample_rate, channels, encoding: RAW_CHOICES[self.encoding].1, big_endian: self.big_endian, offset })
            }
            (None, ..) => Err(format!("the sample rate must be 1 to {} Hz", wavcraft_core::io::RAW_MAX_RATE_HZ)),
            (_, None, _) => Err(format!("channels must be 1 to {}", wavcraft_core::io::RAW_MAX_CHANNELS)),
            _ => Err("the start offset must be a whole number of bytes".to_string()),
        }
    }
}

/// `IMPORT_RAW <path> rate=<hz> ch=<n> fmt=<s16le|...> [offset=<bytes>]`: the path is everything
/// before the first ` key=` word, so it may hold spaces.
pub(in crate::app) fn parse_import_raw(rest: &str) -> Result<(PathBuf, RawSpec), String> {
    const USAGE: &str = "IMPORT_RAW <path> rate=<hz> ch=<n> fmt=<u8|s8|s16|s24|s32|f32|f64><le|be> [offset=<bytes>]";
    let words: Vec<&str> = rest.split_whitespace().collect();
    let first_key = words.iter().position(|w| w.contains('=')).ok_or(USAGE)?;
    let path = words[..first_key].join(" ");
    if path.is_empty() {
        return Err(USAGE.to_string());
    }
    let (mut rate, mut ch, mut fmt, mut offset) = (None, None, None, 0u64);
    for w in &words[first_key..] {
        let (k, v) = w.split_once('=').ok_or(USAGE)?;
        match k {
            "rate" => rate = v.parse::<u32>().ok(),
            "ch" => ch = v.parse::<u16>().ok(),
            "fmt" => fmt = RawEncoding::parse(v),
            "offset" => offset = v.parse::<u64>().map_err(|_| "offset must be a whole number of bytes".to_string())?,
            _ => return Err(format!("unknown field {k:?}; {USAGE}")),
        }
    }
    let (Some(sample_rate), Some(channels), Some((encoding, order))) = (rate, ch, fmt) else { return Err(USAGE.to_string()) };
    Ok((PathBuf::from(path), RawSpec { sample_rate, channels, encoding, big_endian: order.unwrap_or(false), offset }))
}

/// The History step an Up or Down key moves to from `cursor` among `len` steps (none at an end).
pub(in crate::app) fn history_arrow_target(cursor: usize, len: usize, down: bool) -> Option<usize> {
    if down { (cursor + 1 < len).then_some(cursor + 1) } else { cursor.checked_sub(1) }
}
