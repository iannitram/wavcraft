//! Tests for applying the active [`AbCompare`] side to documents.

use super::*;

#[test]
fn apply_active_runs_the_active_side_over_the_whole_file() {
    let t = TempDir::new("whole");
    let d = doc(&t.0, &[1.0; 100]);
    let mut ab = two_sets();
    let cancel = AtomicBool::new(false);
    let quiet = ab.apply_active(&Gain, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    assert_eq!(quiet.label, "Gain");
    assert!(read(&quiet.state).iter().all(|s| close(*s, 0.1)));
    ab.toggle();
    let loud = ab.apply_active(&Gain, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    assert!(read(&loud.state).iter().all(|s| close(*s, 10.0)));
    // The source state is never touched.
    assert!(read(&d).iter().all(|s| *s == 1.0));
}

#[test]
fn apply_active_only_changes_the_range() {
    let t = TempDir::new("range");
    let d = doc(&t.0, &[1.0; 100]);
    let ab = two_sets();
    let cancel = AtomicBool::new(false);
    let edit = ab.apply_active(&Gain, &d, 10..20, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    for (k, s) in read(&edit.state).iter().enumerate() {
        let want = if (10..20).contains(&k) { 0.1 } else { 1.0 };
        assert!(close(*s, want), "frame {k}: {s}");
    }
}

#[test]
fn apply_active_works_for_an_effect_without_settings() {
    let t = TempDir::new("invert");
    let d = doc(&t.0, &[0.25, -0.5, 1.0]);
    let ab = AbCompare::new(&Invert);
    assert!(ab.active_params().is_empty());
    let cancel = AtomicBool::new(false);
    let edit = ab.apply_active(&Invert, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    assert_eq!(edit.label, "Invert");
    assert_eq!(read(&edit.state), vec![-0.25, 0.5, -1.0]);
}

#[test]
fn apply_active_refuses_bad_settings_and_changes_nothing() {
    let t = TempDir::new("bad");
    let d = doc(&t.0, &[1.0; 8]);
    let ab = AbCompare::from_params(&[99.0]);
    let cancel = AtomicBool::new(false);
    let err = ab.apply_active(&Gain, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap_err();
    assert!(matches!(err, EditError::Io(_)), "{err:?}");
    assert!(read(&d).iter().all(|s| *s == 1.0));
}

#[test]
fn apply_active_stops_when_cancelled() {
    let t = TempDir::new("cancel");
    let d = doc(&t.0, &[1.0; 8]);
    let ab = two_sets();
    let cancel = AtomicBool::new(true);
    let err = ab.apply_active(&Gain, &d, 0..0, ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap_err();
    assert!(matches!(err, EditError::Cancelled), "{err:?}");
}
