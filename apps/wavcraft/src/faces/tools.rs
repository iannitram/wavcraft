//! Tool lists, reverse lookup, and button labels for each Podcast step.

use super::Step;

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
