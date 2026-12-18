use crate::actions::ActionId;

use super::chord::{Shortcut, alt, alt_shift, cmd, cmd_alt, cmd_shift, key, shift};
use super::command::Command;

/// One row of the default table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Binding {
    pub command: Command,
    pub chord: Shortcut,
}

const fn bind(command: Command, chord: Shortcut) -> Binding {
    Binding { command, chord }
}
const fn act(id: ActionId, chord: Shortcut) -> Binding {
    Binding { command: Command::Action(id), chord }
}

/// The default shortcuts: Audition 26.5's defaults for every command that exists. A command with
/// two keys has two rows (the first is the one a menu shows). Add a row when a branch adds a
/// command; the tests fail if a chord is used twice.
pub const BINDINGS: &[Binding] = &[
    // File and transport.
    bind(Command::Open, cmd("O")),
    bind(Command::Save, cmd("S")),
    bind(Command::SaveAs, cmd_shift("S")),
    bind(Command::PlayStop, key("Space")),
    act(ActionId::ShuttleBack, key("J")),
    act(ActionId::ShuttleStop, key("K")),
    act(ActionId::ShuttleForward, key("L")),
    // Edit.
    act(ActionId::Undo, cmd("Z")),
    bind(Command::Close, cmd("W")),
    act(ActionId::Redo, cmd_shift("Z")),
    act(ActionId::Redo, cmd("Y")),
    act(ActionId::RepeatLast, key("F3")),
    act(ActionId::RepeatLast, shift("R")),
    act(ActionId::RepeatLastDialog, key("F2")),
    act(ActionId::RepeatLastDialog, cmd("R")),
    act(ActionId::Cut, cmd("X")),
    act(ActionId::Copy, cmd("C")),
    act(ActionId::Paste, cmd("V")),
    act(ActionId::Clipboard1, cmd("1")),
    act(ActionId::Clipboard2, cmd("2")),
    act(ActionId::Clipboard3, cmd("3")),
    act(ActionId::Clipboard4, cmd("4")),
    act(ActionId::Clipboard5, cmd("5")),
    act(ActionId::CaptureNoisePrint, shift("P")),
    bind(Command::NoiseReductionDialog, cmd_shift("P")),
    act(ActionId::ConvertSampleType, shift("T")),
    act(ActionId::ConvertSampleType, key("F11")),
    act(ActionId::Delete, key("Delete")),
    act(ActionId::Delete, key("Backspace")),
    act(ActionId::Crop, cmd("T")),
    act(ActionId::SelectAll, cmd("A")),
    act(ActionId::DeselectAll, cmd_shift("A")),
    act(ActionId::DeselectAll, cmd("D")),
    act(ActionId::ClearTimeSelection, key("G")),
    // Zero crossings.
    act(ActionId::ZeroInward, shift("I")),
    act(ActionId::ZeroOutward, shift("O")),
    act(ActionId::ZeroLeftToLeft, shift("H")),
    act(ActionId::ZeroLeftToRight, shift("J")),
    act(ActionId::ZeroRightToLeft, shift("K")),
    act(ActionId::ZeroRightToRight, shift("L")),
    // Selection points and channels.
    act(ActionId::SetIn, key("I")),
    act(ActionId::SetOut, key("O")),
    act(ActionId::LeftChannel, key("ArrowUp")),
    act(ActionId::RightChannel, key("ArrowDown")),
    act(ActionId::SpectralResolutionUp, cmd_shift("ArrowUp")),
    act(ActionId::SpectralResolutionDown, cmd_shift("ArrowDown")),
    act(ActionId::SpectralScaleMoreLog, cmd_alt("ArrowUp")),
    act(ActionId::SpectralScaleMoreLinear, cmd_alt("ArrowDown")),
    act(ActionId::SpectralScaleFullLog, cmd_alt("PageUp")),
    act(ActionId::SpectralScaleFullLinear, cmd_alt("PageDown")),
    act(ActionId::ViewSpectralToggle, shift("D")),
    act(ActionId::ViewSpectralToggle, key("F9")),
    // View and the mouse tools.
    act(ActionId::CursorToStart, key("Home")),
    act(ActionId::CursorToEnd, key("End")),
    act(ActionId::GotoTime, cmd("J")),
    act(ActionId::MarkerAdd, key("M")),
    act(ActionId::MarkerAdd, key("F8")),
    act(ActionId::MarkerAdd, shift("8")),
    act(ActionId::MarkerPrev, cmd_alt("ArrowLeft")),
    act(ActionId::MarkerNext, cmd_alt("ArrowRight")),
    act(ActionId::PlayheadPrev, alt("ArrowLeft")),
    act(ActionId::PlayheadNext, alt("ArrowRight")),
    act(ActionId::ZoomIn, key("Equals")),
    act(ActionId::ZoomOut, key("Minus")),
    act(ActionId::ZoomToSelection, shift("S")),
    // Snapping on or off (f09; Audition's default key S).
    act(ActionId::SnapToggle, key("S")),
    act(ActionId::ZoomOutFull, cmd("Backslash")),
    act(ActionId::ZoomAmpIn, alt("Equals")),
    act(ActionId::ZoomAmpOut, alt("Minus")),
    act(ActionId::ToolSelect, key("T")),
    act(ActionId::ToggleReturnOnStop, shift("X")),
    act(ActionId::ToolHand, key("H")),
    act(ActionId::ToolZoom, key("Z")),
    // The Marquee tool (B135); E is free in the table.
    act(ActionId::ToolMarquee, key("E")),
    // The Lasso tool (C4.6): D, as in Audition.
    act(ActionId::ToolLasso, key("D")),
    // Match Loudness panel (G3.4, Q11): Alt+5.
    act(ActionId::ToggleMatchPanel, alt("5")),
    // Findings navigation (K3.2, moved by I3.3): F6 moves to the next finding, Shift+F6 to the previous.
    act(ActionId::CheckNext, key("F6")),
    act(ActionId::CheckPrev, shift("F6")),
    // Transcript search (L5.4): Ctrl+F opens search, Ctrl+G next, Ctrl+Shift+G previous.
    act(ActionId::TranscriptFind, cmd("F")),
    act(ActionId::TranscriptFindNext, cmd("G")),
    act(ActionId::TranscriptFindPrev, cmd_shift("G")),
    // Workspaces (f96): Alt+Shift+1..9 switch to the first nine, in menu order.
    bind(Command::Workspace(1), alt_shift("1")),
    bind(Command::Workspace(2), alt_shift("2")),
    bind(Command::Workspace(3), alt_shift("3")),
    bind(Command::Workspace(4), alt_shift("4")),
    bind(Command::Workspace(5), alt_shift("5")),
    bind(Command::Workspace(6), alt_shift("6")),
    bind(Command::Workspace(7), alt_shift("7")),
    bind(Command::Workspace(8), alt_shift("8")),
    bind(Command::Workspace(9), alt_shift("9")),
    act(ActionId::WindowMaximizePanel, key("Backtick")),
];
