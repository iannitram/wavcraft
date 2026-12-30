//! Core tests for history arrows, key simulation, brightness, drops, ticks, and palettes.

use crate::app::*;

#[test]
fn history_arrows_stop_at_the_ends() {
    use crate::app::history_arrow_target as t;
    assert_eq!(t(0, 3, false), None);
    assert_eq!(t(0, 3, true), Some(1));
    assert_eq!(t(2, 3, true), None);
    assert_eq!(t(2, 3, false), Some(1));
    assert_eq!(t(0, 1, true), None);
}

/// Runs three frames on a fresh context: frame 1 draws a text field and (when `focus`) asks for focus,
/// frame 2 lets that focus settle, frame 3 delivers one key press and returns what `pressed_commands` reports.
pub(super) fn commands_for_key(focus: bool, key: Key, modifiers: egui::Modifiers) -> Vec<Command> {
    let ctx = egui::Context::default();
    let mut text = String::from("10");
    let keymap = Keymap::new();
    let mut frame = |events: Vec<egui::Event>, ask_focus: bool| -> Vec<Command> {
        let raw = egui::RawInput { events, ..Default::default() };
        let mut found = Vec::new();
        let mut output = ctx.run_ui(raw, |ui| {
            let r = ui.text_edit_singleline(&mut text);
            if ask_focus {
                r.request_focus();
            }
            found = pressed_commands(ui.ctx(), &keymap, false);
        });
        output.textures_delta.clear();
        found
    };
    let _ = frame(Vec::new(), focus);
    let _ = frame(Vec::new(), false);
    let press = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    frame(vec![press], false)
}

#[test]
fn brightness_scales_colours_and_stays_in_range() {
    assert_eq!(brighten(theme::rgb(100, 200, 50), 1.0), theme::rgb(100, 200, 50));
    assert_eq!(brighten(theme::rgb(100, 200, 50), 0.5), theme::rgb(50, 100, 25));
    assert_eq!(brighten(theme::rgb(100, 200, 50), 1.5), theme::rgb(150, 255, 75));
}

#[test]
fn a_drop_opens_the_first_file_that_has_a_path() {
    #[derive(Debug)]
    struct Dropped(PathBuf);
    impl egui::DroppedFile for Dropped {
        /// Return the dropped file path.
        fn path(&self) -> &std::path::Path {
            &self.0
        }
        /// Read the dropped file bytes.
        fn bytes(&self) -> Result<Vec<u8>, String> {
            Err("not a file".to_string())
        }
    }
    let file = |path: &str| -> Arc<dyn egui::DroppedFile + Send + Sync> { Arc::new(Dropped(PathBuf::from(path))) };
    assert_eq!(dropped_path(&[]), None);
    assert_eq!(dropped_path(&[file("")]), None);
    assert_eq!(dropped_path(&[file(""), file("/a/b.wav"), file("/c.wav")]), Some(PathBuf::from("/a/b.wav")));
}

#[test]
fn tick_labels_are_exact_at_any_sample_rate() {
    let tick_label = |s: f64| TimeFormat::Decimal.format_tick(s, 44_100);
    let labels: Vec<String> = (0..8).map(|k| tick_label(f64::from(k) * 0.001)).collect();
    assert_eq!(labels, ["0:00.000", "0:00.001", "0:00.002", "0:00.003", "0:00.004", "0:00.005", "0:00.006", "0:00.007"]);
    assert_eq!(tick_label(3723.5), "1:02:03.500");
    // The old route, through a frame at 44.1 kHz, dropped a millisecond.
    assert_eq!(wavcraft_core::format_time((0.003f64 * 44_100.0).round() as usize, 44_100), "0:00.002");
}

#[test]
fn the_palette_runs_dark_to_light() {
    let p = palette(settings::SpecPalette::Ember, 1.0, 1.0);
    assert_eq!(p.len(), 256);
    assert_eq!(p[0], theme::rgb(0, 0, 0));
    assert_eq!(p[255], theme::rgb(255, 250, 215));
    let brightness = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
    assert!(p.windows(2).all(|w| brightness(w[1]) + 3 >= brightness(w[0])), "brightness never drops");
}

#[test]
fn silence_longer_than_a_day_is_rejected() {
    assert_eq!(silence_frames(1.0, 44_100), Ok(44_100));
    assert_eq!(silence_frames(86_400.0, 48_000), Ok(4_147_200_000));
    assert!(silence_frames(86_400.5, 48_000).is_err());
    assert!(silence_frames(1e20, 44_100).is_err());
    assert!(silence_frames(f64::INFINITY, 44_100).is_err());
    assert!(silence_frames(0.0, 44_100).is_err());
}

#[test]
fn every_palette_is_256_colours_and_contrast_widens() {
    for which in settings::SpecPalette::ALL {
        assert_eq!(palette(*which, 1.0, 1.0).len(), 256, "{}", which.name());
    }
    assert_eq!(contrast(theme::rgb(100, 128, 200), 1.0), theme::rgb(100, 128, 200));
    assert_eq!(contrast(theme::rgb(100, 128, 200), 2.0), theme::rgb(72, 128, 255));
    let mono = palette(settings::SpecPalette::Mono, 1.0, 1.0);
    assert_eq!((mono[0], mono[255]), (theme::pal().black, theme::pal().white));
    assert_ne!(palette(settings::SpecPalette::Glacier, 1.0, 1.0), palette(settings::SpecPalette::Ember, 1.0, 1.0));
}

#[test]
fn lanes_stack_without_gaps() {
    let area = Rect::from_min_max(pos2(0.0, 100.0), pos2(800.0, 300.0));
    assert_eq!(lane(area, 0, 2), Rect::from_min_max(pos2(0.0, 100.0), pos2(800.0, 200.0)));
    assert_eq!(lane(area, 1, 2), Rect::from_min_max(pos2(0.0, 200.0), pos2(800.0, 300.0)));
    assert_eq!(lane(area, 0, 0), area);
}
