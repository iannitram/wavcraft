//! Valid argument-line parsing tests for the batch CLI.

use wavcraft_core::batch::Op;
use wavcraft_core::batch_cli::{BatchCli, parse_bits};
use wavcraft_core::save::SampleType;

use super::{err, ok, p};

#[test]
fn a_full_valid_line() {
    let cli = ok(&[
        "--batch",
        "--out",
        "/home/user/out",
        "--name",
        "{name}_x",
        "--bits",
        "24",
        "--step",
        "normalize peak=-1",
        "--step",
        "gain db=3",
        "/home/user/in/a.wav",
        "/home/user/in/b.wav",
    ]);
    assert_eq!(
        cli,
        BatchCli {
            inputs: vec![p("/home/user/in/a.wav"), p("/home/user/in/b.wav")],
            out_dir: p("/home/user/out"),
            name_pattern: "{name}_x".to_string(),
            steps: vec![Op::NormalizePeak { target_db: -1.0 }, Op::Gain { db: 3.0 }],
            sample_type: Some(SampleType::Int24),
        }
    );
}

#[test]
fn the_smallest_line_uses_the_defaults() {
    let cli = ok(&["--batch", "--out", "/home/user/out", "/home/user/a.wav"]);
    assert_eq!(cli.inputs, vec![p("/home/user/a.wav")]);
    assert_eq!(cli.out_dir, p("/home/user/out"));
    assert_eq!(cli.name_pattern, "{name}");
    assert!(cli.steps.is_empty());
    assert_eq!(cli.sample_type, None);
}

#[test]
fn flags_and_files_in_any_order() {
    let cli = ok(&["/home/user/a.wav", "--out", "/home/user/o", "--batch", "/home/user/my song.wav", "--bits", "16", "/home/user/x=y.wav"]);
    assert_eq!(cli.inputs, vec![p("/home/user/a.wav"), p("/home/user/my song.wav"), p("/home/user/x=y.wav")]);
    assert_eq!(cli.out_dir, p("/home/user/o"));
    assert_eq!(cli.sample_type, Some(SampleType::Int16));
}

#[test]
fn the_equals_form_is_accepted() {
    let cli = ok(&["--batch", "--out=/home/user/o", "--name={n}", "--bits=32f", "--step=mono", "/home/user/a.wav"]);
    assert_eq!(cli.out_dir, p("/home/user/o"));
    assert_eq!(cli.name_pattern, "{n}");
    assert_eq!(cli.sample_type, Some(SampleType::Float32));
    assert_eq!(cli.steps, vec![Op::ToMono]);
}

#[test]
fn a_value_keeps_every_equals_sign_after_the_first() {
    let cli = ok(&["--batch", "--out=/home/user/a=b", "--step=gain db=3", "/home/user/a.wav"]);
    assert_eq!(cli.out_dir, p("/home/user/a=b"));
    assert_eq!(cli.steps, vec![Op::Gain { db: 3.0 }]);
}

#[test]
fn a_value_may_start_with_one_dash_or_with_two_dashes_in_the_equals_form() {
    let cli = ok(&["--batch", "--out", "-d", "--name=--x", "/home/user/a.wav"]);
    assert_eq!(cli.out_dir, p("-d"));
    assert_eq!(cli.name_pattern, "--x");
}

#[test]
fn bits_values() {
    assert_eq!(parse_bits("16"), Ok(Some(SampleType::Int16)));
    assert_eq!(parse_bits("24"), Ok(Some(SampleType::Int24)));
    assert_eq!(parse_bits("32f"), Ok(Some(SampleType::Float32)));
    assert_eq!(parse_bits("same"), Ok(None));
    assert_eq!(ok(&["--batch", "--out", "o", "--bits", "same", "a.wav"]).sample_type, None);
}

#[test]
fn double_dash_ends_the_flags() {
    let cli = ok(&["--batch", "--out", "/home/user/o", "--", "--frob", "-x", "--", "/home/user/a.wav"]);
    assert_eq!(cli.inputs, vec![p("--frob"), p("-x"), p("--"), p("/home/user/a.wav")]);
}

#[test]
fn a_flag_after_double_dash_is_a_file_not_a_flag() {
    assert_eq!(err(&["--out", "/home/user/o", "--", "--batch", "/home/user/a.wav"]), "missing --batch");
    let cli = ok(&["--batch", "--out", "o", "--", "--out", "--step", "mono"]);
    assert_eq!(cli.out_dir, p("o"));
    assert_eq!(cli.inputs, vec![p("--out"), p("--step"), p("mono")]);
    assert!(cli.steps.is_empty());
}
