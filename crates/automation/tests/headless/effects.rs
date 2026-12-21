//! Headless `EFFECT` and effect-action tests.

use wavcraft_automation::Backend;
use wavcraft_automation::headless::Headless;
use wavcraft_core::doc::edit::Crossfades;

use crate::{FRAMES, current, saved, scratch, source_samples, source_with, write_wav};

#[test]
fn effect_invert_on_a_selection_changes_only_the_selection() {
    let dir = scratch("effect-invert");
    let src = dir.join("src.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);

    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line("SELECT 4000 4500"), "OK selection=4000-4500");
    assert_eq!(b.answer_line("EFFECT invert"), "OK selection=4000-4500 changed=1");
    assert_eq!(current(&b), source_with(4_000..4_500, |v| -v), "only frames 4000..4500 are negated, both channels");
    assert_eq!(saved(&mut b, &dir, "out.wav"), source_with(4_000..4_500, |v| -v), "the saved file holds the same samples");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn effect_takes_the_effect_prefix_and_its_settings() {
    let dir = scratch("effect-gain");
    let src = dir.join("src.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);

    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line("SELECT 2000 3000"), "OK selection=2000-3000");
    assert_eq!(b.answer_line("EFFECT effect.gain gain_db=-6"), "OK selection=2000-3000 changed=1");

    // The gain is computed here in f64, apart from the effect's own f32 maths: the two agree to
    // within one 16-bit step, and the samples outside the selection are exact.
    let k = 10f64.powf(-6.0 / 20.0);
    let want = source_with(2_000..3_000, |v| (f64::from(v) * k).round() as i32);
    let got = saved(&mut b, &dir, "out.wav");
    for (c, (g, w)) in got.iter().zip(&want).enumerate() {
        assert_eq!(g.len(), FRAMES, "channel {c} keeps its length");
        for (p, (g, w)) in g.iter().zip(w).enumerate() {
            let slack = i32::from((2_000..3_000).contains(&p));
            assert!((g - w).abs() <= slack, "channel {c} frame {p}: got {g}, want {w} (within {slack})");
        }
    }
    assert_ne!(got, source_samples(), "the gain changed the selection");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn effect_with_no_selection_runs_on_the_whole_file() {
    let dir = scratch("effect-whole");
    let src = dir.join("src.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);

    // Nothing selected right after OPEN.
    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert!(b.answer_line("STATE").contains("selection=0-0"), "OPEN leaves nothing selected");
    assert!(b.answer_line("EFFECT invert").ends_with("changed=1"));
    assert_eq!(current(&b), source_with(0..FRAMES, |v| -v), "every frame of both channels is negated");
    assert_eq!(saved(&mut b, &dir, "out.wav"), source_with(0..FRAMES, |v| -v), "the saved file holds the same samples");

    // A collapsed selection (start == end) is also "none": it does not mean "zero frames".
    assert_eq!(b.answer_line("SELECT 7000 7000"), "OK selection=7000-7000");
    assert!(b.answer_line("EFFECT invert").ends_with("changed=1"));
    assert_eq!(current(&b), source_samples(), "a second whole-file invert gives the source back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn action_effect_with_no_selection_runs_on_the_whole_file_but_other_actions_do_not() {
    let dir = scratch("action-whole");
    let src = dir.join("src.wav");
    write_wav(&src, &source_samples());
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);

    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    // Delete is not an effect: with nothing selected it has nothing to delete, and does not widen.
    let reply = b.answer_line("ACTION edit.delete");
    assert!(reply.starts_with("OK ") && reply.ends_with("changed=0"), "unexpected reply {reply:?}");
    assert_eq!(current(&b), source_samples(), "delete with no selection leaves the document as it was");

    // An effect action is: it widens to the whole file.
    assert!(b.answer_line("ACTION effect.invert").ends_with("changed=1"));
    assert_eq!(current(&b), source_with(0..FRAMES, |v| -v), "every frame of both channels is negated");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn effect_reverse_runs_the_one_shot() {
    let dir = scratch("effect-reverse");
    let src = dir.join("src.wav");
    write_wav(&src, &[vec![1, 2, 3, 4]]);
    let mut b = Headless::with_crossfades(&dir, Crossfades::NONE);

    assert_eq!(b.answer_line(&format!("OPEN {}", src.display())), "OK");
    assert_eq!(b.answer_line("SELECT 0 4"), "OK selection=0-4");
    assert_eq!(b.answer_line("EFFECT reverse"), "OK selection=0-4 changed=1");
    assert_eq!(current(&b), vec![vec![4, 3, 2, 1]], "the four frames run backwards");
    assert_eq!(b.answer_line("EFFECT reverse x=1"), "ERR reverse takes no settings here: set them with PARAM");
    assert_eq!(current(&b), vec![vec![4, 3, 2, 1]], "a refused one-shot changes nothing");
    let reply = b.answer_line("EFFECT nope");
    assert!(reply.starts_with("ERR ") && reply.contains("no effect named"), "{reply}");
    let _ = std::fs::remove_dir_all(&dir);
}
