//! A3.7: the Save As / Export window, drawn headless and read through the accessibility tree.

use super::*;
use egui::accesskit::{Node, Role, Toggled};

/// One frame of the Save As / Export window; the accessibility nodes it drew.
fn export_frame(app: &mut WaveApp, events: Vec<egui::Event>) -> Vec<Node> {
    let ctx = app.ctx.clone();
    ctx.enable_accesskit();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 800.0));
    let raw = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
    let mut output = ctx.run_ui(raw, |_ui| app.export_window(&ctx));
    output.textures_delta.clear();
    match output.platform_output.accesskit_update {
        Some(update) => update.nodes.into_iter().map(|(_, node)| node).collect(),
        None => Vec::new(),
    }
}

/// The window with MP3 chosen. A window sizes itself on its first frame and shows on its second.
fn mp3_window_nodes(app: &mut WaveApp) -> Vec<Node> {
    assert!(ask(app, "SAVEOPTS set mp3 16").starts_with("OK format=mp3"));
    app.export_open = true;
    export_frame(app, Vec::new());
    export_frame(app, Vec::new())
}

/// The widget whose label or value is exactly `text`.
fn named<'a>(nodes: &'a [Node], text: &str) -> &'a Node {
    nodes.iter().find(|n| n.label() == Some(text) || n.value() == Some(text)).unwrap_or_else(|| panic!("the window drew nothing named {text:?}"))
}

#[test]
fn the_save_as_window_shows_the_mp3_choices() {
    let scratch = Scratch::new("window-stereo");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(240_000));
    let nodes = mp3_window_nodes(&mut app);
    // The format buttons include MP3, and it is the chosen one.
    for name in ["WAV", "AIFF", "FLAC", "MP3"] {
        named(&nodes, name);
    }
    assert_eq!(named(&nodes, "MP3").toggled(), Some(Toggled::True));
    // The bit-rate list: 14 values, 32 to 320, and 192 is the one selected.
    assert_eq!(MP3_BITRATES.len(), 14);
    assert_eq!((MP3_BITRATES[0], MP3_BITRATES[13]), (32, 320));
    assert_eq!(app.mp3_bitrate, 192);
    assert!(nodes.iter().any(|n| n.role() == Role::ComboBox && n.value() == Some("192 kbps")));
    // A stereo file: the Mono box is on offer. The sample-type row is greyed.
    assert!(!named(&nodes, "Mono").is_disabled());
    for ty in [SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32] {
        assert!(named(&nodes, ty.describe()).is_disabled(), "{} should be greyed", ty.describe());
    }
    // The size line says constant bit rate, and the control line's dialog path still saves.
    let size = nodes.iter().filter_map(|n| n.value()).find(|v| v.starts_with("File size:")).expect("a size line");
    assert!(size.contains("constant bit rate"), "{size}");
    let out = scratch.0.join("w.mp3");
    assert_eq!(ask(&mut app, &format!("SAVEOPTS dialog mp3 16 {}", out.display())), "OK");
    settle(&mut app);
    assert!(out.exists());
}

#[test]
fn the_mono_box_is_greyed_for_a_mono_file() {
    let scratch = Scratch::new("window-mono");
    let mut app = open_wav(&scratch, "mono.wav", &stereo_samples(240_000)[..1]);
    let nodes = mp3_window_nodes(&mut app);
    assert!(named(&nodes, "Mono").is_disabled());
    assert!(named(&nodes, SampleType::Int16.describe()).is_disabled());
}

#[test]
fn the_bit_rate_list_has_the_14_rates() {
    let scratch = Scratch::new("window-list");
    let mut app = open_wav(&scratch, "five.wav", &stereo_samples(240_000));
    let nodes = mp3_window_nodes(&mut app);
    let b = nodes.iter().find(|n| n.role() == Role::ComboBox && n.value() == Some("192 kbps")).and_then(|n| n.bounds()).expect("the bit-rate box");
    let pos = egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
    let click = |pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE },
        ]
    };
    export_frame(&mut app, click(true));
    export_frame(&mut app, click(false));
    export_frame(&mut app, Vec::new());
    let nodes = export_frame(&mut app, Vec::new());
    let mut shown: Vec<String> = nodes.iter().filter_map(|n| n.label().or(n.value())).filter(|t| t.ends_with(" kbps")).map(str::to_string).collect();
    shown.sort();
    shown.dedup();
    let mut want: Vec<String> = MP3_BITRATES.iter().map(|b| format!("{b} kbps")).collect();
    want.sort();
    assert_eq!(shown, want);
}
