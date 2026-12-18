//! Recording arguments, limits, folder resolution, and macOS microphone permission messages.

use std::path::{Path, PathBuf};

use wavcraft_core::doc::rec_edit::{RecMode, RecTarget};
use wavcraft_core::record::RecFormat;

/// A limit on a take's length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Max {
    Secs(u64),
    Frames(u64),
}

impl std::fmt::Display for Max {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Max::Secs(s) => write!(f, "{s} s"),
            Max::Frames(n) => write!(f, "{n} frames"),
        }
    }
}

/// What a start asks for beyond the format (C028).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartOpts {
    /// Stop by itself after this many seconds of recorded audio.
    pub max_secs: Option<u64>,
    /// Wait this many seconds before starting.
    pub delay_secs: Option<u64>,
    /// `mode=insert|replace|punch`: record into the open document instead of into a new file
    /// (C026, C027).
    pub mode: Option<RecMode>,
    /// `channel=L|R|both`: which channels of the document get the take (C030).
    pub target: Option<RecTarget>,
    /// `preroll=<ms>`: how long a punch-in plays before the selection (default 2000).
    pub preroll_ms: Option<u64>,
    /// `monitor=1|0`: hear the input through the output during this take, whatever the
    /// preference says (C025).
    pub monitor: Option<bool>,
}

/// How long a punch-in plays before the selection, unless `preroll=` says otherwise.
pub const DEFAULT_PREROLL_MS: u64 = 2000;

/// `1`/`on`/`true`/`yes` and `0`/`off`/`false`/`no`.
pub fn parse_flag(v: &str) -> Option<bool> {
    match v {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// Split `max=<s>`, `in=<s>`, `at=<unix s>`, `mode=`, `channel=` and `preroll=<ms>` off a `RECORD start` argument line; the rest is
/// the format's arguments. `now_unix` turns `at=` into a delay.
pub fn parse_start_args(args: &str, now_unix: u64) -> Result<(RecFormat, StartOpts), String> {
    let (mut opts, mut rest) = (StartOpts::default(), Vec::new());
    for w in args.split_whitespace() {
        let num = |v: &str| v.parse::<u64>().map_err(|_| format!("{w:?}: expected a whole number of seconds"));
        match w.split_once('=') {
            Some(("max", v)) => opts.max_secs = Some(num(v)?).filter(|m| *m > 0).ok_or("max=0: a take needs at least a second")?.into(),
            Some(("in", v)) => opts.delay_secs = Some(num(v)?),
            Some(("mode", v)) => opts.mode = Some(RecMode::parse(v).ok_or_else(|| format!("{w:?}: expected mode=insert, replace or punch"))?),
            Some(("channel", v)) => opts.target = Some(RecTarget::parse(v).ok_or_else(|| format!("{w:?}: expected channel=L, R or both"))?),
            Some(("preroll", v)) => opts.preroll_ms = Some(num(v)?),
            Some(("monitor", v)) => opts.monitor = Some(parse_flag(v).ok_or_else(|| format!("{w:?}: expected monitor=1 or monitor=0"))?),
            Some(("at", v)) => opts.delay_secs = Some(num(v)?.saturating_sub(now_unix)),
            _ => rest.push(w),
        }
    }
    if opts.mode.is_none() && (opts.target.is_some() || opts.preroll_ms.is_some()) {
        return Err("channel= and preroll= go with mode=insert, replace or punch".to_string());
    }
    if opts.mode.is_some() && (opts.delay_secs.is_some() || opts.max_secs.is_some()) {
        return Err("mode= cannot be combined with in=, at= or max=".to_string());
    }
    Ok((RecFormat::parse_args(&rest.join(" "))?, opts))
}

/// The folder takes go in: `WAVCRAFT_RECORD_DIR`, else the `recordings_folder` preference, else
/// `WavCraft Recordings` in the system's audio (or documents, or home) folder.
pub fn record_dir(preference: Option<&Path>) -> Result<PathBuf, String> {
    let env = std::env::var_os("WAVCRAFT_RECORD_DIR").filter(|d| !d.is_empty()).map(PathBuf::from);
    let default = dirs::audio_dir().or_else(dirs::document_dir).or_else(dirs::home_dir).map(|d| d.join("WavCraft Recordings"));
    record_dir_from(env, preference, default)
}

/// The order of the recordings folder, as data: `env`, else `preference`, else `system_default`.
/// Nothing is read from the file system or the environment here.
pub fn record_dir_from(env: Option<PathBuf>, preference: Option<&Path>, system_default: Option<PathBuf>) -> Result<PathBuf, String> {
    env.or_else(|| preference.map(Path::to_path_buf))
        .or(system_default)
        .ok_or_else(|| "no folder for recordings: set WAVCRAFT_RECORD_DIR or choose one in Preferences".to_string())
}

/// What to do about a microphone that macOS blocks (the privacy setting).
const MIC_PERMISSION: &str =
    "macOS may be blocking the microphone. Allow WavCraft in System Settings > Privacy & Security > Microphone, then record again.";

/// The hint for a take that is silent on macOS, where the microphone is often blocked by the
/// privacy setting. `frames` and `rate` say how much audio has arrived and `peak_so_far` is the
/// loudest sample so far. Returns the hint once at least two seconds have arrived and every
/// sample has been exact zero; otherwise `None`. A rate of 0 is never a hint.
pub fn mic_blocked_hint(os: &str, frames: u64, rate: u32, peak_so_far: f32) -> Option<String> {
    if os != "macos" || rate == 0 || frames < 2 * u64::from(rate) || peak_so_far != 0.0 {
        return None;
    }
    Some(format!("No sound is coming in. {MIC_PERMISSION}"))
}

/// The text of an error from opening the input. On macOS the permission is named after it, since
/// a blocked microphone often fails to open; elsewhere the error is returned unchanged.
pub fn open_error_text(os: &str, err: &str) -> String {
    if os != "macos" {
        return err.to_string();
    }
    format!("{err}. {MIC_PERMISSION}")
}
