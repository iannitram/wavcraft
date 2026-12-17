#[cfg(not(test))]
use std::sync::atomic::{AtomicBool, Ordering};

/// The named sizes the UI lays out with (M3), in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The navigator strip's height.
    pub nav_height: f32,
    /// The time ruler's height.
    pub ruler_height: f32,
    /// The frequency ruler's width.
    pub freq_ruler_width: f32,
    /// The amplitude ruler's width.
    pub amp_ruler_width: f32,
    /// How far either side of a handle edge or a marker flag a press grabs it.
    pub handle_grab: f32,
    /// The least height of a button or other control.
    pub control_height: f32,
    /// Small text.
    pub text_small: f32,
    /// Spacing, from extra small to large.
    pub space_xs: f32,
    pub space_3: f32,
    pub space_s: f32,
    pub space_m: f32,
    pub space_l: f32,
    /// Six-point spacing.
    pub space_6: f32,
    /// Ten-point spacing.
    pub space_10: f32,
    /// One-pixel hairline width.
    pub line_width: f32,
    /// Text sizes used by compact UI labels, standard text and the time readout.
    pub text_9: f32,
    pub text_10: f32,
    pub text_12: f32,
    pub text_14: f32,
    pub text_large: f32,
    /// Preferences dialog width.
    pub preferences_dialog_width: f32,
    /// Preferences: the page list's width, the page area's height, the OK button's width and a
    /// device or choice field's width.
    pub preferences_list_width: f32,
    pub preferences_page_height: f32,
    pub preferences_ok_width: f32,
    pub preferences_field_width: f32,
    /// Floating panel minimum size.
    pub float_min_width: f32,
    pub float_min_height: f32,
    /// About, keyboard shortcuts, batch, diagnostics and statistics dialog dimensions.
    pub about_dialog_width: f32,
    pub about_dialog_height: f32,
    pub shortcuts_dialog_width: f32,
    pub shortcuts_dialog_height: f32,
    pub shortcut_editor_width: f32,
    pub shortcut_key_unit: f32,
    pub batch_dialog_width: f32,
    pub diagnostics_dialog_width: f32,
    pub diagnostics_anchor_offset_y: f32,
    pub stats_dialog_width: f32,
    /// The amplitude HUD's approximate size and its fallback inset from the window corner.
    pub amplitude_hud_width: f32,
    pub amplitude_hud_height: f32,
    pub amplitude_hud_inset: f32,
    /// Widths of text inputs and progress bars.
    pub text_field_tiny_width: f32,
    pub text_field_compact_width: f32,
    pub text_field_short_width: f32,
    pub text_field_small_width: f32,
    pub text_field_narrow_width: f32,
    pub text_field_mid_width: f32,
    pub text_field_name_width: f32,
    pub text_field_standard_width: f32,
    pub text_field_medium_width: f32,
    pub text_field_preset_width: f32,
    pub text_field_wide_width: f32,
    pub text_field_pattern_width: f32,
    pub progress_width: f32,
    /// Time readout input width.
    pub time_input_width: f32,
    /// Compact channel label and ruler button dimensions.
    pub channel_chip_width: f32,
    pub channel_chip_height: f32,
    pub channel_button_width: f32,
    pub channel_button_height: f32,
    /// Right-side video and metadata panel widths and mixer panel height.
    pub video_panel_width: f32,
    pub metadata_panel_width: f32,
    pub mixer_panel_height: f32,
    /// The hit area at the intersection of dock dividers and the spectral split divider height.
    pub divider_corner_hit_size: f32,
    pub spectral_divider_height: f32,
    /// Width and height of the menu button in an editor panel.
    pub panel_menu_button_width: f32,
    pub panel_menu_button_height: f32,
    /// Meter strip, mixer meter and Episode Check finding row dimensions.
    pub meter_panel_height: f32,
    pub mixer_meter_width: f32,
    pub mixer_meter_height: f32,
    pub finding_row_height: f32,
    /// Multitrack timeline layout dimensions.
    pub multitrack_header_width: f32,
    pub multitrack_row_height: f32,
    pub multitrack_ruler_height: f32,
    pub multitrack_clip_tag_height: f32,
    /// Two-pane workbench layout dimensions.
    pub workbench_left_width: f32,
    pub workbench_bottom_height: f32,
    pub workbench_selection_width: f32,
    pub workbench_transport_height: f32,
    pub workbench_timecode_size: f32,
    pub workbench_mt_nav_height: f32,
    /// Half-point text sizes and extra spacing used by the Mixer, Parametric EQ and Multitrack.
    pub text_8_5: f32,
    pub text_9_5: f32,
    pub text_10_5: f32,
    pub space_5: f32,
    pub space_14: f32,
    pub space_16: f32,
    /// Console Mixer: fader width, fader cap size, meter strip width and the track-colour bar.
    pub mixer_fader_width: f32,
    pub mixer_fader_cap_width: f32,
    pub mixer_fader_cap_height: f32,
    pub mixer_meter_strip_width: f32,
    pub mixer_colour_bar_height: f32,
    /// Multitrack Effects Rack: power switch size and the EQ curve's size.
    pub mt_rack_power_size: f32,
    pub mt_rack_curve_width: f32,
    pub mt_rack_curve_height: f32,
    /// Multitrack: playhead cap size and the track-name field's width.
    pub multitrack_playhead_cap: f32,
    pub multitrack_track_name_width: f32,
    /// Parametric EQ window: preset name field, gap before the gain fader, Close/Apply button
    /// size, gain-slider inset and band on/off switch size.
    pub eq_preset_name_width: f32,
    pub eq_gain_gap: f32,
    pub eq_button_width: f32,
    pub eq_button_height: f32,
    pub eq_gain_slider_inset: f32,
    pub eq_band_switch_width: f32,
    pub eq_band_switch_height: f32,
    /// Effects Rack preset name field and the marker name field's widths.
    pub rack_preset_name_width: f32,
    pub marker_name_width: f32,
}

/// The sizes as drawn with Large controls off.
pub const DEFAULT_METRICS: Metrics = Metrics {
    nav_height: 34.0,
    ruler_height: 22.0,
    freq_ruler_width: 54.0,
    amp_ruler_width: 60.0,
    handle_grab: 6.0,
    control_height: 18.0,
    text_small: 11.0,
    space_xs: 2.0,
    space_3: 3.0,
    space_s: 4.0,
    space_m: 8.0,
    space_l: 12.0,
    space_6: 6.0,
    space_10: 10.0,
    line_width: 1.0,
    text_9: 9.0,
    text_10: 10.0,
    text_12: 12.0,
    text_14: 14.0,
    text_large: 34.0,
    preferences_dialog_width: 760.0,
    preferences_list_width: 160.0,
    preferences_page_height: 460.0,
    preferences_ok_width: 64.0,
    preferences_field_width: 300.0,
    float_min_width: 160.0,
    float_min_height: 100.0,
    about_dialog_width: 640.0,
    about_dialog_height: 480.0,
    shortcuts_dialog_width: 420.0,
    shortcuts_dialog_height: 560.0,
    shortcut_editor_width: 460.0,
    shortcut_key_unit: 27.0,
    batch_dialog_width: 520.0,
    diagnostics_dialog_width: 420.0,
    diagnostics_anchor_offset_y: 40.0,
    stats_dialog_width: 420.0,
    amplitude_hud_width: 260.0,
    amplitude_hud_height: 90.0,
    amplitude_hud_inset: 8.0,
    text_field_tiny_width: 36.0,
    text_field_compact_width: 40.0,
    text_field_short_width: 48.0,
    text_field_small_width: 70.0,
    text_field_narrow_width: 80.0,
    text_field_mid_width: 90.0,
    text_field_name_width: 110.0,
    text_field_standard_width: 120.0,
    text_field_medium_width: 140.0,
    text_field_preset_width: 150.0,
    text_field_wide_width: 160.0,
    text_field_pattern_width: 180.0,
    progress_width: 120.0,
    time_input_width: 260.0,
    channel_chip_width: 34.0,
    channel_chip_height: 14.0,
    channel_button_width: 26.0,
    channel_button_height: 16.0,
    video_panel_width: 360.0,
    metadata_panel_width: 260.0,
    mixer_panel_height: 260.0,
    divider_corner_hit_size: 20.0,
    spectral_divider_height: 8.0,
    panel_menu_button_width: 26.0,
    panel_menu_button_height: 20.0,
    meter_panel_height: 54.0,
    mixer_meter_width: 12.0,
    mixer_meter_height: 120.0,
    finding_row_height: 28.0,
    multitrack_header_width: 246.0,
    multitrack_row_height: 96.0,
    multitrack_ruler_height: 22.0,
    multitrack_clip_tag_height: 14.0,
    workbench_left_width: 268.0,
    workbench_bottom_height: 92.0,
    workbench_selection_width: 290.0,
    workbench_transport_height: 32.0,
    workbench_timecode_size: 20.0,
    workbench_mt_nav_height: 28.0,
    text_8_5: 8.5,
    text_9_5: 9.5,
    text_10_5: 10.5,
    space_5: 5.0,
    space_14: 14.0,
    space_16: 16.0,
    mixer_fader_width: 42.0,
    mixer_fader_cap_width: 16.0,
    mixer_fader_cap_height: 22.0,
    mixer_meter_strip_width: 38.0,
    mixer_colour_bar_height: 5.0,
    mt_rack_power_size: 18.0,
    mt_rack_curve_width: 380.0,
    mt_rack_curve_height: 140.0,
    multitrack_playhead_cap: 9.0,
    multitrack_track_name_width: 105.0,
    eq_preset_name_width: 130.0,
    eq_gain_gap: 120.0,
    eq_button_width: 68.0,
    eq_button_height: 22.0,
    eq_gain_slider_inset: 18.0,
    eq_band_switch_width: 34.0,
    eq_band_switch_height: 20.0,
    rack_preset_name_width: 82.0,
    marker_name_width: 220.0,
};

/// The least size of a touch target with Large controls on (M4).
const TOUCH_TARGET: f32 = 44.0;

/// The sizes with Large controls on (`large`) or off: on, every control is at least 44 px high
/// and a handle grabs 22 px either side, a 44 px target.
pub fn metrics_for(large: bool) -> Metrics {
    if large { Metrics { control_height: TOUCH_TARGET, handle_grab: TOUCH_TARGET / 2.0, ..DEFAULT_METRICS } } else { DEFAULT_METRICS }
}

/// Whether Large controls is on. The app sets it from the setting.
#[cfg(not(test))]
static LARGE_SHOWING: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static LARGE_SHOWING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Turn Large controls on or off for everything that reads [`metrics`].
pub fn set_large(large: bool) {
    #[cfg(not(test))]
    LARGE_SHOWING.store(large, Ordering::Relaxed);
    #[cfg(test)]
    LARGE_SHOWING.with(|l| l.set(large));
}

/// The sizes in use now. Panels call this when they lay out or hit-test.
pub fn metrics() -> Metrics {
    #[cfg(not(test))]
    let large = LARGE_SHOWING.load(Ordering::Relaxed);
    #[cfg(test)]
    let large = LARGE_SHOWING.with(std::cell::Cell::get);
    metrics_for(large)
}
