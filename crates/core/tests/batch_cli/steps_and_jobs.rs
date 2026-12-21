//! Step ordering, name-pattern validation, usage text, and `to_job` conversion tests.

use std::path::Path;

use wavcraft_core::batch::{Op, output_name};
use wavcraft_core::batch_cli::{BatchCli, to_job, usage};
use wavcraft_core::save::SampleType;

use super::{err, ok, p};

#[test]
fn repeated_steps_keep_their_order() {
    let cli = ok(&[
        "--batch",
        "--step",
        "gain db=1",
        "--out",
        "o",
        "--step",
        "mono",
        "--step=gain db=-2",
        "a.wav",
        "--step",
        "normalize peak=-3",
        "--step",
        "gain db=1",
    ]);
    assert_eq!(cli.steps, vec![Op::Gain { db: 1.0 }, Op::ToMono, Op::Gain { db: -2.0 }, Op::NormalizePeak { target_db: -3.0 }, Op::Gain { db: 1.0 }]);
}

#[test]
fn a_bad_step_shows_the_error_of_op_parse() {
    let want = Op::parse("frob x").unwrap_err();
    assert_eq!(want, "no operation named \"frob\" (normalize, gain, mono)");
    assert_eq!(err(&["--batch", "--out", "o", "--step", "frob x", "a.wav"]), format!("--step \"frob x\": {want}"));

    let want = Op::parse("gain db=abc").unwrap_err();
    assert_eq!(want, "db is not a number: abc");
    assert_eq!(err(&["--batch", "--out", "o", "--step=gain db=abc", "a.wav"]), format!("--step \"gain db=abc\": {want}"));

    let want = Op::parse("normalize peak=5").unwrap_err();
    assert_eq!(want, "peak must be 0 dBFS or below");
    assert_eq!(err(&["--batch", "--out", "o", "--step", "normalize peak=5", "a.wav"]), format!("--step \"normalize peak=5\": {want}"));

    let want = Op::parse("").unwrap_err();
    assert_eq!(err(&["--batch", "--out", "o", "--step=", "a.wav"]), format!("--step \"\": {want}"));
}

#[test]
fn the_first_bad_step_is_the_one_reported() {
    let e = err(&["--batch", "--out", "o", "--step", "mono", "--step", "frob", "--step", "gain", "a.wav"]);
    assert!(e.contains("\"frob\""), "{e}");
    assert!(!e.contains("gain needs"), "{e}");
}

#[test]
fn a_bad_name_pattern_is_refused_at_parse_time() {
    for bad in ["a/b", "a\\b", "c:x", "x..y", ".hidden", ""] {
        let flag = format!("--name={bad}");
        let e = err(&["--batch", "--out", "o", flag.as_str(), "a.wav"]);
        assert!(e.starts_with("--name: the name pattern gives "), "{bad:?}: {e}");
        assert!(e.ends_with("which is not a plain file name"), "{bad:?}: {e}");
    }
    let cli = ok(&["--batch", "--out", "o", "--name", "{n}-{name}", "a.wav"]);
    assert_eq!(cli.name_pattern, "{n}-{name}");
}

#[test]
fn usage_names_every_flag_and_value() {
    let u = usage();
    assert!(u.starts_with("usage: wavcraft --batch --out DIR"), "{u}");
    assert!(u.contains("[--name PATTERN]"), "{u}");
    assert!(u.contains("[--bits 16|24|32f|same]"), "{u}");
    assert!(u.contains("FILE..."), "{u}");
    assert!(u.contains("run without a window"), "{u}");
    assert!(u.contains("output folder"), "{u}");
    assert!(u.contains("{n} its place"), "{u}");
    assert!(u.contains("32f (float)"), "{u}");
    assert!(u.contains("normalize peak=<dBFS>"), "{u}");
    assert!(u.contains("end of options"), "{u}");
    assert!(u.lines().count() >= 7, "{u}");
}

#[test]
fn to_job_carries_every_field() {
    let cli = BatchCli {
        inputs: vec![p("/home/user/in/b.wav"), p("/home/user/in/a.wav")],
        out_dir: p("/home/user/out"),
        name_pattern: "{n}_{name}".to_string(),
        steps: vec![Op::Gain { db: 3.0 }, Op::ToMono],
        sample_type: Some(SampleType::Float32),
    };
    let job = to_job(&cli);
    assert_eq!(job.inputs, vec![p("/home/user/in/b.wav"), p("/home/user/in/a.wav")]);
    assert_eq!(job.out_dir, p("/home/user/out"));
    assert_eq!(job.pattern, "{n}_{name}");
    assert_eq!(job.ops, vec![Op::Gain { db: 3.0 }, Op::ToMono]);
    assert_eq!(job.sample_type, Some(SampleType::Float32));
    assert!(!job.overwrite);
}

#[test]
fn to_job_with_the_other_values() {
    let cli = BatchCli {
        inputs: vec![p("/home/user/c.wav")],
        out_dir: p("/home/user/other"),
        name_pattern: "{name}".to_string(),
        steps: Vec::new(),
        sample_type: None,
    };
    let job = to_job(&cli);
    assert_eq!(job.inputs, vec![p("/home/user/c.wav")]);
    assert_eq!(job.out_dir, p("/home/user/other"));
    assert_eq!(job.pattern, "{name}");
    assert!(job.ops.is_empty());
    assert_eq!(job.sample_type, None);
    assert!(!job.overwrite);
}

#[test]
fn a_parsed_line_becomes_the_job_it_says() {
    let cli = ok(&["--batch", "--out", "/home/user/out", "--bits", "16", "--step", "mono", "/home/user/in/a.wav", "/home/user/in/b.wav"]);
    let job = to_job(&cli);
    assert_eq!(job.inputs, cli.inputs);
    assert_eq!(job.ops, vec![Op::ToMono]);
    assert_eq!(job.sample_type, Some(SampleType::Int16));
    assert_eq!(job.pattern, "{name}");
    // The default pattern gives the batch runner's usual names.
    assert_eq!(output_name(&job.pattern, Path::new("/home/user/in/a.wav"), 0), Ok("a.wav".to_string()));
}
