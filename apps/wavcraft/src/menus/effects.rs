//! Effects menu groups, extra entries and the Favorites menu.

use wavcraft_core::actions::{self, ActionId};

use super::commands::{Entry, act};

/// One entry of the Favorites menu: a registered effect, shown under its own name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Favorite {
    pub label: &'static str,
    pub effect_id: &'static str,
}

/// The Favorites menu. v1 needs only these two; Audition's longer Favorites list is after 1.0 (#630).
pub const FAVORITES: &[Favorite] = &[Favorite { label: "Fade In", effect_id: "fade_in" }, Favorite { label: "Fade Out", effect_id: "fade_out" }];

/// The action row a favorite runs: the table row named `effect.<effect_id>`. `None` when no
/// registered effect has that id (the app then leaves the entry out).
pub fn favorite_action(f: &Favorite) -> Option<&'static actions::Action> {
    let name = format!("effect.{}", f.effect_id);
    actions::all_actions().find(|a| a.name == name)
}

/// The effects the Effects menu lists at its top, as Audition's does (before Generate).
pub const EFFECTS_TOP: &[&str] = &["effect.invert", "effect.reverse"];

/// The Effects menu's submenus, in Audition's order, and the effects (by action name) each holds.
/// A submenu with nothing in this build is left out; an effect in none of them goes under Other.
pub const EFFECT_GROUPS: &[(&str, &[&str])] = &[
    (
        "Amplitude and Compression",
        &[
            "effect.amplify",
            "effect.channel_mixer",
            "effect.deesser",
            "effect.dynamics",
            "effect.dynamics_processing",
            "effect.fade_in",
            "effect.fade_out",
            "effect.fadeIn.linear",
            "effect.fadeIn.cosine",
            "effect.fadeOut.linear",
            "effect.fadeOut.cosine",
            "effect.gain",
            "effect.hard_limiter",
            "effect.multiband_compressor",
            "effect.normalize",
            "effect.single_band_compressor",
            "effect.speech_leveler",
            "effect.tube_compressor",
        ],
    ),
    ("Delay and Echo", &["effect.analog_delay", "effect.delay", "effect.echo"]),
    ("Diagnostics", &[]),
    (
        "Filter and EQ",
        &[
            "effect.fft_filter",
            "effect.graphic_eq",
            "effect.high_pass",
            "effect.low_pass",
            "effect.notch",
            "effect.parametric_eq",
            "effect.scientific_filter",
        ],
    ),
    ("Modulation", &["effect.chorus", "effect.chorus_flanger", "effect.flanger", "effect.phaser"]),
    (
        "Noise Reduction / Restoration",
        &["effect.noise_reduction", "effect.dc_offset", "effect.phase_correction", "effect.dehummer", "effect.dereverb"],
    ),
    ("Reverb", &["effect.reverb", "effect.studio_reverb", "effect.plate"]),
    ("Special", &["effect.distortion", "effect.guitar_suite", "effect.mastering", "effect.saturator", "effect.vocal_enhancer"]),
    ("Stereo Imagery", &["effect.center_channel", "effect.graphic_phase_shifter", "effect.stereo_expander"]),
    ("Time and Pitch", &["effect.pitch_shift", "effect.time_shift"]),
];

/// The Effects submenu (from [`EFFECT_GROUPS`]) an effect action belongs in, if any.
pub fn effect_group(name: &str) -> Option<&'static str> {
    EFFECT_GROUPS.iter().find(|(_, names)| names.contains(&name)).map(|(group, _)| *group)
}

/// The extra entries the Effects menu draws after its effects and noise-print rows. Plain data,
/// like `toolbar()`: Run Episode Check (`check.run`).
pub fn effects_extra() -> Vec<Entry> {
    vec![act(ActionId::EpisodeCheck)]
}
