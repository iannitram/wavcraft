//! Error reporting tests for invalid flags, missing values, and duplicates in the batch CLI.

use wavcraft_core::batch_cli::{parse_batch_args, parse_bits};

use super::{argv, err};

#[test]
fn a_bad_bits_value_is_refused_and_shown() {
    assert_eq!(parse_bits("x"), Err("--bits must be 16, 24, 32f or same, not \"x\"".to_string()));
    assert_eq!(parse_bits(""), Err("--bits must be 16, 24, 32f or same, not \"\"".to_string()));
    for bad in ["32", "8", "24 ", "SAME", "+16", "16f"] {
        assert!(parse_bits(bad).is_err(), "{bad:?} should be refused");
    }
    assert_eq!(err(&["--batch", "--out", "o", "--bits", "20", "a.wav"]), "--bits must be 16, 24, 32f or same, not \"20\"");
    assert_eq!(err(&["--batch", "--out", "o", "--bits=", "a.wav"]), "--bits must be 16, 24, 32f or same, not \"\"");
}

#[test]
fn a_missing_batch_flag_is_named() {
    assert_eq!(err(&["--out", "/home/user/o", "/home/user/a.wav"]), "missing --batch");
}

#[test]
fn a_missing_out_flag_is_named() {
    assert_eq!(err(&["--batch", "/home/user/a.wav"]), "missing --out");
}

#[test]
fn no_input_files_is_an_error() {
    assert_eq!(err(&["--batch", "--out", "/home/user/o"]), "no input files");
    assert_eq!(err(&["--batch", "--out", "/home/user/o", "--",]), "no input files");
}

#[test]
fn empty_input_names_the_first_missing_thing() {
    assert_eq!(err(&[]), "missing --batch");
    assert_eq!(err(&["--out", "/home/user/o"]), "missing --batch");
    assert_eq!(err(&["--batch"]), "missing --out");
}

#[test]
fn an_unknown_flag_is_named() {
    assert_eq!(err(&["--batch", "--out", "/home/user/o", "--frob", "/home/user/a.wav"]), "unknown option --frob");
    assert_eq!(err(&["--batch", "--out", "/home/user/o", "--frob=3", "/home/user/a.wav"]), "unknown option --frob");
    assert_eq!(err(&["--batch", "--out", "/home/user/o", "-x", "/home/user/a.wav"]), "unknown option -x");
    assert_eq!(err(&["--batch", "--out", "/home/user/o", "-", "/home/user/a.wav"]), "unknown option -");
    // It is reported before anything missing.
    assert_eq!(err(&["--frob"]), "unknown option --frob");
}

#[test]
fn a_flag_that_takes_no_value_refuses_one() {
    assert_eq!(err(&["--batch=yes", "--out", "o", "a.wav"]), "--batch takes no value");
}

#[test]
fn a_missing_value_is_named_for_each_flag() {
    for flag in ["--out", "--name", "--bits", "--step"] {
        let mut v = argv(&["--batch", "/home/user/a.wav", "--out", "/home/user/o"]);
        if flag == "--out" {
            v.truncate(2);
        }
        v.push(flag.to_string());
        let e = parse_batch_args(&v).unwrap_err();
        assert_eq!(e, format!("{flag} needs a value"));
    }
}

#[test]
fn a_flag_does_not_swallow_the_next_flag_as_its_value() {
    assert_eq!(err(&["--batch", "--out", "--name", "x", "/home/user/a.wav"]), "--out needs a value");
    assert_eq!(err(&["--batch", "--out", "/home/user/o", "--name", "--batch", "/home/user/a.wav"]), "--name needs a value");
    assert_eq!(err(&["--batch", "--out", "/home/user/o", "--step", "--", "/home/user/a.wav"]), "--step needs a value");
}

#[test]
fn an_empty_out_is_refused_in_both_forms() {
    assert_eq!(err(&["--batch", "--out=", "/home/user/a.wav"]), "--out needs a value");
    assert_eq!(err(&["--batch", "--out", "", "/home/user/a.wav"]), "--out needs a value");
}

#[test]
fn a_repeated_single_flag_is_refused() {
    assert_eq!(err(&["--batch", "--batch", "--out", "o", "a.wav"]), "--batch given more than once");
    assert_eq!(err(&["--batch", "--out", "a", "--out", "b", "f.wav"]), "--out given more than once");
    assert_eq!(err(&["--batch", "--out", "a", "--out=a", "f.wav"]), "--out given more than once");
    assert_eq!(err(&["--batch", "--out", "o", "--name", "x", "--name=y", "f.wav"]), "--name given more than once");
    assert_eq!(err(&["--batch", "--out", "o", "--bits", "16", "--bits", "16", "f.wav"]), "--bits given more than once");
    assert_eq!(err(&["--batch", "--out", "o", "--bits", "same", "--bits", "24", "f.wav"]), "--bits given more than once");
}
