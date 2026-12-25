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
    /// Preferences: the page list's width, the page area's height and a device or choice field's
    /// width.
    pub preferences_list_width: f32,
    pub preferences_page_height: f32,
    pub preferences_field_width: f32,
    /// The least width of a dialog's buttons, and the most a folder path takes in a dialog.
    pub dialog_button_width: f32,
    pub dialog_path_width: f32,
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
    pub eq_gain_slider_inset: f32,
    pub eq_band_switch_width: f32,
    pub eq_band_switch_height: f32,
    /// Effects Rack preset name field and the marker name field's widths.
    pub rack_preset_name_width: f32,
    pub marker_name_width: f32,
}
