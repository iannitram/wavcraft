//! The MP3 export options and the check that a rate, channel count and options triple can be
//! encoded as MP3 (#1311, #1693). Pure: no file, no encoder.

use wavcraft_core::mp3_options::{MP3_BITRATES, MP3_DEFAULT_BITRATE, Mp3Options, mp3_check, mp3_target_rate};

#[test]
fn the_v1_choices() {
    assert_eq!(MP3_BITRATES, [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320]);
    assert_eq!(MP3_DEFAULT_BITRATE, 192);

    let stereo_192 = Mp3Options { bitrate_kbps: 192, mono: false };
    let mono_128 = Mp3Options { bitrate_kbps: 128, mono: true };

    // Stereo in, stereo out; mono forced on a stereo source gives one channel.
    assert_eq!(mp3_check(44100, 2, stereo_192), Ok(2));
    assert_eq!(mp3_check(48000, 2, mono_128), Ok(1));

    // Non-MP3 rates are accepted and mapped to a matching MPEG-1 rate.
    assert_eq!(mp3_check(96000, 2, stereo_192), Ok(2));
    assert_eq!(mp3_check(88200, 2, stereo_192), Ok(2));
    assert_eq!(mp3_target_rate(32_000), Some(32_000));
    assert_eq!(mp3_target_rate(44_100), Some(44_100));
    assert_eq!(mp3_target_rate(48_000), Some(48_000));
    assert_eq!(mp3_target_rate(88_200), Some(44_100));
    assert_eq!(mp3_target_rate(96_000), Some(48_000));
    assert_eq!(mp3_target_rate(192_000), Some(48_000));
    assert_eq!(mp3_target_rate(22_050), Some(44_100));
    assert_eq!(mp3_target_rate(24_000), Some(48_000));
    assert_eq!(mp3_target_rate(16_000), Some(32_000));
    assert_eq!(mp3_target_rate(0), None);

    // Zero sample rate is refused.
    assert!(mp3_check(0, 2, stereo_192).is_err());

    // More than two channels.
    let err = mp3_check(44100, 6, stereo_192).unwrap_err();
    assert!(err.contains("mono or stereo"), "{err}");

    // A bitrate that is not in the list.
    let off_list = Mp3Options { bitrate_kbps: 100, mono: false };
    assert!(mp3_check(44100, 2, off_list).is_err());
}
