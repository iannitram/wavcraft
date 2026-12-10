//! L1.18 (locked): the message shown when a transcription run has no engine is user-facing build
//! or model status, with exact wording, and never tells the user to set an environment variable.

use crate::transcript_run::unavailable_status;

#[test]
fn a_build_without_the_feature_tells_the_user_to_rebuild() {
    assert_eq!(unavailable_status(false), "Transcription is not available in this build; rebuild with the whisper feature to enable it.");
}

#[test]
fn a_build_with_the_feature_tells_the_user_to_get_the_model() {
    assert_eq!(unavailable_status(true), "Transcription needs its speech model; download the whisper base model to enable it.");
}

#[test]
fn the_two_statuses_are_different_and_name_neither_the_variable_nor_a_setting() {
    // Catches: one constant returned for both builds, and any leftover developer instruction.
    let without = unavailable_status(false);
    let with = unavailable_status(true);
    assert_ne!(without, with);
    for status in [without, with] {
        assert!(!status.contains("WAVCRAFT_FAKE_SPEECH"), "status names the developer variable: {status}");
        assert!(!status.contains('='), "status looks like an environment-variable instruction: {status}");
        assert!(status.contains("Transcription"), "status is not a sentence about transcription: {status}");
    }
}
