//! Tests for `wavcraft_automation::script::run` and `Headless::run_script`.

use std::sync::Arc;

use wavcraft_automation::headless::Headless;
use wavcraft_automation::script::run;
use wavcraft_automation::{Backend, Request};
use wavcraft_core::doc::edit::Change;
use wavcraft_core::transcript::{Transcript, Word};

use crate::{LSB, open_tone, read, source};

#[test]
fn five_steps_give_the_expected_samples() {
    let mut head = open_tone("five");
    let text = "SELECT 1000 2000\nACTION edit.delete\nSELECT 0 500\nEFFECT invert\nEFFECT gain gain_db=-6.0206";
    assert_eq!(run(&mut head, text), Ok(()));
    assert_eq!(head.document().unwrap().len_frames(), 19_000);
    for ch in 0..2 {
        let head_part = read(&head, ch, 0, 500);
        for (i, got) in head_part.iter().enumerate() {
            let want = -0.5 * source(ch, i as u64);
            assert!((got - want).abs() <= LSB, "ch {ch} frame {i}: {got} vs {want}");
        }
        let tail = read(&head, ch, 500, 18_500);
        for (j, got) in tail.iter().enumerate() {
            let i = 500 + j as u64;
            let src = if i < 1000 { i } else { i + 1000 };
            let want = source(ch, src);
            assert!((got - want).abs() <= LSB, "ch {ch} frame {i}: {got} vs {want}");
        }
    }
}

#[test]
fn a_failing_line_stops_the_run() {
    let mut head = open_tone("fail");
    let text = "SELECT 0 500\nEFFECT invert\nACTION edit.nope\nEFFECT invert";
    assert_eq!(run(&mut head, text), Err("line 3: no action named \"edit.nope\"".to_string()));
    assert_eq!(head.document().unwrap().len_frames(), 20_000);
    let first = read(&head, 0, 0, 1)[0];
    assert!((first - -(100.0 / 32768.0)).abs() <= LSB, "frame 0 is {first}");
}

#[test]
fn a_parse_error_runs_nothing() {
    let mut head = open_tone("parse");
    let text = "SELECT 0 500\nEFFECT invert\nSELECT 1 2 3";
    assert_eq!(run(&mut head, text), Err("line 3: SELECT <start> <end>, in frames".to_string()));
    let first = read(&head, 0, 0, 1)[0];
    assert!((first - (100.0 / 32768.0)).abs() <= LSB, "frame 0 is {first}");
}

#[test]
fn a_failing_line_changes_nothing() {
    let mut head = open_tone("nochange");
    head.execute(&Request::Select { start: 5, end: 15 }).unwrap();
    let before_state = head.execute(&Request::State).unwrap();
    let before_steps = head.step_count();
    let before_first = read(&head, 0, 0, 100);
    let text = "SELECT 0 500\nEFFECT invert\nACTION edit.nope\nEFFECT invert";
    assert_eq!(head.run_script(text), Err("line 3: no action named \"edit.nope\"".to_string()));
    assert_eq!(head.execute(&Request::State).unwrap(), before_state);
    assert_eq!(head.step_count(), before_steps);
    assert_eq!(read(&head, 0, 0, 100), before_first);
}

#[test]
fn a_good_script_is_one_step() {
    let mut head = open_tone("onestep");
    let before_steps = head.step_count();
    let text = "SELECT 1000 2000\nACTION edit.delete\nSELECT 0 500\nEFFECT invert\nEFFECT gain gain_db=-6.0206";
    assert_eq!(head.run_script(text), Ok(()));
    assert_eq!(head.step_count(), before_steps + 1);
    assert_eq!(head.document().unwrap().len_frames(), 19_000);
    head.execute(&Request::Action("edit.undo".to_string())).unwrap();
    assert_eq!(head.document().unwrap().len_frames(), 20_000);
    for ch in 0..2 {
        let back = read(&head, ch, 0, 2000);
        for (i, got) in back.iter().enumerate() {
            let want = source(ch, i as u64);
            assert!((got - want).abs() <= LSB, "ch {ch} frame {i}: {got} vs {want}");
        }
    }
}

#[test]
fn a_script_that_changes_nothing_adds_no_step() {
    let mut head = open_tone("nostep");
    assert_eq!(head.run_script("SELECT 0 10"), Ok(()));
    assert_eq!(head.step_count(), 1);
}

#[test]
fn run_script_needs_an_open_file() {
    let mut head = Headless::new(std::env::temp_dir().join("wavcraft-script-none"));
    assert_eq!(head.run_script("STATE"), Err("no file is open".to_string()));
}

#[test]
fn rollback_restores_samples_selection_and_transcript_under_tiny_cap() {
    let mut head = open_tone("tiny-cap-rollback");
    let transcript = Arc::new(Transcript::new(
        48_000,
        vec![Word { text: "alpha".into(), start: 0, end: 1_000 }, Word { text: "beta".into(), start: 1_500, end: 2_500 }],
    ));
    head.set_transcript(Some(transcript.clone())).unwrap();
    head.execute(&Request::Select { start: 120, end: 340 }).unwrap();

    let before_state = head.execute(&Request::State).unwrap();
    let before_ch0 = read(&head, 0, 0, 20_000);
    let before_ch1 = read(&head, 1, 0, 20_000);
    let before_id = head.history().unwrap().current_id();

    // Force the disk cap to drop pre-script steps as soon as the script writes new blocks.
    head.set_history_cap(1).unwrap();
    let bad_script = "SELECT 0 1000\nACTION edit.delete\nSELECT 200 600\nEFFECT invert\nACTION edit.nope\n";
    let err = head.run_script(bad_script).unwrap_err();
    assert!(err.contains("line 5"), "{err}");

    assert_eq!(head.execute(&Request::State).unwrap(), before_state);
    assert_eq!(head.history().unwrap().current_id(), before_id);
    assert_eq!(head.document().unwrap().transcript(), Some(&transcript));
    assert_eq!(read(&head, 0, 0, 20_000), before_ch0);
    assert_eq!(read(&head, 1, 0, 20_000), before_ch1);
}

#[test]
fn same_length_squashed_script_records_range_change() {
    let mut head = open_tone("same-length-change");
    let script = "SELECT 100 300\nEFFECT invert\nSELECT 500 700\nEFFECT gain gain_db=-6\n";
    assert_eq!(head.run_script(script), Ok(()));
    let step = head.history().unwrap().steps().last().unwrap();
    match step.change() {
        Change::SameLength { range, .. } => assert_eq!(range, &(100..700)),
        other => panic!("expected Change::SameLength, got {other:?}"),
    }
}
