use super::{APP_ID, window_icon};

#[test]
fn app_id_matches_desktop_entry() {
    assert_eq!(APP_ID, "app.wavcraft.WavCraft");
}

#[test]
fn window_icon_has_expected_dimensions_and_content() {
    let icon = window_icon();
    assert_eq!((icon.width, icon.height), (64, 64));
    assert_eq!(icon.rgba.len(), 64 * 64 * 4);
    // Corner pixel is transparent; center pixel hits the accent waveform bar.
    assert_eq!(icon.rgba[3], 0);
    let center = (32 * 64 + 32) * 4;
    assert_eq!(icon.rgba[center + 3], 255);
    assert!(icon.rgba[center] > 200, "expected amber accent center, got {:?}", &icon.rgba[center..center + 4]);
}
