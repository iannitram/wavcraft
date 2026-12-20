//! Public batch job types, operation parsing, and output file naming.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::save::SampleType;

/// One step of the chain, applied in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Scale so the file's loudest sample (at this point in the chain) is `target_db` dBFS.
    /// A silent file is left as it is.
    NormalizePeak { target_db: f64 },
    /// Plain gain in dB.
    Gain { db: f64 },
    /// Mix all channels down to one (the mean).
    ToMono,
}

impl Op {
    /// "normalize peak=-1", "gain db=3", "mono".
    pub fn describe(&self) -> String {
        match self {
            Op::NormalizePeak { target_db } => format!("normalize peak={target_db}"),
            Op::Gain { db } => format!("gain db={db}"),
            Op::ToMono => "mono".to_string(),
        }
    }

    /// Parse the words after `op`: `normalize peak=-1`, `gain db=3`, `mono`.
    pub fn parse(words: &str) -> Result<Op, String> {
        let mut it = words.split_whitespace();
        let name = it.next().ok_or("an operation name: normalize, gain or mono")?;
        let arg = |key: &str, it: &mut std::str::SplitWhitespace<'_>| -> Result<f64, String> {
            let w = it.next().ok_or(format!("{name} needs {key}=<dB>"))?;
            let v = w.strip_prefix(key).and_then(|v| v.strip_prefix('=')).ok_or(format!("{name} needs {key}=<dB>"))?;
            v.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or(format!("{key} is not a number: {v}"))
        };
        match name {
            "normalize" => {
                let target_db = arg("peak", &mut it)?;
                if target_db > 0.0 {
                    return Err("peak must be 0 dBFS or below".to_string());
                }
                Ok(Op::NormalizePeak { target_db })
            }
            "gain" => Ok(Op::Gain { db: arg("db", &mut it)? }),
            "mono" => Ok(Op::ToMono),
            other => Err(format!("no operation named {other:?} (normalize, gain, mono)")),
        }
    }
}

/// What to run.
#[derive(Debug, Clone)]
pub struct Job {
    pub inputs: Vec<PathBuf>,
    pub ops: Vec<Op>,
    pub out_dir: PathBuf,
    /// The output name without extension (`.wav` is added): `{name}` is the input's name without
    /// its extension, `{n}` its place in the list from 1. No folder parts.
    pub pattern: String,
    /// Sample type of the outputs; `None` keeps what each source had.
    pub sample_type: Option<SampleType>,
    /// Allow an output to replace an existing file, an input included. Off by default.
    pub overwrite: bool,
}

impl Job {
    pub fn new(out_dir: PathBuf) -> Job {
        Job { inputs: Vec::new(), ops: Vec::new(), out_dir, pattern: "{name}".to_string(), sample_type: None, overwrite: false }
    }
}

/// How one file ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Ok {
        output: PathBuf,
    },
    Failed {
        reason: String,
    },
    /// Stopped by cancel (the file in flight) or not started because of it.
    Cancelled,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Outcome::Ok { output } => write!(f, "ok {}", output.display()),
            Outcome::Failed { reason } => write!(f, "failed: {reason}"),
            Outcome::Cancelled => write!(f, "cancelled"),
        }
    }
}

/// What the runner reports as it goes (all from the thread that called [`super::run`]).
#[derive(Debug, Clone)]
pub enum Event {
    Started {
        index: usize,
        total: usize,
    },
    /// `file` and `overall` are 0 to 1.
    Progress {
        index: usize,
        file: f64,
        overall: f64,
    },
    Finished {
        index: usize,
        outcome: Outcome,
    },
}

/// The output file name for input number `index` (0-based), or why the pattern is refused.
pub fn output_name(pattern: &str, input: &Path, index: usize) -> Result<String, String> {
    let stem = input.file_stem().map_or_else(|| "untitled".to_string(), |s| s.to_string_lossy().into_owned());
    let name = pattern.replace("{name}", &stem).replace("{n}", &(index + 1).to_string());
    if name.is_empty() || name.contains(['/', '\\', ':']) || name.contains("..") || name.starts_with('.') {
        return Err(format!("the name pattern gives {name:?}, which is not a plain file name"));
    }
    Ok(format!("{name}.wav"))
}
