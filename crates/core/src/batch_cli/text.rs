//! Bit-depth parsing, usage text, and job conversion for [`super::BatchCli`].

use crate::batch::Job;
use crate::save::SampleType;

use super::BatchCli;

/// `16`, `24`, `32f` or `same` (the last is `None`), else an error that starts with `--bits`.
pub fn parse_bits(text: &str) -> Result<Option<SampleType>, String> {
    match text {
        "16" => Ok(Some(SampleType::Int16)),
        "24" => Ok(Some(SampleType::Int24)),
        "32f" => Ok(Some(SampleType::Float32)),
        "same" => Ok(None),
        other => Err(format!("--bits must be 16, 24, 32f or same, not {other:?}")),
    }
}

/// The help text for the batch command line.
pub fn usage() -> String {
    [
        "usage: wavcraft --batch --out DIR [--name PATTERN] [--bits 16|24|32f|same] [--step \"<op words>\"]... [--] FILE...",
        "  --batch         run without a window (required)",
        "  --out DIR       output folder (required)",
        "  --name PATTERN  output name without .wav; {name} is the input's name, {n} its place from 1 (default {name})",
        "  --bits TYPE     sample type: 16, 24, 32f (float) or same as the source (default same)",
        "  --step \"WORDS\"  one step: normalize peak=<dBFS>, gain db=<dB> or mono; repeat for a chain, run in order",
        "  --              end of options: every later argument is an input file",
    ]
    .join("\n")
}

/// The job this command line describes (`overwrite` stays off).
pub fn to_job(cli: &BatchCli) -> Job {
    Job {
        inputs: cli.inputs.clone(),
        ops: cli.steps.clone(),
        out_dir: cli.out_dir.clone(),
        pattern: cli.name_pattern.clone(),
        sample_type: cli.sample_type,
        overwrite: false,
    }
}
