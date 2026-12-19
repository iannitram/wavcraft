//! Take length limits, start options, and `RECORD start` argument parsing.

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
