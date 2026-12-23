//! The `UI` verbs open a real menu and submenu by their labels.

use super::UiDriver;
use crate::app::l5_5_find_tests::{ask as control, scratch, window};

/// One pass of a window with a File menu holding an Export submenu.
fn frame(ctx: &egui::Context, chosen: &mut bool) {
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0))), ..Default::default() };
    let mut output = ctx.run_ui(input, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                ui.menu_button("Export", |ui| *chosen |= ui.button("Audio").clicked());
            });
        });
    });
    output.textures_delta.clear();
}

/// Ask the driver and draw until what it queued has been taken.
fn ask(ctx: &egui::Context, line: &str, chosen: &mut bool) -> String {
    let answer = ctx.with_plugin(|d: &mut UiDriver| d.command(ctx, line)).unwrap_or_default();
    for _ in 0..8 {
        frame(ctx, chosen);
    }
    answer
}

#[test]
fn clicks_open_a_menu_and_its_submenu_by_label() {
    let ctx = egui::Context::default();
    ctx.add_plugin(UiDriver::default());
    let mut chosen = false;
    frame(&ctx, &mut chosen);
    assert!(ask(&ctx, "find Export*", &mut chosen).starts_with("ERR"), "the menu starts closed");
    for line in ["click File", "click Export*", "click Audio"] {
        let answer = ask(&ctx, line, &mut chosen);
        assert!(answer.starts_with("OK"), "{line}: {answer}");
    }
    assert!(chosen, "the submenu entry was clicked");
    assert!(ask(&ctx, "state", &mut chosen).starts_with("OK pending=0"));
    assert!(ask(&ctx, "size nan 10", &mut chosen).starts_with("ERR"));
}

#[test]
fn the_ui_line_reaches_the_window_and_opens_the_two_dialogs() {
    let dir = scratch("ui-verbs");
    let mut app = window(&dir);
    assert!(control(&mut app, "UI state").starts_with("OK pending=0"));
    assert_eq!(control(&mut app, "UI open speechmodel"), "OK");
    assert_eq!(app.transcript_confirm, Some(true));
    assert!(control(&mut app, &format!("UI open rawimport {}", dir.join("none.raw").display())).starts_with("ERR"));
    assert!(app.raw_import.is_none(), "a missing file opens nothing");
    let file = dir.join("some.raw");
    std::fs::write(&file, [0u8; 64]).expect("write the raw file");
    assert_eq!(control(&mut app, &format!("UI open rawimport {}", file.display())), "OK");
    assert!(app.raw_import.is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn drawn_text_is_copied_only_while_a_ui_line_needs_it() {
    let ctx = egui::Context::default();
    ctx.add_plugin(UiDriver::default());
    let mut chosen = false;
    let copied = |ctx: &egui::Context| ctx.with_plugin(|d: &mut UiDriver| d.texts.len()).unwrap_or_default();
    frame(&ctx, &mut chosen);
    assert_eq!(copied(&ctx), 0, "nothing asked yet");
    assert!(ask(&ctx, "state", &mut chosen).starts_with("OK"));
    assert!(copied(&ctx) > 0, "copied after a UI line");
    for _ in 0..super::KEEP {
        frame(&ctx, &mut chosen);
    }
    assert_eq!(copied(&ctx), 0, "no longer needed");
    assert!(ask(&ctx, "find File", &mut chosen).contains("ask again"));
    assert!(ask(&ctx, "find File", &mut chosen).starts_with("OK"));
}

/// Send a `UI` line to the whole window and draw until it has been acted on.
fn drive(app: &mut crate::app::WaveApp, line: &str) -> String {
    let ctx = app.ctx.clone();
    let answer = app.control_request(line, &ctx);
    let mut frame = eframe::Frame::_new_kittest();
    for _ in 0..8 {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
        let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
        output.textures_delta.clear();
    }
    answer
}

/// A build that offers Multitrack had two File > New submenus, the second hiding Audio File….
#[test]
fn file_new_is_one_submenu_with_every_new_entry() {
    let dir = scratch("ui-file-new");
    let mut app = window(&dir);
    drive(&mut app, "UI state");
    let opened = drive(&mut app, "UI click #0 File");
    assert!(opened.starts_with("OK"), "{opened}");
    let hovered = drive(&mut app, "UI hover New");
    assert!(hovered.starts_with("OK"), "{hovered} {opened}");
    for entry in ["Audio File…", "Multitrack Session…"] {
        let answer = drive(&mut app, &format!("UI find {entry}"));
        assert!(answer.starts_with("OK"), "{entry}: {answer}");
    }
    let _ = std::fs::remove_dir_all(dir);
}
