//! Tool, save format, effects menu, and keyboard shortcut gates for v1 builds.

use wavcraft_core::actions::{self, Action};
use wavcraft_core::save::SaveFormat;

use super::features::{Feature, offered_in};

/// The Diagnostics commands (Feature::Diagnostics) by their action names.
const DIAGNOSTICS_COMMANDS: &[&str] = &["diagnostics.declip", "diagnostics.declick", "diagnostics.autoClickRemover"];

/// Whether a build lists the Tools entry `name`: the planned Spot Healing and Paintbrush tools
/// are out of v1.
pub fn tool_offered_in(release: bool, name: &str) -> bool {
    !(release && matches!(name, "tool.spotHealing" | "tool.paintbrush"))
}

/// The formats the Save As file dialog offers, in filter order, with `first` (the document's own
/// format or the one picked last) at the front. Each format appears once. A release build leaves
/// out Ogg Vorbis, so it is never offered or suggested there; a debug build offers it as before.
pub fn save_formats_in(release: bool, first: SaveFormat) -> Vec<SaveFormat> {
    let mut formats: Vec<SaveFormat> = Vec::with_capacity(6);
    for f in [first, SaveFormat::Wav, SaveFormat::Aiff, SaveFormat::Flac, SaveFormat::Mp3, SaveFormat::Vorbis] {
        if !(formats.contains(&f) || (release && f == SaveFormat::Vorbis)) {
            formats.push(f);
        }
    }
    formats
}

/// The action rows the Effects menu draws, in table order: every `effect.` action the build
/// lists. A release build leaves out the `effects::OUT_OF_V1` effects.
pub fn effect_rows_in(release: bool) -> Vec<&'static Action> {
    actions::all_actions().filter(|a| a.name.starts_with("effect.") && command_offered_in(release, a.name)).collect()
}

/// Whether a build lists the command `name` (an action or shortcut name) in the Keyboard
/// Shortcuts list: a release build leaves out the Diagnostics commands and the out-of-v1 effects.
pub fn command_offered_in(release: bool, name: &str) -> bool {
    let effect_out = name.strip_prefix("effect.").is_some_and(|id| wavcraft_core::effects::OUT_OF_V1.contains(&id));
    let diag_out = DIAGNOSTICS_COMMANDS.contains(&name) && !offered_in(release, Feature::Diagnostics);
    !(diag_out || (release && effect_out)) && tool_offered_in(release, name)
}
