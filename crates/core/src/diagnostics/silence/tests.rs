use super::types::ms_to_frames;
use super::{LABEL, MAX_STRETCHES, SilenceError, SilenceParams, Stretch, excess};

#[test]
fn default_params_are_valid() {
    let p = SilenceParams::default();
    assert_eq!(p, SilenceParams { threshold_db: -48.0, min_len_ms: 500, keep_ms: 150 });
    assert!(p.check().is_ok());
}

#[test]
fn check_rejects_invalid_params() {
    let mut p = SilenceParams { threshold_db: 0.0, ..SilenceParams::default() };
    assert!(p.check().is_ok());

    for bad in [0.1, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        p.threshold_db = bad;
        assert!(matches!(p.check(), Err(SilenceError::BadParams(_))));
    }

    p = SilenceParams { min_len_ms: 0, ..SilenceParams::default() };
    assert!(matches!(p.check(), Err(SilenceError::BadParams(_))));
}

#[test]
fn ms_to_frames_rounds_up() {
    assert_eq!(ms_to_frames(0, 48_000), 0);
    assert_eq!(ms_to_frames(500, 48_000), 24_000);
    assert_eq!(ms_to_frames(150, 48_000), 7_200);
    assert_eq!(ms_to_frames(1, 44_100), 45);
}

#[test]
fn excess_splits_keep_across_both_ends() {
    let stretches = [Stretch { start: 0, len: 100 }, Stretch { start: 200, len: 500 }, Stretch { start: 900, len: 50 }];
    assert_eq!(excess(&stretches, 100), vec![250..650]);
    assert_eq!(excess(&stretches, 101), vec![250..649]);
    assert_eq!(excess(&stretches, 0), vec![0..100, 200..700, 900..950]);
    assert!(excess(&[], 100).is_empty());
}

#[test]
fn error_display_messages_and_label() {
    assert_eq!(LABEL, "Delete Silence");
    assert_eq!(SilenceError::BadParams("bad".to_string()).to_string(), "bad");
    assert!(SilenceError::AllSilent.to_string().contains("below the threshold"));
    assert!(SilenceError::TooMany.to_string().contains(&MAX_STRETCHES.to_string()));
}
