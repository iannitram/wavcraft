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
