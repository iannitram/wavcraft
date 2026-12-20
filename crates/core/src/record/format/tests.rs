use super::*;

#[test]
fn rec_format_parses_and_refuses() {
    assert_eq!(RecFormat::parse_args("").unwrap(), RecFormat { rate: 48_000, channels: 1, bits: 24, inputs: 0 });
    assert_eq!(RecFormat::parse_args("ch=2 bits=16 rate=44100").unwrap(), RecFormat { rate: 44_100, channels: 2, bits: 16, inputs: 0 });
    assert!(RecFormat::parse_args("bits=20").is_err());
    assert!(RecFormat::parse_args("ch=0").is_err());
    assert!(RecFormat::parse_args("rate=5").is_err());
    assert!(RecFormat::parse_args("rate=abc").is_err());
    assert!(RecFormat::parse_args("speed=3").is_err());
    assert_eq!(RecFormat::default().bytes_per_second(), 144_000);
}

#[test]
fn inputs_are_parsed_and_channels_follow_them() {
    let f = RecFormat::parse_args("inputs=1,2,3,4").unwrap();
    assert_eq!((f.channels, f.inputs), (4, 0), "the first four inputs are the default pick");
    let f = RecFormat::parse_args("ch=2 inputs=3,4").unwrap();
    assert_eq!((f.channels, f.inputs, f.inputs_text().as_str()), (2, 0b1100, "3,4"));
    let f = RecFormat::parse_args("inputs=4,2").unwrap();
    assert_eq!(f.inputs_text(), "2,4", "the take's channels are in ascending input order");
    assert_eq!(RecFormat::parse_args("ch=4").unwrap().inputs_text(), "1,2,3,4");
    assert!(RecFormat::parse_args("ch=3 inputs=1,2").is_err(), "ch must match the choice");
    assert!(RecFormat::parse_args("inputs=0").is_err());
    assert!(RecFormat::parse_args("inputs=1,x").is_err());
    assert!(RecFormat::parse_args("inputs=1,2,3,4,5,6,7,8,9").is_err());
    assert!(RecFormat { rate: 48_000, channels: 2, bits: 16, inputs: 0b1 }.validate().is_err());
}

/// C034: a subset of a wider device lands in the take's channels in order.
#[test]
fn a_subset_of_the_device_inputs_is_gathered_in_order() {
    let fmt = RecFormat::parse_args("inputs=2,4").unwrap();
    let pick = fmt.pick();
    assert_eq!((pick.indices(), pick.needs_device_channels()), (&[1u8, 3][..], 4));
    // Four device channels, three frames: value = frame * 10 + channel.
    let src: Vec<f32> = (0..3).flat_map(|f| (0..4).map(move |c| (f * 10 + c) as f32)).collect();
    let mut out = [0.0f32; 6];
    assert_eq!(pick.gather(&src, 4, &mut out), 3);
    assert_eq!(out, [1.0, 3.0, 11.0, 13.0, 21.0, 23.0]);
    // Output room for two frames only: two frames are gathered, none overrun.
    let mut small = [0.0f32; 4];
    assert_eq!(pick.gather(&src, 4, &mut small), 2);
    // The default pick is the identity on the first channels.
    let id = RecFormat::parse_args("ch=2").unwrap().pick();
    let mut out2 = [0.0f32; 6];
    assert_eq!(id.gather(&src[..12], 4, &mut out2), 3);
    assert_eq!(out2, [0.0, 1.0, 10.0, 11.0, 20.0, 21.0]);
}
