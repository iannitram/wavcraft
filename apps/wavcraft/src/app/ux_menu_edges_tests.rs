//! What the menus draw: every tick box and radio has an edge that stands off the menu.

use egui::epaint::ClippedShape;
use egui::{Shape, Stroke, vec2};

use super::ux_probe_tests::{Scratch, at, frame, settle, texts, with_tone};
use super::*;

/// The outline of every tick box and radio circle among `shapes`, those `size` across.
fn outlines(shapes: &[ClippedShape], size: f32) -> Vec<Stroke> {
    fn walk(shape: &Shape, size: f32, out: &mut Vec<Stroke>) {
        match shape {
            Shape::Rect(r) if r.rect.size() == vec2(size, size) => out.push(r.stroke),
            Shape::Circle(c) if (c.radius * 2.0 - size).abs() <= 2.0 && c.fill != Color32::TRANSPARENT => out.push(c.stroke),
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, size, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    shapes.iter().for_each(|s| walk(&s.shape, size, &mut out));
    out
}

/// Move to `text` and click it (`press`) or only rest on it; the settled frame's shapes.
fn point_at(app: &mut WaveApp, text: &str, press: bool) -> Vec<ClippedShape> {
    let pos = at(&texts(&settle(app)), text).center();
    let button = |pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    let mut events = vec![egui::Event::PointerMoved(pos)];
    if press {
        events.extend([button(true), button(false)]);
    }
    for event in events {
        frame(app, egui::vec2(1280.0, 800.0), vec![event]);
    }
    settle(app)
}

/// At least `least` boxes or radios are drawn, each with a 3:1 edge against the menu.
#[track_caller]
fn all_edged(app: &WaveApp, shapes: &[ClippedShape], least: usize, what: &str) {
    let style = app.ctx.global_style();
    let found = outlines(shapes, style.spacing.icon_width);
    assert!(found.len() >= least, "{what}: {} boxes found", found.len());
    for stroke in found {
        let ratio = theme::contrast_ratio(stroke.color, style.visuals.window_fill);
        // A greyed row is faded as a whole (and exempt from the ratio), but keeps its edge.
        let reads = stroke.color.a() < 255 || ratio >= 3.0;
        assert!(stroke.width >= 1.0 && reads, "{what}: an edge of {stroke:?} is {ratio:.2}:1");
    }
}

#[test]
fn boxes_and_radios_keep_their_edge_in_the_menu_bar_and_the_menus() {
    for chosen in [settings::Theme::Light, settings::Theme::Dark] {
        let scratch = Scratch::new(&format!("menu-edges-{}", chosen.name()));
        let mut app = with_tone(&scratch);
        app.settings.theme = chosen;
        let bar = settle(&mut app);
        all_edged(&app, &bar, 1, "menu bar (Metronome)");
        for (menu, sub, least) in [
            (menus::bar::VIEW, None, 6),
            (menus::bar::WINDOW, None, 8),
            (menus::bar::EDIT, Some(menus::bar::SNAPPING), 3),
            (menus::bar::FILE, Some(menus::bar::SAMPLE_TYPE), 4),
        ] {
            let mut shapes = point_at(&mut app, &menu.label(), true);
            if let Some(sub) = sub {
                shapes = point_at(&mut app, &sub.label(), false);
            }
            // The menu bar's own Metronome box is among them.
            all_edged(&app, &shapes, least + 1, &format!("{} {}", chosen.name(), menu.label()));
            let escape = egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
            frame(&mut app, egui::vec2(1280.0, 800.0), vec![escape]);
            settle(&mut app);
        }
    }
}
