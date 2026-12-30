//! DeClipper clean-audio, range/channel masking, parameter validation, and action tests.

use super::*;

#[test]
fn clean_audio_has_no_regions_and_repair_changes_nothing() {
    let tmp = TempDir::new("clean");
    let e = editor(&tmp.0, &[sine(100_000, 0.5, 0.0), sine(100_000, 0.5, 0.3)]);
    let doc = e.history.current();
    let cancel = AtomicBool::new(false);
    assert!(declip::scan(doc, 0..0, ChannelMask::ALL, &Params::default(), &cancel).unwrap().regions.is_empty());
    let r = declip::declip(doc, 0..0, ChannelMask::ALL, &Params::default(), Crossfades::NONE, &cancel).unwrap();
    assert!(r.edit.is_noop());
}

#[test]
fn a_selection_and_a_channel_mask_limit_the_scan() {
    let f = fixture();
    let tmp = TempDir::new("limit");
    let e = editor(&tmp.0, &f.clipped);
    let doc = e.history.current();
    let cancel = AtomicBool::new(false);
    let left = declip::scan(doc, 0..0, ChannelMask::only(0), &Params::default(), &cancel).unwrap();
    assert!(left.regions.iter().all(|r| r.channel == 0) && !left.regions.is_empty());
    let part = declip::scan(doc, 1000..20_000, ChannelMask::ALL, &Params::default(), &cancel).unwrap();
    assert!(!part.regions.is_empty() && part.regions.iter().all(|r| r.start >= 1000 && r.end() <= 20_000));
}

#[test]
fn out_of_range_params_are_refused() {
    let tmp = TempDir::new("params");
    let e = editor(&tmp.0, &[sine(1000, 1.5, 0.0)]);
    let doc = e.history.current();
    let cancel = AtomicBool::new(false);
    for bad in [
        Params { threshold_db: 0.5, min_run: 3 },
        Params { threshold_db: -100.0, min_run: 3 },
        Params { threshold_db: f64::NAN, min_run: 3 },
        Params { threshold_db: -0.1, min_run: 0 },
        Params { threshold_db: -0.1, min_run: 1 },
        Params { threshold_db: -0.1, min_run: 100_000 },
    ] {
        assert!(declip::scan(doc, 0..0, ChannelMask::ALL, &bad, &cancel).is_err(), "{bad:?}");
        assert!(declip::declip(doc, 0..0, ChannelMask::ALL, &bad, Crossfades::NONE, &cancel).is_err(), "{bad:?}");
    }
}

#[test]
fn the_action_runs_scan_and_repair_in_one_undo_step() {
    let f = fixture();
    let tmp = TempDir::new("action");
    let mut e = editor(&tmp.0, &f.clipped);
    let id = by_name("diagnostics.declip").expect("in the action table").id;
    let out = e.run(id, 0..0).unwrap();
    assert!(out.doc_changed);
    assert_eq!(e.history.undo_label(), Some("DeClipper"));
    assert!(now(&e).iter().flatten().any(|x| x.abs() > 1.0));
    e.history.undo();
    assert_eq!(now(&e), f.clipped);
}
