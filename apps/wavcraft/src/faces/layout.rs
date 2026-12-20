//! Panel layout and control sizing for Studio and Podcast faces.

use wavcraft_core::panels::{self, PanelSet};
use wavcraft_core::settings::Face;

use super::Step;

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
