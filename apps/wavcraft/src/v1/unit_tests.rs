use super::*;
use crate::menus;
use wavcraft_core::panels::{self, PanelSet};

#[test]
fn a_release_build_offers_no_out_of_v1_feature() {
    for f in Feature::ALL {
        assert!(!offered_in(true, f), "{}", f.menu_text());
        assert!(offered_in(false, f), "a debug build offers {}", f.menu_text());
    }
}

#[test]
fn a_release_build_offers_no_ogg_save() {
    use wavcraft_core::save::SaveFormat::{Aiff, Flac, Mp3, Vorbis, Wav};
    assert_eq!(save_formats_in(true, Wav), vec![Wav, Aiff, Flac, Mp3]);
    assert_eq!(save_formats_in(true, Vorbis), vec![Wav, Aiff, Flac, Mp3]);
    assert_eq!(save_formats_in(false, Vorbis), vec![Vorbis, Wav, Aiff, Flac, Mp3]);
    assert_eq!(save_formats_in(false, Wav), vec![Wav, Aiff, Flac, Mp3, Vorbis]);
}

#[test]
fn a_release_build_lists_no_out_of_v1_panel_or_tool() {
    let set = PanelSet::for_build(true);
    // The Window menu lists every panel the build offers; none of them is out of v1.
    let window: Vec<&str> = panels::REGISTRY.iter().filter(|p| set.offers(p.id)).map(|p| p.title).collect();
    let out: Vec<&str> =
        Feature::ALL.iter().map(|f| f.menu_text()).chain(panels::OUT_OF_V1.iter().filter_map(|id| panels::by_id(id)).map(|p| p.title)).collect();
    assert!(!window.is_empty());
    for title in &window {
        assert!(!out.contains(title), "{title} is out of v1 but listed");
    }
    let freq = panels::by_id("freq").expect("the frequency panel is registered").title;
    assert!(window.iter().all(|t| *t != freq), "{freq} is out of v1 but listed");
    assert!(PanelSet::for_build(false).offers("freq"), "a debug build offers the frequency panel");

    // The Tools panel lists the tools the build offers.
    assert!(super::super::menus::TOOLS.iter().any(|t| t.label == "Spot Healing"), "the planned tool is in the list");
    let tools: Vec<&str> = super::super::menus::TOOLS.iter().filter(|t| tool_offered_in(true, t.name)).map(|t| t.label).collect();
    assert!(!tools.contains(&"Spot Healing") && tools.contains(&"Time Selection"), "{tools:?}");
    assert!(super::super::menus::TOOLS.iter().any(|t| tool_offered_in(false, t.name) && t.label == "Spot Healing"));
    assert!(!tools.contains(&"Paintbrush Selection"), "{tools:?}");
    assert!(super::super::menus::TOOLS.iter().any(|t| tool_offered_in(false, t.name) && t.label == "Paintbrush Selection"));
}

#[test]
fn plugins_are_a_feature_a_release_build_does_not_offer() {
    assert_eq!(Feature::ALL.len(), 7);
    assert!(Feature::ALL.contains(&Feature::Plugins));
    assert!(!offered_in(true, Feature::Plugins));
    assert!(offered_in(false, Feature::Plugins));
}

#[test]
fn a_release_shortcut_list_has_no_out_of_v1_command() {
    let out = ["diagnostics.declip", "diagnostics.declick", "diagnostics.autoClickRemover", "effect.dehummer", "effect.dereverb"];
    for n in out {
        assert!(!command_offered_in(true, n), "{n}");
        assert!(command_offered_in(false, n), "a debug build lists {n}");
    }
    for n in ["edit.delete", "effect.reverse", "effect.noise_reduction", "file.open"] {
        assert!(command_offered_in(true, n) && command_offered_in(false, n), "{n}");
    }
}

/// The words of the "Deliberately not in v1" table, as the window would show them.
const OUT: &[&str] = &[
    "Multitrack",
    "CD Layout",
    "Video",
    "Batch Process",
    "Mix Paste",
    "Diagnostics",
    "DeClipper",
    "DeClicker",
    "Click Remover",
    "DeHummer",
    "DeReverb",
    "Frequency Analysis",
    "Spot Healing",
    "VST3",
];

#[test]
fn a_release_effects_menu_and_rack_list_no_dehummer_or_dereverb() {
    // Through the fn the Effects menu calls (app.rs `effects_menu`), not `effect_rows_in`.
    let menu = |release| crate::app::WaveApp::effects_menu_rows(release).iter().map(|a| a.menu).collect::<Vec<&str>>();
    let (release, debug) = (menu(true), menu(false));
    assert!(release.contains(&"Noise Reduction") && release.contains(&"Reverse"), "{release:?}");
    assert!(!release.contains(&"DeHummer") && !release.contains(&"DeReverb"), "{release:?}");
    assert!(debug.contains(&"DeHummer") && debug.contains(&"DeReverb"), "{debug:?}");

    let rack = |release| crate::rack_panel::slot_effects(release).iter().map(|e| e.name()).collect::<Vec<&str>>();
    let listed = rack(true);
    assert!(!listed.contains(&"DeHummer") && !listed.contains(&"DeReverb"), "{listed:?}");
    assert!(listed.contains(&"Dynamics"), "{listed:?}");
    assert!(rack(false).len() >= 10);
}

#[test]
fn release_lists_nothing_deliberately_not_in_v1() {
    let (release, debug) = (menus::bar_labels(true), menus::bar_labels(false));
    assert!(release.iter().any(|l| l == "Noise Reduction") && release.iter().any(|l| l == "Markers"), "{release:?}");
    for word in OUT {
        assert!(!release.iter().any(|l| l.contains(word)), "a release build lists {word}: {release:?}");
        assert!(debug.iter().any(|l| l.contains(word)), "a debug build lists {word} (its code stays)");
    }
}

#[test]
fn release_menus_list_nothing_deliberately_not_in_v1() {
    let (release, debug) = (menus::bar_labels(true), menus::bar_labels(false));
    for word in OUT.iter().copied().chain(["Mixer Panel", "Ogg"]) {
        assert!(!release.iter().any(|label| label.contains(word)), "a release build lists {word}: {release:?}");
        assert!(debug.iter().any(|label| label.contains(word)), "a debug build is missing {word}: {debug:?}");
    }
}

/// menus-26: the lone Waveform Editor radio follows the rule in a release build.
#[test]
fn the_lone_editor_radio_is_gated_in_view() {
    let lines: Vec<&str> = include_str!("../app.rs").lines().map(str::trim).collect();
    let gate = "let choice = offered::editor_choice(v1::RELEASE);";
    assert!(lines.contains(&gate), "app.rs lacks `{gate}`");
    let radio: Vec<&&str> = lines.iter().filter(|l| l.contains("menus::bar::WAVEFORM_EDITOR.label()")).collect();
    assert_eq!(radio.len(), 1, "{radio:?}");
    assert!(radio[0].contains("choice && ui.menu_radio_value("), "{radio:?}");
}

#[test]
fn the_mixer_panel_is_gated_behind_multitrack() {
    let lines: Vec<&str> = include_str!("../app.rs").lines().collect();
    let gate = "if menus::bar::MIXER_PANEL.offered_in(v1::RELEASE) {";
    let checkbox: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("ui.menu_checkbox(&mut self.show_mixer, menus::bar::MIXER_PANEL.label())"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(checkbox.len(), 1, "expected exactly one Mixer panel checkbox, found lines {checkbox:?}");
    let above = checkbox[0].checked_sub(1).and_then(|i| lines.get(i)).map(|l| l.trim()).unwrap_or("");
    assert_eq!(above, gate, "the Mixer panel checkbox is not directly under `{gate}`");

    let panel_gate = "if self.show_mixer && v1::offered(Feature::Multitrack) {";
    assert!(lines.iter().any(|l| l.trim() == panel_gate), "app.rs lacks `{panel_gate}`");
    let ungated = "if self.show_mixer {";
    assert!(!lines.iter().any(|l| l.trim() == ungated), "app.rs still draws the mixer panel with `{ungated}`");

    assert_eq!(menus::bar::MIXER_PANEL.label(), "Mixer Panel");
    assert_eq!(menus::bar::MIXER_PANEL.gate, Some(Feature::Multitrack));
    assert!(menus::bar::MIXER_PANEL.offered_in(false), "a debug build keeps the Mixer panel checkbox");
    assert!(!menus::bar::MIXER_PANEL.offered_in(true), "a release build hides the Mixer panel checkbox");
}
