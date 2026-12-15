//! G3 (#38): Match Loudness offers Audition's AES speech preset (-18 LUFS, -1 dBTP) beside Podcast
//! and Broadcast (docs/v1/audition-behaviour.md, "WavCraft v1").

use wavcraft_core::match_loudness::{PRESETS, Target};

#[test]
fn the_presets_end_with_aes_speech_at_minus_18_lufs() {
    let names: Vec<&str> = PRESETS.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["Podcast (-16 LUFS, -1 dBTP)", "Broadcast (-23 LUFS, -1 dBTP)", "AES speech (-18 LUFS, -1 dBTP)"]);
}

#[test]
fn aes_speech_is_the_podcast_settings_at_minus_18_lufs() {
    let aes = PRESETS.iter().find(|(name, _)| name.starts_with("AES speech")).map(|(_, target)| *target);
    assert_eq!(aes, Some(Target { lufs: -18.0, ..Target::PODCAST }));
}

#[test]
fn no_two_presets_are_the_same_target() {
    for (i, (_, a)) in PRESETS.iter().enumerate() {
        for (_, b) in PRESETS.iter().skip(i + 1) {
            assert_ne!(a, b, "the panel finds the picked preset by comparing targets");
        }
    }
}
