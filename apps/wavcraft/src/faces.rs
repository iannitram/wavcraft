//! The Podcast face: its steps and the tools each step offers.

use wavcraft_core::panels::{self, PanelSet};
use wavcraft_core::settings::Face;

/// The face switch's choices, in the order the View menu's radios and the toolbar's two-way switch
/// show them: Studio first, then Podcast. The window's set-face function carries the choice out.
pub const FACE_SWITCH: [(Face, &str); 2] = [(Face::Studio, "Studio"), (Face::Podcast, "Podcast")];

/// One step of the Podcast face, in the order the user goes through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Record,
    Clean,
    Check,
    Publish,
}

impl Step {
    /// The four steps, in order.
    pub const ALL: [Step; 4] = [Step::Record, Step::Clean, Step::Check, Step::Publish];

    /// The step's name as shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            Step::Record => "Record",
            Step::Clean => "Clean",
            Step::Check => "Check",
            Step::Publish => "Publish",
        }
    }

    /// The step's name as the control channel's `STEP` verb and `STATE`'s `step=` spell it.
    pub fn name(self) -> &'static str {
        match self {
            Step::Record => "record",
            Step::Clean => "clean",
            Step::Check => "check",
            Step::Publish => "publish",
        }
    }

    /// The step the name stands for (`None` for anything else).
    pub fn from_name(name: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|step| step.name() == name)
    }
}

/// The tool names for a step. The Clean and Check names are action-table rows that resolve with
/// `wavcraft_core::actions::id_by_name`; the Record and Publish names are this module's own, because
/// the action table has no rows for them.
pub fn tools(step: Step) -> &'static [&'static str] {
    match step {
        Step::Record => &["record.start", "record.stop"],
        Step::Clean => &["edit.delete", "edit.silence", "effect.noise_reduction"],
        Step::Check => &["check.run"],
        Step::Publish => &["match.run", "file.saveAsMp3"],
    }
}

/// The step a tool name belongs to, or `None` when no step offers it (M1.5's `STEPTOOL` refuses
/// a tool of another step and one that belongs to no step).
pub fn step_of(tool: &str) -> Option<Step> {
    Step::ALL.into_iter().find(|step| tools(*step).contains(&tool))
}

/// The panel ids a face lays out, the editor ("waveform") first. Studio has every panel this build
/// offers (which of them show is the user's choice). Podcast has the editor and the step's own panel
/// only: Clean's Transcript, Check's Episode Check findings, and Publish's Match Loudness. Record
/// has none, because its tools run on the editor.
pub fn panels_shown(face: Face, step: Step) -> Vec<&'static str> {
    match face {
        Face::Studio => {
            let set = PanelSet::default();
            panels::REGISTRY.iter().map(|p| p.id).filter(|id| set.offers(id)).collect()
        }
        Face::Podcast => match step {
            Step::Record => vec!["waveform"],
            Step::Clean => vec!["waveform", "transcript"],
            Step::Check => vec!["waveform", "findings"],
            Step::Publish => vec!["waveform", "match"],
        },
    }
}

/// Minimum button size for Podcast step bar and step tool buttons (M4.6): `control_height` in both
/// directions (`(44.0, 44.0)` with Large controls on, `(18.0, 18.0)` off).
pub fn button_min_size() -> egui::Vec2 {
    let h = crate::theme::metrics().control_height;
    egui::vec2(h, h)
}

/// Label for a Podcast step tool button, matching the tool ids returned by [`tools`].
pub fn tool_label(tool: &str) -> &'static str {
    match tool {
        "record.start" => "Record",
        "record.stop" => "Stop",
        "edit.delete" => "Delete",
        "edit.silence" => "Silence",
        "effect.noise_reduction" => "Noise Reduction",
        "check.run" => "Run Check",
        "match.run" => "Match Loudness",
        "file.saveAsMp3" => "Save As MP3",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn podcast_buttons_are_44_px_with_large_controls() {
        crate::theme::set_large(true);
        let large = button_min_size();
        crate::theme::set_large(false);
        let normal = button_min_size();
        assert_eq!((large.x, large.y), (44.0, 44.0));
        assert_eq!((normal.x, normal.y), (18.0, 18.0));
    }

    #[test]
    fn each_step_lists_only_its_tools() {
        let labels: Vec<&str> = Step::ALL.map(Step::label).to_vec();
        assert_eq!(labels, ["Record", "Clean", "Check", "Publish"]);
        assert_eq!(tools(Step::Clean), ["edit.delete", "edit.silence", "effect.noise_reduction"]);
        for name in tools(Step::Clean) {
            assert!(wavcraft_core::actions::id_by_name(name).is_some(), "{name} is not an action");
        }
        assert_eq!(tools(Step::Record), ["record.start", "record.stop"]);
        assert_eq!(tools(Step::Check), ["check.run"]);
        assert!(wavcraft_core::actions::id_by_name("check.run").is_some(), "check.run is not an action");
        assert_eq!(tools(Step::Publish), ["match.run", "file.saveAsMp3"]);
        let mut seen: Vec<&str> = Vec::new();
        for step in Step::ALL {
            for name in tools(step) {
                assert!(!seen.contains(name), "{name} appears in two steps");
                assert!(!tool_label(name).is_empty(), "{name} has a button label");
                seen.push(name);
            }
        }
    }

    #[test]
    fn the_clean_step_shows_the_transcript() {
        assert_eq!(panels_shown(Face::Podcast, Step::Clean), ["waveform", "transcript"]);
    }
}
