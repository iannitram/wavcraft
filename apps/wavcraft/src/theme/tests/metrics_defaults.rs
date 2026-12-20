//! Default UI metrics values and positivity checks.

use super::*;

#[test]
fn metrics_have_the_default_values() {
    let m = metrics_for(false);
    assert_eq!(m.nav_height, 34.0);
    assert_eq!(m.ruler_height, 22.0);
    assert_eq!(m.handle_grab, 6.0);
    assert_eq!(m.space_m, 8.0);
    assert_eq!(m.space_3, 3.0);
    assert_eq!(m.space_6, 6.0);
    assert_eq!(m.space_10, 10.0);
    assert_eq!(m.line_width, 1.0);
    assert_eq!((m.text_9, m.text_10, m.text_12, m.text_14, m.text_large), (9.0, 10.0, 12.0, 14.0, 34.0));
    assert_eq!(m.preferences_dialog_width, 760.0);
    assert_eq!((m.float_min_width, m.float_min_height), (160.0, 100.0));
    assert_eq!((m.about_dialog_width, m.about_dialog_height), (640.0, 480.0));
    assert_eq!((m.shortcuts_dialog_width, m.shortcuts_dialog_height), (420.0, 560.0));
    assert_eq!((m.shortcut_editor_width, m.shortcut_key_unit), (460.0, 27.0));
    assert_eq!((m.batch_dialog_width, m.diagnostics_dialog_width, m.diagnostics_anchor_offset_y, m.stats_dialog_width), (520.0, 420.0, 40.0, 420.0));
    assert_eq!((m.amplitude_hud_width, m.amplitude_hud_height, m.amplitude_hud_inset), (260.0, 90.0, 8.0));
    assert_eq!((m.text_field_tiny_width, m.text_field_compact_width, m.text_field_short_width, m.text_field_small_width), (36.0, 40.0, 48.0, 70.0));
    assert_eq!((m.text_field_narrow_width, m.text_field_mid_width, m.text_field_name_width, m.text_field_standard_width), (80.0, 90.0, 110.0, 120.0));
    assert_eq!(
        (m.text_field_medium_width, m.text_field_preset_width, m.text_field_wide_width, m.text_field_pattern_width),
        (140.0, 150.0, 160.0, 180.0)
    );
    assert_eq!(m.progress_width, 120.0);
    assert_eq!(m.time_input_width, 260.0);
    assert_eq!((m.channel_chip_width, m.channel_chip_height), (34.0, 14.0));
    assert_eq!((m.channel_button_width, m.channel_button_height), (26.0, 16.0));
    assert_eq!(m.video_panel_width, 360.0);
    assert_eq!(m.metadata_panel_width, 260.0);
    assert_eq!(m.mixer_panel_height, 260.0);
    assert_eq!((m.divider_corner_hit_size, m.spectral_divider_height), (20.0, 8.0));
    assert_eq!((m.panel_menu_button_width, m.panel_menu_button_height), (26.0, 20.0));
    assert_eq!((m.meter_panel_height, m.mixer_meter_width, m.mixer_meter_height, m.finding_row_height), (54.0, 12.0, 120.0, 28.0));
    assert_eq!(
        (m.multitrack_header_width, m.multitrack_row_height, m.multitrack_ruler_height, m.multitrack_clip_tag_height),
        (246.0, 96.0, 22.0, 14.0)
    );
    let all = [
        m.nav_height,
        m.ruler_height,
        m.freq_ruler_width,
        m.amp_ruler_width,
        m.handle_grab,
        m.control_height,
        m.text_small,
        m.space_xs,
        m.space_3,
        m.space_s,
        m.space_m,
        m.space_l,
        m.space_6,
        m.space_10,
        m.line_width,
        m.text_9,
        m.text_10,
        m.text_12,
        m.text_14,
        m.text_large,
        m.preferences_dialog_width,
        m.preferences_list_width,
        m.preferences_page_height,
        m.preferences_ok_width,
        m.preferences_field_width,
        m.float_min_width,
        m.float_min_height,
        m.about_dialog_width,
        m.about_dialog_height,
        m.shortcuts_dialog_width,
        m.shortcuts_dialog_height,
        m.shortcut_editor_width,
        m.shortcut_key_unit,
        m.batch_dialog_width,
        m.diagnostics_dialog_width,
        m.diagnostics_anchor_offset_y,
        m.stats_dialog_width,
        m.amplitude_hud_width,
        m.amplitude_hud_height,
        m.amplitude_hud_inset,
        m.text_field_tiny_width,
        m.text_field_compact_width,
        m.text_field_short_width,
        m.text_field_small_width,
        m.text_field_narrow_width,
        m.text_field_mid_width,
        m.text_field_name_width,
        m.text_field_standard_width,
        m.text_field_medium_width,
        m.text_field_preset_width,
        m.text_field_wide_width,
        m.text_field_pattern_width,
        m.progress_width,
        m.time_input_width,
        m.channel_chip_width,
        m.channel_chip_height,
        m.channel_button_width,
        m.channel_button_height,
        m.video_panel_width,
        m.metadata_panel_width,
        m.mixer_panel_height,
        m.divider_corner_hit_size,
        m.spectral_divider_height,
        m.panel_menu_button_width,
        m.panel_menu_button_height,
        m.meter_panel_height,
        m.mixer_meter_width,
        m.mixer_meter_height,
        m.finding_row_height,
        m.multitrack_header_width,
        m.multitrack_row_height,
        m.multitrack_ruler_height,
        m.multitrack_clip_tag_height,
        m.text_8_5,
        m.text_9_5,
        m.text_10_5,
        m.space_5,
        m.space_14,
        m.space_16,
        m.mixer_fader_width,
        m.mixer_fader_cap_width,
        m.mixer_fader_cap_height,
        m.mixer_meter_strip_width,
        m.mixer_colour_bar_height,
        m.mt_rack_power_size,
        m.mt_rack_curve_width,
        m.mt_rack_curve_height,
        m.multitrack_playhead_cap,
        m.multitrack_track_name_width,
        m.eq_preset_name_width,
        m.eq_gain_gap,
        m.eq_button_width,
        m.eq_button_height,
        m.eq_gain_slider_inset,
        m.eq_band_switch_width,
        m.eq_band_switch_height,
        m.rack_preset_name_width,
        m.marker_name_width,
    ];
    assert!(all.iter().all(|v| *v > 0.0), "every size is above 0: {all:?}");
    let _guard = SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    set_large(false);
    assert_eq!(metrics(), m, "metrics() gives the defaults with Large controls off");
}
