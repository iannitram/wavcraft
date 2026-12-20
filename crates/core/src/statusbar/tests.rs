//! Unit tests for status bar field visibility, settings serialization, and byte-size helpers.

use super::*;
use soundcraft_audio_io::SampleFormat;

#[test]
fn a_new_install_shows_what_the_bar_always_showed() {
    let f = StatusFields::default();
    assert!(f.is_shown(StatusField::SampleRate) && f.is_shown(StatusField::Duration) && f.is_shown(StatusField::Selection));
    assert!(!f.is_shown(StatusField::FileSize) && !f.is_shown(StatusField::FreeSpace));
}

#[test]
fn show_and_hide_change_only_that_field() {
    let mut f = StatusFields::default();
    f.set(StatusField::FileSize, true);
    f.set(StatusField::Channels, false);
    assert!(f.is_shown(StatusField::FileSize) && !f.is_shown(StatusField::Channels) && f.is_shown(StatusField::Duration));
    f.set(StatusField::FileSize, true);
    assert_eq!(f.shown().iter().filter(|x| **x == StatusField::FileSize).count(), 1);
}

#[test]
fn the_settings_list_round_trips_and_ignores_what_it_does_not_know() {
    let mut f = StatusFields::default();
    f.set(StatusField::FreeSpace, true);
    f.set(StatusField::Name, false);
    assert_eq!(StatusFields::parse_list(&f.to_list()), f);
    assert_eq!(StatusFields::parse_list(""), StatusFields::parse_list(" , nonsense"), "none shown");
    assert!(StatusFields::parse_list("").shown().is_empty());
    let p = StatusFields::parse_list("Sample-Rate, file size ,bogus,duration");
    assert_eq!(p.shown(), vec![StatusField::SampleRate, StatusField::FileSize, StatusField::Duration]);
}

#[test]
fn every_field_has_its_own_bit_and_a_name_that_parses_back() {
    let mut all = StatusFields::parse_list("");
    for f in StatusField::ALL {
        assert_eq!(StatusField::parse(f.key()), Some(f));
        assert!(!all.is_shown(f));
        all.set(f, true);
    }
    assert_eq!(all.shown().len(), StatusField::ALL.len());
}

#[test]
fn size_is_frames_times_channels_times_the_sample_size() {
    assert_eq!(uncompressed_bytes(48_000, 2, SampleFormat::Int24), 288_000);
    assert_eq!(uncompressed_bytes(10, 1, SampleFormat::Float64), 80);
    assert_eq!(uncompressed_bytes(u64::MAX, 2, SampleFormat::Int16), u64::MAX);
    assert_eq!(sample_label(SampleFormat::Float32), "32-bit float");
    assert_eq!(sample_label(SampleFormat::Int24), "24-bit");
}
