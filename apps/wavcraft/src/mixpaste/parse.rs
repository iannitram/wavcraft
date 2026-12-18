//! Control-line parser and file-clip loader for Edit › Mix Paste.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use wavcraft_core::doc::edit::{self, ChannelMask, Clip, MixMode, MixOptions};
use wavcraft_core::io::OpenOptions;

/// What a Mix Paste asked for: the settings and where the audio comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub opts: MixOptions,
    /// `None`: the clipboard.
    pub file: Option<PathBuf>,
}

/// Parse `mode=overlap copied=100 existing=50 loops=2 invert=1 fade=5 [file=<path>]`. `copied` and
/// `existing` take one percent, or one per channel (`100,50`); `fade` is the edge crossfade in
/// milliseconds. `file=` takes the rest of the line, so a path may hold spaces; put it last.
pub fn parse(rest: &str) -> Result<Request, String> {
    const USAGE: &str = "MIXPASTE mode=insert|overlap|overwrite|modulate [copied=<pct>[,<pct>]] [existing=<pct>[,<pct>]] [invert=0|1] [fade=<ms>] [loops=<n>] [file=<path>]";
    let (head, file) = match rest.find("file=") {
        Some(i) => (&rest[..i], Some(PathBuf::from(rest[i + 5..].trim()))),
        None => (rest, None),
    };
    let mut opts = MixOptions::new(MixMode::Insert);
    let pcts = |v: &str| -> Result<Vec<f64>, String> {
        v.split(',')
            .map(|p| p.trim().parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).ok_or_else(|| format!("bad percent {p:?}")))
            .collect()
    };
    for kv in head.split_whitespace() {
        let (k, v) = kv.split_once('=').ok_or_else(|| USAGE.to_string())?;
        match k {
            "mode" => opts.mode = MixMode::parse(v).ok_or_else(|| format!("unknown mode {v:?}"))?,
            "copied" => opts.copied_pct = pcts(v)?,
            "existing" => opts.existing_pct = pcts(v)?,
            "invert" => opts.invert = matches!(v, "1" | "true" | "yes"),
            "fade" => {
                opts.crossfade = Duration::from_secs_f64(v.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0).ok_or("bad fade")? / 1000.0)
            }
            "loops" => opts.loops = v.parse::<u32>().ok().filter(|n| *n >= 1).ok_or("loops must be 1 or more")?,
            _ => return Err(USAGE.to_string()),
        }
    }
    if matches!(file, Some(ref p) if p.as_os_str().is_empty()) {
        return Err("file= needs a path".to_string());
    }
    Ok(Request { opts, file })
}

/// Open `path` with the normal streamed open into its own session store and take all of it as a
/// clip (pieces only; Mix Paste streams it into the document's store).
pub fn clip_from_file(path: &Path, sessions_root: &Path) -> Result<Clip, String> {
    let opts = OpenOptions { sessions_root: Some(sessions_root.to_path_buf()), ..OpenOptions::default() };
    let state = wavcraft_core::io::open(path, &opts, &mut |_| {}, &AtomicBool::new(false)).map_err(|e| e.to_string())?;
    edit::copy(&state, 0..state.len_frames(), ChannelMask::ALL).map_err(|e| e.to_string())
}
