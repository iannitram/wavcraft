use cpal::{SampleFormat, SupportedBufferSize, SupportedStreamConfig, SupportedStreamConfigRange};

use super::first_format;
use super::format::{choose, monitor_select, select};

#[test]
fn the_first_take_has_the_mics_channel_count() {
    let f = first_format(Some(2));
    assert_eq!((f.rate, f.channels, f.bits), (48_000, 2, 24));
    assert_eq!(first_format(None).channels, 1, "no device: mono");
    assert_eq!(first_format(Some(0)).channels, 1, "at least one channel");
    assert_eq!(first_format(Some(12)).channels, 8, "at most eight channels");
}

#[test]
fn a_named_input_that_is_gone_falls_back_to_the_default() {
    let names: Vec<String> = ["Built-in", "USB Mic"].iter().map(|s| s.to_string()).collect();
    assert_eq!(crate::player::pick(Some("USB Mic"), &names), Some(1));
    assert_eq!(crate::player::pick(Some("Unplugged Mic"), &names), None, "the default input is used");
}

/// A device listing of one range per `(channels, format)`, all at 44.1 to 48 kHz.
fn listing(entries: &[(u16, SampleFormat)]) -> impl Iterator<Item = SupportedStreamConfigRange> {
    entries.iter().map(|&(ch, f)| SupportedStreamConfigRange::new(ch, 44_100, 48_000, SupportedBufferSize::Unknown, f))
}

/// The `(channels, format)` picked at 48 kHz for a two-channel take.
fn picked(entries: &[(u16, SampleFormat)]) -> Option<(u16, SampleFormat)> {
    choose(listing(entries), |c| c == 2, 48_000).map(|c| (c.channels(), c.sample_format()))
}

#[test]
fn an_unusable_format_listed_first_is_passed_over() {
    use SampleFormat::{I16, I24, U8};
    assert_eq!(picked(&[(2, U8), (2, I24), (2, I16)]), Some((2, I16)));
    assert_eq!(picked(&[(2, U8), (2, I24)]), None);
}

#[test]
fn the_best_usable_depth_wins_over_the_listed_order() {
    use SampleFormat::{F32, I16, I32, U16};
    assert_eq!(picked(&[(2, U16), (2, I16), (2, I32)]), Some((2, I32)));
    assert_eq!(picked(&[(2, I16), (2, I32), (2, F32)]), Some((2, F32)));
    assert_eq!(picked(&[(1, F32), (2, I16)]), Some((2, I16)), "the channel count still has to fit");
    assert_eq!(choose(listing(&[(2, F32)]), |_| true, 96_000).map(|c| c.sample_format()), None, "and the rate");
}

#[test]
fn an_unusable_default_format_gives_way_to_one_that_opens() {
    use SampleFormat::{I16, I24};
    let open = |ranges: &[(u16, SampleFormat)], rate: u32| {
        let default = || Ok(SupportedStreamConfig::new(2, rate, SupportedBufferSize::Unknown, I24));
        let ranges: Vec<_> = listing(ranges).collect();
        select(&ranges, default, "mic", first_format(Some(2))).map(|c| (c.sample_format(), c.sample_rate()))
    };
    assert_eq!(open(&[(2, I24), (2, I16)], 44_100), Ok((I16, 48_000)), "as a first take would");
    assert_eq!(open(&[(1, I16)], 48_000), Ok((I24, 48_000)), "nothing fits: the default is left to fail by name");
}

#[test]
fn metering_keeps_the_devices_own_rate() {
    use SampleFormat::{I16, I24};
    let open = |format, ranges: &[(u16, SampleFormat)]| {
        let default = Ok(SupportedStreamConfig::new(2, 44_100, SupportedBufferSize::Unknown, format));
        let ranges: Vec<_> = listing(ranges).collect();
        monitor_select(&ranges, default, "mic").map(|c| (c.sample_format(), c.sample_rate()))
    };
    assert_eq!(open(I16, &[(2, I16)]), Ok((I16, 44_100)), "48 kHz is listed and not asked for");
    assert_eq!(open(I24, &[(2, I24), (2, I16)]), Ok((I16, 44_100)), "only the format has to change");
}
