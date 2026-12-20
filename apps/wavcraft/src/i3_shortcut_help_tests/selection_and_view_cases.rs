//! Locked I3 shortcut cases for zero crossings, in/out, channels, zoom, tools, and findings.

use egui::Key;
use wavcraft_core::actions::{self, ActionId};

use super::{key_action, shortcut_help_rows};

#[rustfmt::skip]
shortcut_case!(
    i3_help_zero_inward, ZeroInward, "edit.zeroCrossings.inward", "Zero Crossings: Adjust Selection Inward",
    I, false, true, "Shift+I", "⇧I"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zero_outward, ZeroOutward, "edit.zeroCrossings.outward", "Zero Crossings: Adjust Selection Outward",
    O, false, true, "Shift+O", "⇧O"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zero_left_left, ZeroLeftToLeft, "edit.zeroCrossings.leftToLeft", "Zero Crossings: Left Side to Left",
    H, false, true, "Shift+H", "⇧H"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zero_left_right, ZeroLeftToRight, "edit.zeroCrossings.leftToRight", "Zero Crossings: Left Side to Right",
    J, false, true, "Shift+J", "⇧J"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zero_right_left, ZeroRightToLeft, "edit.zeroCrossings.rightToLeft", "Zero Crossings: Right Side to Left",
    K, false, true, "Shift+K", "⇧K"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zero_right_right, ZeroRightToRight, "edit.zeroCrossings.rightToRight", "Zero Crossings: Right Side to Right",
    L, false, true, "Shift+L", "⇧L"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_set_in, SetIn, "edit.setIn", "Set In Point to Playhead",
    I, false, false, "I", "I"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_set_out, SetOut, "edit.setOut", "Set Out Point to Playhead",
    O, false, false, "O", "O"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_left_channel, LeftChannel, "edit.leftChannel", "Left Channel Only",
    ArrowUp, false, false, "↑", "↑"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_right_channel, RightChannel, "edit.rightChannel", "Right Channel Only",
    ArrowDown, false, false, "↓", "↓"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_home, CursorToStart, "view.cursorToStart", "Playhead to Start",
    Home, false, false, "Home", "Home"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_end, CursorToEnd, "view.cursorToEnd", "Playhead to End",
    End, false, false, "End", "End"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zoom_in, ZoomIn, "view.zoomIn", "Zoom In",
    Equals, false, false, "=", "="
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zoom_out, ZoomOut, "view.zoomOut", "Zoom Out",
    Minus, false, false, "−", "−"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zoom_selection, ZoomToSelection, "view.zoomToSelection", "Zoom to Selection",
    S, false, true, "Shift+S", "⇧S"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zoom_full, ZoomOutFull, "view.zoomOutFull", "Zoom Out Full",
    Backslash, true, false, "Ctrl+\\", "⌘\\"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_time_selection, ToolSelect, "tool.select", "Time Selection Tool",
    T, false, false, "T", "T"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_hand, ToolHand, "tool.hand", "Hand Tool",
    H, false, false, "H", "H"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_zoom_tool, ToolZoom, "tool.zoom", "Zoom Tool",
    Z, false, false, "Z", "Z"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_next_finding, CheckNext, "check.next", "Next Finding",
    F6, false, false, "F6", "F6"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_prev_finding, CheckPrev, "check.prev", "Previous Finding",
    F6, false, true, "Shift+F6", "⇧F6"
);
