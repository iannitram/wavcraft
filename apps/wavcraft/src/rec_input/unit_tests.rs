use super::first_format;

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
