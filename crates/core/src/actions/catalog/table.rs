//! Action catalog table in Edit-menu order.

mod view_transport;

use self::view_transport::VIEW_TRANSPORT;
use super::types::{Action, ActionId, edit, window};

/// Edit, clipboard, diagnostics, selection, and marker rows.
const EDIT_MARKERS: [Action; 57] = [
    edit(ActionId::Undo, "edit.undo", "Undo"),
    edit(ActionId::Redo, "edit.redo", "Redo"),
    // Repeat the last repeatable command on the current selection: without its dialog (F3,
    // Shift+R), or with its dialog when it has one (F2, Ctrl+R), as in Audition.
    edit(ActionId::RepeatLast, "edit.repeatLast", "Repeat Last Command"),
    window(ActionId::RepeatLastDialog, "edit.repeatLastDialog", "Repeat Last Command…"),
    edit(ActionId::Cut, "edit.cut", "Cut"),
    edit(ActionId::Copy, "edit.copy", "Copy"),
    edit(ActionId::Paste, "edit.paste", "Paste"),
    // New documents and the all-documents commands: the window carries them out (they add or
    // close documents, ask questions, or start saves).
    window(ActionId::CopyToNew, "edit.copy_to_new", "Copy to New"),
    window(ActionId::PasteToNew, "edit.paste_to_new", "Paste to New"),
    window(ActionId::CloseAll, "file.close_all", "Close All"),
    window(ActionId::SaveAll, "file.save_all", "Save All"),
    edit(ActionId::Clipboard1, "edit.clipboard.1", "Set Current Clipboard: 1"),
    edit(ActionId::Clipboard2, "edit.clipboard.2", "Set Current Clipboard: 2"),
    edit(ActionId::Clipboard3, "edit.clipboard.3", "Set Current Clipboard: 3"),
    edit(ActionId::Clipboard4, "edit.clipboard.4", "Set Current Clipboard: 4"),
    edit(ActionId::Clipboard5, "edit.clipboard.5", "Set Current Clipboard: 5"),
    edit(ActionId::CaptureNoisePrint, "nr.capture_print", "Capture Noise Print"),
    edit(ActionId::Delete, "edit.delete", "Delete"),
    edit(ActionId::Silence, "edit.silence", "Silence"),
    // Insert › Silence… asks for a length (the window's dialog), then runs `Editor::insert_silence`.
    window(ActionId::InsertSilence, "edit.insertSilence", "Insert Silence…"),
    // Insert > Audio from File… picks a file (the window's dialog), then `Editor::insert_file`.
    window(ActionId::InsertFile, "edit.insertFile", "Insert Audio from File…"),
    edit(ActionId::Crop, "edit.crop", "Crop"),
    edit(ActionId::DeleteSilence, "edit.deleteSilence", "Delete Silence"),
    edit(ActionId::SelectAll, "edit.selectAll", "Select All"),
    edit(ActionId::DeselectAll, "edit.deselectAll", "Deselect All"),
    edit(ActionId::ClearTimeSelection, "edit.clearTimeSelection", "Clear Time Selection"),
    edit(ActionId::ZeroInward, "edit.zeroCrossings.inward", "Zero Crossings: Adjust Selection Inward"),
    edit(ActionId::ZeroOutward, "edit.zeroCrossings.outward", "Zero Crossings: Adjust Selection Outward"),
    edit(ActionId::ZeroLeftToLeft, "edit.zeroCrossings.leftToLeft", "Zero Crossings: Left Side to Left"),
    edit(ActionId::ZeroLeftToRight, "edit.zeroCrossings.leftToRight", "Zero Crossings: Left Side to Right"),
    edit(ActionId::ZeroRightToLeft, "edit.zeroCrossings.rightToLeft", "Zero Crossings: Right Side to Left"),
    edit(ActionId::ZeroRightToRight, "edit.zeroCrossings.rightToRight", "Zero Crossings: Right Side to Right"),
    // Diagnostics › DeClipper: scan the selection (or the whole file) and redraw clipped peaks.
    edit(ActionId::DeClip, "diagnostics.declip", "DeClipper"),
    // Diagnostics › DeClicker / Automatic Click Remover: find clicks and pops and redraw them.
    edit(ActionId::DeClick, "diagnostics.declick", "DeClicker"),
    edit(ActionId::AutoClick, "diagnostics.autoClickRemover", "Automatic Click Remover"),
    // Both open a dialog (the window's), then `convert::convert` / `convert::interpret_rate` (A161).
    window(ActionId::ConvertSampleType, "edit.convertSampleType", "Convert Sample Type…"),
    window(ActionId::InterpretSampleRate, "edit.interpretSampleRate", "Interpret Sample Rate…"),
    window(ActionId::SetIn, "edit.setIn", "Set In Point to Playhead"),
    window(ActionId::SetOut, "edit.setOut", "Set Out Point to Playhead"),
    edit(ActionId::LeftChannel, "edit.leftChannel", "Left Channel Only"),
    edit(ActionId::RightChannel, "edit.rightChannel", "Right Channel Only"),
    edit(ActionId::BothChannels, "edit.bothChannels", "Both Channels"),
    // The Select submenu's own entries (Select All and Deselect All are the rows above).
    window(ActionId::SelectCurrentView, "select.currentView", "Select Current View"),
    edit(ActionId::SelectToStart, "select.toStart", "Select from Cursor to Start of File"),
    edit(ActionId::SelectToEnd, "select.toEnd", "Select from Cursor to End of File"),
    edit(ActionId::CursorToStart, "view.cursorToStart", "Playhead to Start"),
    edit(ActionId::CursorToEnd, "view.cursorToEnd", "Playhead to End"),
    // Markers (A171, A176, A121): Add Marker is M; the playhead jumps with Ctrl+Alt+Left/Right.
    edit(ActionId::MarkerAdd, "marker.add", "Add Marker"),
    edit(ActionId::MarkerPrev, "marker.prev", "Playhead to Previous Marker"),
    edit(ActionId::MarkerNext, "marker.next", "Playhead to Next Marker"),
    // Move Playhead to Previous / Next (C5.2): the window moves the playhead (C5.3); Alt+Left / Alt+Right.
    window(ActionId::PlayheadPrev, "view.playhead.prev", "Move Playhead to Previous"),
    window(ActionId::PlayheadNext, "view.playhead.next", "Move Playhead to Next"),
    // Delete and convert act on the markers the selection (or cursor) touches; no default keys.
    edit(ActionId::MarkerDelete, "marker.delete", "Delete Marker"),
    edit(ActionId::MarkerToRange, "marker.toRange", "Convert Marker to Range"),
    edit(ActionId::MarkerToPoint, "marker.toPoint", "Convert Marker to Point"),
    // f79: batch writes of parts of the file; the window picks the folder and writes them.
    window(ActionId::ExtractChannels, "edit.extract_channels", "Extract Channels to Mono Files…"),
    window(ActionId::ExportRanges, "marker.exportRanges", "Export Audio of Range Markers…"),
];

/// Concatenate two fixed-size [`Action`] arrays at compile time.
const fn join(a: &[Action; 57], b: &[Action; 87]) -> [Action; 144] {
    let mut out = [a[0]; 144];
    let mut i = 0;
    while i < 57 {
        out[i] = a[i];
        i += 1;
    }
    let mut j = 0;
    while j < 87 {
        out[57 + j] = b[j];
        j += 1;
    }
    out
}

const TABLE_ARRAY: [Action; 144] = join(&EDIT_MARKERS, &VIEW_TRANSPORT);

/// Every action, in Edit-menu order. Their keys are in `shortcuts::BINDINGS`.
pub const TABLE: &[Action] = &TABLE_ARRAY;
