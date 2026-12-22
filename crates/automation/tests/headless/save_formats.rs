//! Headless `SAVE` format and in-place save tests.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::path::Path;

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;
use wavcraft_core::doc::edit::Crossfades;

use crate::{current, scratch, source_samples, source_with, write_wav};

/// The sample format a fresh backend reads `path` back as.
fn reopened_format(dir: &Path, path: &Path) -> wavcraft_core::SampleFormat {
    let mut reread = Headless::new(dir);
    assert_eq!(reread.answer_line(&format!("OPEN {}", path.display())), "OK");
    reread.document().expect("a document is open").source().sample_format
}

#[test]
fn save_bits_24_writes_a_24_bit_file() {
    let dir = scratch("save-bits");
    let src = dir.join("src.wav");
    let out = dir.join("out.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");

    assert_eq!(b.answer_line(&format!("SAVE {} bits=24", out.display())), "OK");
    assert_eq!(reopened_format(&dir, &out), wavcraft_core::SampleFormat::Int24, "bits=24 gives a 24-bit file");
    assert!(!dir.join("out.wav bits=24").exists(), "the option is not part of the file name");
    assert_eq!(current(&b), source_samples());

    assert_eq!(b.answer_line(&format!("SAVE {}", out.display())), "OK");
    assert_eq!(reopened_format(&dir, &out), wavcraft_core::SampleFormat::Int16, "without the option the source's 16 bits are kept");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_flac_float_is_refused() {
    let dir = scratch("save-flac-float");
    let src = dir.join("src.wav");
    let out = dir.join("out.flac");
    write_wav(&src, &source_samples());
    let mut b = Headless::new(&dir);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    let reply = b.answer_line(&format!("SAVE {} float=1", out.display()));
    assert!(reply.starts_with("ERR ") && reply.contains("FLAC cannot hold"), "{reply}");
    assert!(!out.exists(), "nothing is written");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_aiff_sowt() {
    let dir = scratch("save-sowt");
    let src = dir.join("src.wav");
    let out = dir.join("o.aiff");
    write_wav(&src, &source_samples());
    let mut b = Headless::new(&dir);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line(&format!("SAVE {} aiff=sowt", out.display())), "OK");
    let bytes = std::fs::read(&out).expect("the AIFF file");
    assert!(bytes.windows(4).any(|w| w == b"sowt"), "an AIFF-C sowt file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_quality_changes_the_ogg() {
    let dir = scratch("save-quality");
    let src = dir.join("src.wav");
    let (low, high) = (dir.join("q0.ogg"), dir.join("q8.ogg"));
    write_wav(&src, &source_samples());
    let mut b = Headless::new(&dir);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line(&format!("SAVE {} quality=0", low.display())), "OK");
    assert_eq!(b.answer_line(&format!("SAVE {} quality=8", high.display())), "OK");
    let size = |p: &Path| std::fs::metadata(p).expect("an Ogg file").len();
    assert!(size(&high) > size(&low), "quality=8 ({} bytes) is larger than quality=0 ({} bytes)", size(&high), size(&low));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_with_no_path_overwrites_the_source() {
    let dir = scratch("save-in-place");
    let src = dir.join("src.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line("SELECT 100 200"), "OK selection=100-200");
    assert!(b.answer_line("EFFECT invert").ends_with("changed=1"));
    assert_eq!(b.answer_line("SAVE"), "OK");

    let mut reread = Headless::new(&dir);
    assert_eq!(reread.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(current(&reread), source_with(100..200, |v| -v), "the opened file now holds the edit");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_plain_save_keeps_the_type_the_file_was_last_saved_with() {
    let dir = scratch("save-kept-type");
    let (src, float, down) = (dir.join("src.wav"), dir.join("float.wav"), dir.join("down.wav"));
    write_wav(&src, &source_samples());
    let mut b = Headless::new(&dir);
    for line in [format!("OPEN {}", src.display()), format!("SAVE {} float=1", float.display()), "SAVE".to_string()] {
        assert_eq!(b.answer_line(&line), "OK", "{line}");
    }
    assert_eq!(reopened_format(&dir, &float), wavcraft_core::SampleFormat::Float32, "a 16-bit document saved as float stays float");

    // The other way: a float file saved as 16-bit stays 16-bit, but a save elsewhere loses nothing.
    let other = dir.join("other.wav");
    for line in [format!("OPEN {}", float.display()), format!("SAVE {} bits=16", down.display()), "SAVE".to_string()] {
        assert_eq!(b.answer_line(&line), "OK", "{line}");
    }
    assert_eq!(reopened_format(&dir, &down), wavcraft_core::SampleFormat::Int16);
    assert_eq!(b.answer_line(&format!("SAVE {}", other.display())), "OK");
    assert_eq!(reopened_format(&dir, &other), wavcraft_core::SampleFormat::Float32);
    let _ = std::fs::remove_dir_all(&dir);
}
