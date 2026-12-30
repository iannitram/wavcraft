//! C171: the master output mode (mono / stereo / 5.1), core only. The mode enum and its channel
//! counts, the model-format mapping, parsing of the verb words, and the folds down to mono.

use wavcraft_core::mix::downmix::downmix_51_to_stereo_raw;
use wavcraft_core::multitrack::MtError;
use wavcraft_core::multitrack::master_mode::{MODE_LIST, MasterMode, buffers_51_to_mono, downmix_51_to_mono, stereo_buffers_to_mono, stereo_to_mono};
use wavcraft_core::multitrack::soundcraft_model::ChannelFormat;

#[path = "master_mode/downmix.rs"]
mod downmix;

const K: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Returns whether two sample values agree within floating-point tolerance.
fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-6
}

/// Formats a result for assertion messages without unwrapping.
fn msg(e: Result<impl std::fmt::Debug, MtError>) -> String {
    match e {
        Ok(v) => format!("OK {v:?}"),
        Err(e) => e.0,
    }
}

const ALL: [MasterMode; 3] = [MasterMode::Mono, MasterMode::Stereo, MasterMode::Surround51];

#[test]
fn channel_counts_are_one_two_and_six() {
    assert_eq!(MasterMode::Mono.channels(), 1);
    assert_eq!(MasterMode::Stereo.channels(), 2);
    assert_eq!(MasterMode::Surround51.channels(), 6);
}

#[test]
fn each_mode_maps_to_the_models_format_and_back() {
    assert_eq!(MasterMode::Mono.format(), ChannelFormat::Mono);
    assert_eq!(MasterMode::Stereo.format(), ChannelFormat::Stereo);
    assert_eq!(MasterMode::Surround51.format(), ChannelFormat::Surround51);
    for m in ALL {
        assert_eq!(MasterMode::from_format(m.format()), Ok(m));
        assert_eq!(m.format().channels(), m.channels(), "the model agrees on the width");
    }
}

#[test]
fn formats_that_are_not_a_master_mode_are_refused() {
    for f in [
        ChannelFormat::Lcr,
        ChannelFormat::Quad,
        ChannelFormat::Lcrs,
        ChannelFormat::Surround50,
        ChannelFormat::Surround71,
        ChannelFormat::Ambisonics(1),
    ] {
        let m = msg(MasterMode::from_format(f));
        assert!(m.contains(MODE_LIST), "{f:?}: {m}");
    }
    assert_eq!(MODE_LIST, "mono, stereo or 5.1");
}

#[test]
fn names_are_the_verb_words() {
    assert_eq!(MasterMode::Mono.name(), "mono");
    assert_eq!(MasterMode::Stereo.name(), "stereo");
    assert_eq!(MasterMode::Surround51.name(), "5.1");
    for m in ALL {
        assert_eq!(MasterMode::parse(m.name()), Ok(m), "a name parses back");
    }
}

#[test]
fn parse_takes_the_three_words_in_any_case() {
    assert_eq!(MasterMode::parse("mono"), Ok(MasterMode::Mono));
    assert_eq!(MasterMode::parse("stereo"), Ok(MasterMode::Stereo));
    assert_eq!(MasterMode::parse("5.1"), Ok(MasterMode::Surround51));
    assert_eq!(MasterMode::parse("MONO"), Ok(MasterMode::Mono));
    assert_eq!(MasterMode::parse("Stereo"), Ok(MasterMode::Stereo));
    assert_eq!(MasterMode::parse("sTeReO"), Ok(MasterMode::Stereo));
    assert_eq!(MasterMode::parse("mOnO"), Ok(MasterMode::Mono));
}

#[test]
fn parse_refuses_everything_else_with_the_list_and_the_input() {
    for bad in ["", " ", "5", "51", "5.1.", "5,1", "5.0", "7.1", "surround", "quad", " mono", "mono ", "stereo\n", "mono,stereo", "monoo", "stere"] {
        let m = msg(MasterMode::parse(bad));
        assert!(m.contains(MODE_LIST), "{bad:?}: {m}");
        assert!(m.contains(&format!("{bad:?}")), "the input is quoted: {m}");
    }
}
