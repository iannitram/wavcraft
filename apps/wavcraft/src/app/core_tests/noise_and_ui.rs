//! Core tests for noise prints, snap buttons, effects, channel chips, and lasso.

/// G1.2: NOISE_PRINT SAVE and LOAD carry the current print through a file. The print is
/// process-wide, so every assertion about it lives in this one test.
#[test]
fn g1_control_save_then_load_restores_current_print() {
    use wavcraft_core::{AudioBuffer, Document, noise};
    let dir = std::env::temp_dir().join(format!("wavcraft-g1-2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    noise::clear();
    {
        let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
        let mut app = crate::app::WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
        app.settings_path = None;
        app.recent_path = None;
        let ctx = app.ctx.clone();
        let samples: Vec<f32> = (0..24_000u64).map(|i| (((i * 7919) % 2001) as f32 / 1000.0 - 1.0) * 0.1).collect();
        let state = Document::from_buffer(AudioBuffer { sample_rate: 48_000, channels: vec![samples] }).expect("a document").state;
        app.add_document(state, &ctx);
        while app.rebuilding.is_some() {
            app.finish_rebuild();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let print = noise::capture(app.editor.as_ref().expect("open").history.current(), 0..24_000).expect("a print");
        noise::set_current(print.clone());

        let ask = |app: &mut crate::app::WaveApp, line: &str| app.control_request(line, &ctx);
        let file = dir.join("p.wcnp");
        assert!(ask(&mut app, &format!("NOISE_PRINT SAVE {}", file.display())).starts_with("OK frames="));
        assert!(file.exists());

        noise::clear();
        assert_eq!(ask(&mut app, "NOISE_PRINT"), "OK none");
        assert!(ask(&mut app, &format!("NOISE_PRINT LOAD {}", file.display())).starts_with("OK frames="));
        assert_eq!(*noise::current().expect("loaded"), print);

        let missing = dir.join("missing.wcnp");
        assert!(ask(&mut app, &format!("NOISE_PRINT LOAD {}", missing.display())).starts_with("ERR"));
        assert_eq!(*noise::current().expect("still loaded"), print);

        noise::clear();
        let q = dir.join("q.wcnp");
        assert!(ask(&mut app, &format!("NOISE_PRINT SAVE {}", q.display())).starts_with("ERR"));
        assert!(!q.exists());

        assert_eq!(ask(&mut app, "NOISE_PRINT FROB"), "ERR NOISE_PRINT [SAVE|LOAD <path>]");
    }
    noise::clear();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_snap_button_is_pressed_while_snapping_is_on() {
    let snap_item = crate::app::menus::toolbar_item("view.snap.toggle").expect("Snap is on the toolbar");
    let play_item = crate::app::menus::toolbar_item("transport.playStop").expect("Play/Stop is on the toolbar");

    assert!(crate::app::WaveApp::toolbar_item_on(&snap_item, false, true, false));
    assert!(!crate::app::WaveApp::toolbar_item_on(&snap_item, false, false, true));
    assert!(crate::app::WaveApp::toolbar_item_on(&play_item, true, false, false));
    let spectral = crate::app::menus::toolbar_item("view.spectral.toggle").expect("Spectral is on the toolbar");
    assert!(crate::app::WaveApp::toolbar_item_on(&spectral, false, false, true));
    assert!(!crate::app::WaveApp::toolbar_item_on(&spectral, true, true, false));
}

#[test]
fn one_shot_effects_resolve_by_their_control_names() {
    use crate::app::one_shot_effect as find;
    use wavcraft_core::actions::ActionId;
    assert_eq!(find("reverse"), Some(ActionId::Reverse));
    assert_eq!(find("fadeIn.linear"), Some(ActionId::FadeInLinear));
    assert_eq!(find("fadeOut.cosine"), Some(ActionId::FadeOutCosine));
    // Registry effects and unknown names are not one-shots.
    assert_eq!(find("gain"), None);
    assert_eq!(find("effect.reverse"), None);
    assert_eq!(find("nonesuch"), None);
}

#[test]
fn channel_chips_prefer_document_names() {
    assert_eq!(crate::app::chip_label(Some("Renamed"), "FL"), "Renamed");
    assert_eq!(crate::app::chip_label(Some("iXML boom"), "1"), "iXML boom");
}

#[test]
fn unnamed_channel_chips_use_speaker_labels_or_numbers() {
    for (mask, channels, expected) in [
        (None, 2, vec!["1", "2"]),
        (None, 6, vec!["1", "2", "3", "4", "5", "6"]),
        (Some(0), 2, vec!["1", "2"]),
        (Some(0x3F), 2, vec!["1", "2"]),
        (Some(0x3F), 6, vec!["FL", "FR", "FC", "LFE", "BL", "BR"]),
    ] {
        let fallback = wavcraft_core::channels::labels(mask, channels);
        for name in [None, Some("")] {
            let labels: Vec<_> = fallback.iter().map(|label| crate::app::chip_label(name, label)).collect();
            assert_eq!(labels, expected);
        }
    }
}

#[test]
fn the_lasso_selects_time_like_the_select_tool() {
    use crate::app::Tool;
    assert!(Tool::Lasso.selects_time());
    assert!(Tool::Select.selects_time());
    assert!(!Tool::Hand.selects_time() && !Tool::Zoom.selects_time() && !Tool::Marquee.selects_time());
}

#[test]
fn marker_flag_is_grabbed_only_by_a_primary_drag_with_a_marker_tool() {
    use crate::app::{Tool, marker_drag_may_start as may};
    use egui::PointerButton::{Middle, Primary, Secondary};
    assert!(may(Primary, Tool::Select));
    assert!(may(Primary, Tool::Marquee));
    assert!(!may(Primary, Tool::Hand));
    assert!(!may(Primary, Tool::Zoom));
    for tool in [Tool::Select, Tool::Hand, Tool::Zoom, Tool::Marquee] {
        assert!(!may(Secondary, tool));
        assert!(!may(Middle, tool));
    }
}
