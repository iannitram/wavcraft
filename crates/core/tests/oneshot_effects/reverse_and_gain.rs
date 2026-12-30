//! Reverse, Amplify, and Normalize action tests on multi-chunk documents.

use super::*;

#[test]
fn reverse_mirrors_the_selection_across_chunks_and_undoes() {
    let t = TempDir::new("rev");
    let data = ramps();
    let mut e = editor(&t.0, &data);
    run(&mut e, "effect.reverse", 1000..140_000);
    let c = now(&e);
    for ch in 0..2 {
        assert_eq!(&c[ch][..1000], &data[ch][..1000]);
        assert_eq!(&c[ch][140_000..], &data[ch][140_000..]);
        for k in [0usize, 1, 65_535, 65_536, 100_000, 138_999] {
            assert_eq!(c[ch][1000 + k], data[ch][139_999 - k], "channel {ch} offset {k}");
        }
    }
    assert_eq!(e.history.undo_label(), Some("Reverse"));
    e.run(ActionId::Undo, 0..0).unwrap();
    assert_eq!(now(&e), data);
}

#[test]
fn reverse_twice_is_the_original() {
    let t = TempDir::new("rev2");
    let data = ramps();
    let mut e = editor(&t.0, &data);
    run(&mut e, "effect.reverse", 5..LEN as u64 - 7);
    run(&mut e, "effect.reverse", 5..LEN as u64 - 7);
    assert_eq!(now(&e), data);
}

#[test]
fn amplify_applies_the_db_to_the_selection_only_and_names_its_step() {
    let t = TempDir::new("amp");
    let data = ramps();
    let mut e = editor(&t.0, &data);
    e.set_param("amplify.db", 6.0).unwrap();
    let out = e.run(ActionId::Amplify, 70_000..120_000).unwrap();
    assert!(out.doc_changed, "effect.amplify changed nothing");
    let g = 10f32.powf(6.0 / 20.0);
    let c = now(&e);
    assert!(close(c[0][100_000], data[0][100_000] * g));
    assert!(close(c[1][70_000], data[1][70_000] * g));
    assert_eq!(c[0][69_999], data[0][69_999]);
    assert_eq!(c[0][120_000], data[0][120_000]);
    assert_eq!(e.history.undo_label(), Some("Amplify"));
    // Negative gain attenuates; the left channel only leaves the right alone.
    e.set_param("amplify.db", -20.0).unwrap();
    e.run(ActionId::LeftChannel, 0..0).unwrap();
    let before = now(&e);
    let out = e.run(ActionId::Amplify, 0..1000).unwrap();
    assert!(out.doc_changed, "effect.amplify changed nothing");
    let after = now(&e);
    assert!(close(after[0][500], before[0][500] * 0.1));
    assert_eq!(after[1], before[1]);
}

#[test]
fn normalize_brings_the_peak_to_the_target() {
    let t = TempDir::new("norm");
    let data = ramps();
    let mut e = editor(&t.0, &data);
    e.set_param("normalize.db", -6.0).unwrap();
    let out = e.run(ActionId::Normalize, 0..0).unwrap(); // no selection: the whole file
    assert!(out.doc_changed, "normalize changed nothing");
    let c = now(&e);
    let peak = c.iter().flatten().fold(0.0f32, |p, v| p.max(v.abs()));
    let want = 10f32.powf(-6.0 / 20.0);
    assert!((peak - want).abs() < 1e-5, "peak {peak} want {want}");
    assert_eq!(e.history.undo_label(), Some("Normalize"));
}

#[test]
fn normalize_of_silence_is_no_edit() {
    let t = TempDir::new("norm0");
    let mut e = editor(&t.0, &[vec![0.0; 1000]]);
    let out = e.run(ActionId::Normalize, 0..1000).unwrap();
    assert!(!out.doc_changed);
}
