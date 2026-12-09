//! I3.6 (#1646): cross-check every keyboard shortcut named in `docs/v1/audition-behaviour.md`
//! and `docs/v1/v1.md` against the default `Keymap`.

use wavcraft_core::actions::ActionId;
use wavcraft_core::shortcuts::{Command, Keymap};

#[test]
fn every_key_in_the_v1_list_is_in_the_table() {
    let map = Keymap::new();
    assert!(map.check().is_ok(), "default keymap must have no conflicts");

    let expected: &[(&str, Command)] = &[
        // Transport & navigation
        ("Space", Command::PlayStop),
        ("Home", Command::Action(ActionId::CursorToStart)),
        ("End", Command::Action(ActionId::CursorToEnd)),
        ("Alt+ArrowLeft", Command::Action(ActionId::PlayheadPrev)),
        ("Alt+ArrowRight", Command::Action(ActionId::PlayheadNext)),
        ("Shift+X", Command::Action(ActionId::ToggleReturnOnStop)),
        ("J", Command::Action(ActionId::ShuttleBack)),
        ("K", Command::Action(ActionId::ShuttleStop)),
        ("L", Command::Action(ActionId::ShuttleForward)),
        // Zoom
        ("=", Command::Action(ActionId::ZoomIn)),
        ("-", Command::Action(ActionId::ZoomOut)),
        ("Alt+=", Command::Action(ActionId::ZoomAmpIn)),
        ("Alt+-", Command::Action(ActionId::ZoomAmpOut)),
        ("Shift+S", Command::Action(ActionId::ZoomToSelection)),
        ("Ctrl+\\", Command::Action(ActionId::ZoomOutFull)),
        // Markers & Episode Check findings
        ("M", Command::Action(ActionId::MarkerAdd)),
        ("F8", Command::Action(ActionId::MarkerAdd)),
        ("Shift+8", Command::Action(ActionId::MarkerAdd)),
        ("Ctrl+Alt+ArrowLeft", Command::Action(ActionId::MarkerPrev)),
        ("Ctrl+Alt+ArrowRight", Command::Action(ActionId::MarkerNext)),
        ("F6", Command::Action(ActionId::CheckNext)),
        ("Shift+F6", Command::Action(ActionId::CheckPrev)),
        // Effects, sample type & repair
        ("Shift+R", Command::Action(ActionId::RepeatLast)),
        ("F3", Command::Action(ActionId::RepeatLast)),
        ("Ctrl+R", Command::Action(ActionId::RepeatLastDialog)),
        ("F2", Command::Action(ActionId::RepeatLastDialog)),
        ("Shift+T", Command::Action(ActionId::ConvertSampleType)),
        ("F11", Command::Action(ActionId::ConvertSampleType)),
        ("Shift+P", Command::Action(ActionId::CaptureNoisePrint)),
        ("Ctrl+Shift+P", Command::NoiseReductionDialog),
        ("Alt+5", Command::Action(ActionId::ToggleMatchPanel)),
        // Spectral display & channels
        ("Shift+D", Command::Action(ActionId::ViewSpectralToggle)),
        ("F9", Command::Action(ActionId::ViewSpectralToggle)),
        ("Ctrl+Alt+ArrowUp", Command::Action(ActionId::SpectralScaleMoreLog)),
        ("Ctrl+Alt+ArrowDown", Command::Action(ActionId::SpectralScaleMoreLinear)),
        ("Ctrl+Alt+PageUp", Command::Action(ActionId::SpectralScaleFullLog)),
        ("Ctrl+Alt+PageDown", Command::Action(ActionId::SpectralScaleFullLinear)),
        ("Ctrl+Shift+ArrowUp", Command::Action(ActionId::SpectralResolutionUp)),
        ("Ctrl+Shift+ArrowDown", Command::Action(ActionId::SpectralResolutionDown)),
        ("ArrowUp", Command::Action(ActionId::LeftChannel)),
        ("ArrowDown", Command::Action(ActionId::RightChannel)),
        // Tools, snapping & window
        ("T", Command::Action(ActionId::ToolSelect)),
        ("E", Command::Action(ActionId::ToolMarquee)),
        ("D", Command::Action(ActionId::ToolLasso)),
        ("S", Command::Action(ActionId::SnapToggle)),
        ("`", Command::Action(ActionId::WindowMaximizePanel)),
        // File & destructive editing
        ("Ctrl+O", Command::Open),
        ("Ctrl+S", Command::Save),
        ("Ctrl+Shift+S", Command::SaveAs),
        ("Ctrl+W", Command::Close),
        ("Ctrl+Z", Command::Action(ActionId::Undo)),
        ("Ctrl+Shift+Z", Command::Action(ActionId::Redo)),
        ("Ctrl+Y", Command::Action(ActionId::Redo)),
        ("Ctrl+X", Command::Action(ActionId::Cut)),
        ("Ctrl+C", Command::Action(ActionId::Copy)),
        ("Ctrl+V", Command::Action(ActionId::Paste)),
        ("Delete", Command::Action(ActionId::Delete)),
        ("Backspace", Command::Action(ActionId::Delete)),
        ("Ctrl+T", Command::Action(ActionId::Crop)),
        ("Ctrl+A", Command::Action(ActionId::SelectAll)),
        ("Ctrl+Shift+A", Command::Action(ActionId::DeselectAll)),
        ("Ctrl+D", Command::Action(ActionId::DeselectAll)),
        ("G", Command::Action(ActionId::ClearTimeSelection)),
        ("I", Command::Action(ActionId::SetIn)),
        ("O", Command::Action(ActionId::SetOut)),
        ("Shift+I", Command::Action(ActionId::ZeroInward)),
        ("Shift+O", Command::Action(ActionId::ZeroOutward)),
        // Transcript search
        ("Ctrl+F", Command::Action(ActionId::TranscriptFind)),
        ("Ctrl+G", Command::Action(ActionId::TranscriptFindNext)),
        ("Ctrl+Shift+G", Command::Action(ActionId::TranscriptFindPrev)),
    ];

    for &(chord, want) in expected {
        let got = map.resolve_text(chord).unwrap_or_else(|e| panic!("failed to resolve {chord:?}: {e}"));
        assert_eq!(got, want, "chord {chord:?} resolved to {got:?}, expected {want:?}");
    }
}
