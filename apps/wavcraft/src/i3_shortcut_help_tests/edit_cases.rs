//! Locked I3 shortcut cases for undo, redo, repeat, clipboard, delete, and selection basics.

use egui::Key;
use wavcraft_core::actions::{self, ActionId};

use super::{key_action, shortcut_help_rows};

#[rustfmt::skip]
shortcut_case!(
    i3_help_undo, Undo, "edit.undo", "Undo",
    Z, true, false, "Ctrl+Z", "⌘Z"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_redo_shift_z, Redo, "edit.redo", "Redo",
    Z, true, true, "Ctrl+Shift+Z", "⇧⌘Z"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_redo_y, Redo, "edit.redo", "Redo",
    Y, true, false, "Ctrl+Y", "⌘Y"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_repeat_f3, RepeatLast, "edit.repeatLast", "Repeat Last Command",
    F3, false, false, "F3", "F3"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_repeat_shift_r, RepeatLast, "edit.repeatLast", "Repeat Last Command",
    R, false, true, "Shift+R", "⇧R"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_repeat_dialog_f2, RepeatLastDialog, "edit.repeatLastDialog", "Repeat Last Command…",
    F2, false, false, "F2", "F2"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_repeat_dialog_ctrl_r, RepeatLastDialog, "edit.repeatLastDialog", "Repeat Last Command…",
    R, true, false, "Ctrl+R", "⌘R"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_cut, Cut, "edit.cut", "Cut",
    X, true, false, "Ctrl+X", "⌘X"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_copy, Copy, "edit.copy", "Copy",
    C, true, false, "Ctrl+C", "⌘C"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_paste, Paste, "edit.paste", "Paste",
    V, true, false, "Ctrl+V", "⌘V"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_delete, Delete, "edit.delete", "Delete",
    Delete, false, false, "Delete", "⌦"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_backspace, Delete, "edit.delete", "Delete",
    Backspace, false, false, "Backspace", "⌫"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_crop, Crop, "edit.crop", "Crop",
    T, true, false, "Ctrl+T", "⌘T"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_select_all, SelectAll, "edit.selectAll", "Select All",
    A, true, false, "Ctrl+A", "⌘A"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_deselect_shift_a, DeselectAll, "edit.deselectAll", "Deselect All",
    A, true, true, "Ctrl+Shift+A", "⇧⌘A"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_deselect_ctrl_d, DeselectAll, "edit.deselectAll", "Deselect All",
    D, true, false, "Ctrl+D", "⌘D"
);

#[rustfmt::skip]
shortcut_case!(
    i3_help_clear_time, ClearTimeSelection, "edit.clearTimeSelection", "Clear Time Selection",
    G, false, false, "G", "G"
);
