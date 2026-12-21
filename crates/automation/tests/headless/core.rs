//! Core headless editing, crossfade join, and error-handling tests.

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;
use wavcraft_core::doc::edit::Crossfades;

use crate::{FRAMES, current, scratch, source_samples, write_wav};

#[test]
fn the_source_reads_back_exactly() {
    let dir = scratch("source");
    let src = dir.join("src.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(current(&b), source_samples(), "the reader gives back what was written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn delete_then_invert_then_save_matches_the_expected_samples() {
    let dir = scratch("exact");
    let src = dir.join("src.wav");
    let out = dir.join("out.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);

    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line("SELECT 10000 10100"), "OK selection=10000-10100");
    assert!(b.answer_line("ACTION edit.delete").ends_with("changed=1"), "delete changes the document");
    assert_eq!(b.answer_line("SELECT 10000 10050"), "OK selection=10000-10050");
    assert!(b.answer_line("ACTION effect.invert").ends_with("changed=1"), "invert changes the selection");
    assert_eq!(b.answer_line(&format!("SAVE {}", out.display())), "OK");

    // The expected file: frames 10000..10100 removed, then 10000..10050 of what is left negated.
    let src_samples = source_samples();
    let expected: Vec<Vec<i32>> = src_samples
        .iter()
        .map(|c| {
            (0..FRAMES - 100)
                .map(|p| {
                    let v = if p < 10_000 { c[p] } else { c[p + 100] };
                    if (10_000..10_050).contains(&p) { -v } else { v }
                })
                .collect()
        })
        .collect();

    let mut reread = Headless::new(&dir);
    assert_eq!(reread.answer_line(&format!("OPEN {}", out.display())), "OK");
    assert_eq!(current(&reread), expected, "saved file equals the expected samples, both channels");
    assert!(reread.answer_line("STATE").contains("frames=19900 channels=2 rate=48000"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_the_window_crossfades_only_the_edit_joins_differ() {
    let dir = scratch("joins");
    let src = dir.join("src.wav");
    let out = dir.join("out.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::new(&dir);

    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    b.answer_line("SELECT 10000 10100");
    assert!(b.answer_line("ACTION edit.delete").ends_with("changed=1"));
    b.answer_line("SELECT 10000 10050");
    assert!(b.answer_line("ACTION effect.invert").ends_with("changed=1"));
    assert_eq!(b.answer_line(&format!("SAVE {}", out.display())), "OK");

    // Each edit boundary is smoothed over the window's crossfade (5 ms, 240 frames at 48 kHz, the
    // longest). Outside those windows the samples are exact; inside them they are not checked here.
    let src_samples = source_samples();
    let zone = |p: usize| (9_760..10_290).contains(&p);
    let mut reread = Headless::new(&dir);
    assert_eq!(reread.answer_line(&format!("OPEN {}", out.display())), "OK");
    let got = current(&reread);
    assert_eq!(got[0].len(), FRAMES - 100);
    for (c, samples) in src_samples.iter().enumerate() {
        for p in (0..FRAMES - 100).filter(|p| !zone(*p)) {
            let v = if p < 10_000 { samples[p] } else { samples[p + 100] };
            let want = if (10_000..10_050).contains(&p) { -v } else { v };
            assert_eq!(got[c][p], want, "channel {c} frame {p} outside the edit joins");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bad_requests_answer_err_and_change_nothing() {
    let dir = scratch("errors");
    let src = dir.join("src.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::new(&dir);

    assert_eq!(b.answer_line("STATE"), "ERR no file is open");
    assert_eq!(b.answer_line("SELECT 1"), "ERR SELECT <start> <end>, in frames");
    assert_eq!(b.answer_line("ACTION no.such"), "ERR no action named \"no.such\"");
    assert_eq!(b.answer_line("EFFECT no.such"), "ERR no effect named \"no.such\"");
    assert_eq!(b.answer_line("FROBNICATE"), "ERR no request named \"FROBNICATE\"");
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line("SAVE out.unknown"), "ERR no save format for out.unknown");
    assert_eq!(current(&b), source_samples(), "refused requests leave the document as it was");
    let _ = std::fs::remove_dir_all(&dir);
}
