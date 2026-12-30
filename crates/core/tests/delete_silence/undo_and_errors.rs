//! Undo/redo, all-silent refusal, validation, selection, and cancellation tests.

use super::*;

#[test]
fn one_undo_restores_bit_exactly_and_redo_reapplies() {
    let t = TempDir::new("undo");
    let (data, _) = file(2);
    let doc = doc_from(&store(&t.0), &data, 50_000);
    let original = content(&doc);
    let mut ed = Editor::new(History::new(doc, u64::MAX));
    let steps_before = ed.history.steps().len();
    let done = ed.delete_silence(0..0, &SilenceParams::default()).unwrap();
    assert!(done.outcome.doc_changed);
    assert_eq!(done.stretches, 2);
    assert_eq!(ed.history.steps().len(), steps_before + 1, "one step");
    assert_eq!(ed.history.undo_label(), Some("Delete Silence"));
    let edited = content(ed.history.current());
    assert_ne!(edited, original);
    ed.history.undo().unwrap();
    assert_eq!(content(ed.history.current()), original, "one undo restores the original");
    assert!(!ed.history.can_undo());
    ed.history.redo().unwrap();
    assert_eq!(content(ed.history.current()), edited, "redo re-applies");
    // The Edit-menu action runs the defaults: a second pass finds nothing left to shorten.
    let out = ed.run(ActionId::DeleteSilence, 0..0).unwrap();
    assert!(!out.doc_changed);
    assert_eq!(ed.history.steps().len(), steps_before + 1, "a no-op records no step");
}

#[test]
fn a_threshold_above_the_tone_refuses_to_delete_everything() {
    let t = TempDir::new("all");
    let (data, _) = file(1);
    let doc = doc_from(&store(&t.0), &data, 50_000);
    // 0 dB: every sample is below full scale, so the whole file is one stretch.
    let p = SilenceParams { threshold_db: 0.0, ..SilenceParams::default() };
    let found = scan_silence(&doc, 0..0, ChannelMask::ALL, &p, &NEVER).unwrap();
    assert_eq!(found, vec![Stretch { start: 0, len: data[0].len() as u64 }]);
    assert!(matches!(delete_silence(&doc, 0..0, ChannelMask::ALL, &p, Crossfades::NONE, &NEVER), Err(SilenceError::AllSilent)));
    let mut ed = Editor::new(History::new(doc, u64::MAX));
    assert!(matches!(ed.delete_silence(0..0, &p), Err(SilenceError::AllSilent)));
    assert_eq!(ed.history.steps().len(), 1, "nothing recorded");
}

#[test]
fn bad_settings_are_refused_and_a_selection_limits_the_scan() {
    let t = TempDir::new("params");
    let (data, gaps) = file(1);
    let doc = doc_from(&store(&t.0), &data, 50_000);
    for p in [
        SilenceParams { threshold_db: f64::NAN, ..SilenceParams::default() },
        SilenceParams { threshold_db: 3.0, ..SilenceParams::default() },
        SilenceParams { min_len_ms: 0, ..SilenceParams::default() },
    ] {
        assert!(matches!(scan_silence(&doc, 0..0, ChannelMask::ALL, &p, &NEVER), Err(SilenceError::BadParams(_))));
    }
    // Only the third gap's neighbourhood: the first gap is not touched.
    let sel = gaps[1].start..data[0].len() as u64;
    let d = delete_silence(&doc, sel, ChannelMask::ALL, &SilenceParams::default(), Crossfades::NONE, &NEVER).unwrap();
    assert_eq!(d.stretches, 1);
    // A cancelled scan changes nothing.
    let stop = AtomicBool::new(true);
    assert!(scan_silence(&doc, 0..0, ChannelMask::ALL, &SilenceParams::default(), &stop).is_err());
}
