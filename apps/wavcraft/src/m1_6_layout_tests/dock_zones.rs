//! M1.6 tests verifying Podcast hides Studio dock zones and shows Match only on Publish.

use super::*;

/// Catches: a `panels_shown` that gives Podcast the Studio list, gives Publish no Match Loudness,
/// adds a Studio panel to any step, gives a step more than one panel of its own, or cuts Studio
/// down to some of its panels (for any step).
#[test]
fn podcast_shows_no_studio_panel() {
    use crate::faces::{Step, panels_shown};
    use wavcraft_core::settings::Face;

    assert_eq!(panels_shown(Face::Podcast, Step::Record), ["waveform"]);
    assert_eq!(panels_shown(Face::Podcast, Step::Publish), ["waveform", "match"]);
    for step in Step::ALL {
        let shown = panels_shown(Face::Podcast, step);
        for id in ["history", "files", "tools", "markers", "playlist"] {
            assert!(!shown.contains(&id), "Podcast {step:?} lists {id}");
        }
        assert_eq!(shown.first().copied(), Some("waveform"), "Podcast {step:?} lists the editor first");
        assert!(shown.len() <= 2, "Podcast {step:?} lists the editor and its own panel only: {:?}", &shown[..]);
        for id in shown.iter() {
            assert!(panels::by_id(id).is_some(), "Podcast {step:?} lists {id}, which is no panel");
        }
    }
    let set = PanelSet::default();
    let mut offered: Vec<&str> = panels::REGISTRY.iter().map(|p| p.id).filter(|id| set.offers(id)).collect();
    offered.sort_unstable();
    for step in Step::ALL {
        let mut studio = panels_shown(Face::Studio, step).to_vec();
        studio.sort_unstable();
        assert_eq!(studio, offered, "Studio lists every offered panel ({step:?})");
    }
}

/// Catches: a `PANELS` reply that still lists the Studio zones in Podcast, and a Podcast face that
/// empties the zones and does not give them back to Studio.
#[test]
fn podcast_lays_out_no_dock_zone() {
    let scratch = Scratch::new("panels-reply");
    let mut app = a_window(&scratch);
    let before = ask(&mut app, "PANELS");
    for zone in ["zone.left", "zone.right", "zone.bottom"] {
        assert_ne!(field(&before, zone), "-", "Studio starts with panels in {zone}: {before}");
    }

    ask(&mut app, "FACE podcast");
    let podcast = ask(&mut app, "PANELS");
    for zone in ["zone.left", "zone.right", "zone.bottom"] {
        assert_eq!(field(&podcast, zone), "-", "Podcast has no {zone}: {podcast}");
    }

    ask(&mut app, "FACE studio");
    assert_eq!(ask(&mut app, "PANELS"), before, "Studio gets its panels back");
}

/// Catches: only the `PANELS` reply changed while the frame still draws the zones, zones hidden
/// at Record but drawn at another step, and a Podcast frame with no editor or with a side panel
/// left beside the editor at Record.
#[test]
fn podcast_frame_draws_no_dock_zone_at_any_step() {
    let scratch = Scratch::new("frame-steps");
    let mut app = a_window(&scratch);
    let studio = draw(&mut app);
    assert_eq!(studio.zones.len(), 3, "the Studio frame draws three zones");
    assert!(studio.editor_rect().width() < FULL_WIDTH, "the Studio editor has panels beside it");

    ask(&mut app, "FACE podcast");
    for step in ["record", "clean", "check", "publish"] {
        ask(&mut app, &format!("STEP {step}"));
        let frame = draw(&mut app);
        assert_no_studio_layout(&frame, step);
    }

    ask(&mut app, "STEP record");
    let record = draw(&mut app);
    assert!(record.tabs.is_empty(), "Record has no panel of its own: {:?}", record.tabs);
    let editor = record.editor_rect();
    assert!(editor.width() >= FULL_WIDTH, "at Record nothing is beside the editor: {editor:?}");
    assert!(!draws_match(&record), "Record draws no Match Loudness panel");
}

/// Catches: Publish drawn without its Match Loudness panel (all panels dropped), the panel left to
/// the user's Studio choice (closed there, so missing here), the panel staying on after the step
/// changes, and the user's closed panel being reopened in Studio.
#[test]
fn podcast_publish_draws_the_match_panel_and_no_other_step_does() {
    let scratch = Scratch::new("publish");
    let mut app = a_window(&scratch);
    // The two texts below are how a drawn Match Loudness panel is told: Studio draws them.
    ask(&mut app, "PANEL activate match");
    assert!(draws_match(&draw(&mut app)), "Studio draws the Match Loudness panel when its tab is in front");
    app.set_panel("match", false);
    assert!(!draws_match(&draw(&mut app)), "and not once it is closed");

    ask(&mut app, "FACE podcast");
    ask(&mut app, "STEP publish");
    let publish = draw(&mut app);
    assert!(draws_match(&publish), "Publish draws the Match Loudness panel; drawn: {:?}", publish.texts);
    assert_no_studio_layout(&publish, "publish");
    assert!(publish.tabs.iter().all(|id| id == "match"), "Publish draws no other panel's tab: {:?}", publish.tabs);

    for step in ["record", "clean", "check"] {
        ask(&mut app, &format!("STEP {step}"));
        assert!(!draws_match(&draw(&mut app)), "{step} draws no Match Loudness panel");
    }

    ask(&mut app, "FACE studio");
    assert!(!app.panels.is_shown("match"), "the panel the user closed stays closed in Studio");
}
