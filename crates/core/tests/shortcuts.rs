//! The shortcut table (roadmap A295): one test per default shortcut, that its chord resolves to
//! the right command, plus the checks on the table as a whole.

use std::collections::HashSet;

use wavcraft_core::actions::{self, ActionId, TABLE};
use wavcraft_core::shortcuts::{BINDINGS, Command, Keymap, Shortcut, conflicts};

#[path = "shortcuts/table_checks.rs"]
mod table_checks;

/// Assert that `chord` and its Mac spelling resolve to `expected`.
fn resolves(chord: &str, expected: Command) {
    let map = Keymap::new();
    assert_eq!(map.resolve_text(chord), Ok(expected), "{chord}");
    // The Mac spelling of the same chord is the same chord.
    let mac = chord.replace("Ctrl", "Cmd");
    assert_eq!(map.resolve_text(&mac), Ok(expected), "{mac}");
}

macro_rules! shortcuts {
    ($($name:ident: $chord:literal => $command:expr;)*) => {
        $( #[test] fn $name() { resolves($chord, $command); } )*
        /// Every chord the tests above name, with its command.
        const LISTED: &[(&str, Command)] = &[$(($chord, $command)),*];
    };
}

use Command::{Action as A, Close, NoiseReductionDialog, Open, PlayStop, Save, SaveAs};

shortcuts! {
    open_ctrl_o: "Ctrl+O" => Open;
    save_ctrl_s: "Ctrl+S" => Save;
    save_as_ctrl_shift_s: "Ctrl+Shift+S" => SaveAs;
    play_stop_space: "Space" => PlayStop;
    shuttle_back_j: "J" => A(ActionId::ShuttleBack);
    shuttle_stop_k: "K" => A(ActionId::ShuttleStop);
    shuttle_forward_l: "L" => A(ActionId::ShuttleForward);
    undo_ctrl_z: "Ctrl+Z" => A(ActionId::Undo);
    close_ctrl_w: "Ctrl+W" => Close;
    redo_ctrl_shift_z: "Ctrl+Shift+Z" => A(ActionId::Redo);
    redo_ctrl_y: "Ctrl+Y" => A(ActionId::Redo);
    repeat_last_f3: "F3" => A(ActionId::RepeatLast);
    repeat_last_shift_r: "Shift+R" => A(ActionId::RepeatLast);
    spectral_up_ctrl_shift_up: "Ctrl+Shift+ArrowUp" => A(ActionId::SpectralResolutionUp);
    spectral_down_ctrl_shift_down: "Ctrl+Shift+ArrowDown" => A(ActionId::SpectralResolutionDown);
    scale_more_log_ctrl_alt_up: "Ctrl+Alt+ArrowUp" => A(ActionId::SpectralScaleMoreLog);
    scale_more_linear_ctrl_alt_down: "Ctrl+Alt+ArrowDown" => A(ActionId::SpectralScaleMoreLinear);
    scale_full_log_ctrl_alt_page_up: "Ctrl+Alt+PageUp" => A(ActionId::SpectralScaleFullLog);
    scale_full_linear_ctrl_alt_page_down: "Ctrl+Alt+PageDown" => A(ActionId::SpectralScaleFullLinear);
    spectral_toggle_shift_d: "Shift+D" => A(ActionId::ViewSpectralToggle);
    spectral_toggle_f9: "F9" => A(ActionId::ViewSpectralToggle);
    repeat_last_dialog_f2: "F2" => A(ActionId::RepeatLastDialog);
    repeat_last_dialog_ctrl_r: "Ctrl+R" => A(ActionId::RepeatLastDialog);
    cut_ctrl_x: "Ctrl+X" => A(ActionId::Cut);
    copy_ctrl_c: "Ctrl+C" => A(ActionId::Copy);
    paste_ctrl_v: "Ctrl+V" => A(ActionId::Paste);
    clipboard_ctrl_1: "Ctrl+1" => A(ActionId::Clipboard1);
    clipboard_ctrl_2: "Ctrl+2" => A(ActionId::Clipboard2);
    clipboard_ctrl_3: "Ctrl+3" => A(ActionId::Clipboard3);
    clipboard_ctrl_4: "Ctrl+4" => A(ActionId::Clipboard4);
    clipboard_ctrl_5: "Ctrl+5" => A(ActionId::Clipboard5);
    capture_noise_print_shift_p: "Shift+P" => A(ActionId::CaptureNoisePrint);
    noise_reduction_dialog_ctrl_shift_p: "Ctrl+Shift+P" => NoiseReductionDialog;
    delete_delete: "Delete" => A(ActionId::Delete);
    delete_backspace: "Backspace" => A(ActionId::Delete);
    crop_ctrl_t: "Ctrl+T" => A(ActionId::Crop);
    select_all_ctrl_a: "Ctrl+A" => A(ActionId::SelectAll);
    deselect_all_ctrl_shift_a: "Ctrl+Shift+A" => A(ActionId::DeselectAll);
    deselect_all_ctrl_d: "Ctrl+D" => A(ActionId::DeselectAll);
    clear_time_selection_g: "G" => A(ActionId::ClearTimeSelection);
    zero_inward_shift_i: "Shift+I" => A(ActionId::ZeroInward);
    zero_outward_shift_o: "Shift+O" => A(ActionId::ZeroOutward);
    zero_left_to_left_shift_h: "Shift+H" => A(ActionId::ZeroLeftToLeft);
    zero_left_to_right_shift_j: "Shift+J" => A(ActionId::ZeroLeftToRight);
    zero_right_to_left_shift_k: "Shift+K" => A(ActionId::ZeroRightToLeft);
    zero_right_to_right_shift_l: "Shift+L" => A(ActionId::ZeroRightToRight);
    set_in_i: "I" => A(ActionId::SetIn);
    set_out_o: "O" => A(ActionId::SetOut);
    left_channel_up: "ArrowUp" => A(ActionId::LeftChannel);
    right_channel_down: "ArrowDown" => A(ActionId::RightChannel);
    cursor_to_start_home: "Home" => A(ActionId::CursorToStart);
    cursor_to_end_end: "End" => A(ActionId::CursorToEnd);
    goto_time_ctrl_j: "Ctrl+J" => A(ActionId::GotoTime);
    marker_add_m: "M" => A(ActionId::MarkerAdd);
    marker_add_f8: "F8" => A(ActionId::MarkerAdd);
    marker_add_shift_8: "Shift+8" => A(ActionId::MarkerAdd);
    marker_prev_ctrl_alt_left: "Ctrl+Alt+ArrowLeft" => A(ActionId::MarkerPrev);
    marker_next_ctrl_alt_right: "Ctrl+Alt+ArrowRight" => A(ActionId::MarkerNext);
    playhead_prev_alt_left: "Alt+ArrowLeft" => A(ActionId::PlayheadPrev);
    playhead_next_alt_right: "Alt+ArrowRight" => A(ActionId::PlayheadNext);
    zoom_in_equals: "=" => A(ActionId::ZoomIn);
    zoom_out_minus: "-" => A(ActionId::ZoomOut);
    zoom_to_selection_shift_s: "Shift+S" => A(ActionId::ZoomToSelection);
    snapping_s: "S" => A(ActionId::SnapToggle);
    zoom_out_full_ctrl_backslash: "Ctrl+\\" => A(ActionId::ZoomOutFull);
    zoom_amp_in_alt_equals: "Alt+=" => A(ActionId::ZoomAmpIn);
    zoom_amp_out_alt_minus: "Alt+-" => A(ActionId::ZoomAmpOut);
    tool_select_t: "T" => A(ActionId::ToolSelect);
    return_on_stop_shift_x: "Shift+X" => A(ActionId::ToggleReturnOnStop);
    tool_hand_h: "H" => A(ActionId::ToolHand);
    tool_zoom_z: "Z" => A(ActionId::ToolZoom);
    tool_marquee_e: "E" => A(ActionId::ToolMarquee);
    tool_lasso_d: "D" => A(ActionId::ToolLasso);
    match_panel_alt_5: "Alt+5" => A(ActionId::ToggleMatchPanel);
    maximize_panel_backtick: "`" => A(ActionId::WindowMaximizePanel);
    check_next_f6: "F6" => A(ActionId::CheckNext);
    check_prev_shift_f6: "Shift+F6" => A(ActionId::CheckPrev);
    transcript_find_ctrl_f: "Ctrl+F" => A(ActionId::TranscriptFind);
    transcript_find_next_ctrl_g: "Ctrl+G" => A(ActionId::TranscriptFindNext);
    transcript_find_prev_ctrl_shift_g: "Ctrl+Shift+G" => A(ActionId::TranscriptFindPrev);
    convert_sample_type_shift_t: "Shift+T" => A(ActionId::ConvertSampleType);
    convert_sample_type_f11: "F11" => A(ActionId::ConvertSampleType);
    workspace_1_alt_shift_1: "Alt+Shift+1" => Command::Workspace(1);
    workspace_2_alt_shift_2: "Alt+Shift+2" => Command::Workspace(2);
    workspace_3_alt_shift_3: "Alt+Shift+3" => Command::Workspace(3);
    workspace_4_alt_shift_4: "Alt+Shift+4" => Command::Workspace(4);
    workspace_5_alt_shift_5: "Alt+Shift+5" => Command::Workspace(5);
    workspace_6_alt_shift_6: "Alt+Shift+6" => Command::Workspace(6);
    workspace_7_alt_shift_7: "Alt+Shift+7" => Command::Workspace(7);
    workspace_8_alt_shift_8: "Alt+Shift+8" => Command::Workspace(8);
    workspace_9_alt_shift_9: "Alt+Shift+9" => Command::Workspace(9);
}
