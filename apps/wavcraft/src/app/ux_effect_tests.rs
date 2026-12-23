//! Effect dialogs: they can be dragged, they hold no dead controls, Normalize fits its rows,
//! and the Parametric Equalizer's handle labels read.

use egui::{Pos2, Rect, vec2};

use super::ux_probe_tests::{at, texts};
use super::*;

type Drawn = Vec<(String, Rect, Color32)>;

fn dialog(id: &str) -> EffectDialog {
    let index = wavcraft_core::effects::all().iter().position(|e| e.id() == id).expect("the effect");
    EffectDialog::new(u16::try_from(index).expect("a small index"), None).expect("a dialog")
}

fn run(ctx: &egui::Context, d: &mut EffectDialog, events: Vec<egui::Event>) -> Drawn {
    let screen = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: screen, events, ..Default::default() }, |ui| {
        d.show(ui.ctx(), None);
    });
    out.textures_delta.clear();
    texts(&out.shapes)
}

fn open(id: &str) -> (egui::Context, EffectDialog, Drawn) {
    let (ctx, mut d) = (egui::Context::default(), dialog(id));
    let mut drawn = Vec::new();
    for _ in 0..4 {
        drawn = run(&ctx, &mut d, Vec::new());
    }
    (ctx, d, drawn)
}

#[test]
fn effect_windows_can_be_dragged_aside() {
    for (id, title) in [("echo", "Effect - Echo"), ("parametric_eq", "Effect - Parametric Equalizer")] {
        let (ctx, mut d, drawn) = open(id);
        let from = at(&drawn, title).center();
        let to = from + vec2(120.0, 40.0);
        let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for events in [vec![egui::Event::PointerMoved(from)], vec![press(from, true)], vec![egui::Event::PointerMoved(to)], vec![press(to, false)]] {
            run(&ctx, &mut d, events);
        }
        let now = at(&run(&ctx, &mut d, Vec::new()), title).center();
        assert!((now - from).x > 60.0, "{id}: still at {now:?}, was {from:?}");
    }
}

#[test]
fn no_control_that_can_never_be_used_is_shown() {
    for (id, gone) in [
        ("echo", &["Delay Time Units:", "\u{1F501}"][..]),
        ("delay", &["Delay Time Units:"][..]),
        ("parametric_eq", &["Loop"][..]),
        ("pitch_shift", &["Precision", "Pitch Settings", "High Precision"][..]),
    ] {
        let (.., drawn) = open(id);
        for text in gone {
            assert!(!drawn.iter().any(|(t, ..)| t == text), "{id} still shows {text:?}");
        }
        assert!(drawn.iter().any(|(t, ..)| t == "Apply"), "{id} is drawn: {drawn:?}");
    }
}

#[test]
fn normalize_is_as_tall_as_its_rows() {
    let (.., drawn) = open("normalize");
    let (first, button) = (at(&drawn, "Normalize To:"), at(&drawn, "Apply"));
    assert!(button.top() - first.bottom() < 100.0, "{first:?} then {button:?}");
    // No fixed tick before the first row: its label starts where the other rows do.
    let below = at(&drawn, "Normalize All Channels Equally");
    assert!(first.left() < below.left() + 1.0, "{first:?} against {below:?}");
}

#[test]
fn the_equalizer_s_handle_labels_read_in_every_set() {
    for set in [theme::ThemeSet::Dark, theme::ThemeSet::Light, theme::ThemeSet::Charcoal, theme::ThemeSet::Classic] {
        theme::set_theme(set);
        let (.., drawn) = open("parametric_eq");
        // The handle's label is above the plot's buttons of the same name.
        let handle = drawn.iter().filter(|(t, ..)| t == "3").min_by(|a, b| a.1.top().total_cmp(&b.1.top())).expect("band 3");
        let ratio = theme::contrast_ratio(handle.2, theme::pal().background);
        assert!(ratio >= 4.5, "{set:?}: {ratio:.2}:1");
    }
    theme::set_theme(theme::ThemeSet::Dark);
}

#[test]
fn the_equalizer_s_lit_band_buttons_read_in_every_set() {
    for set in [theme::ThemeSet::Dark, theme::ThemeSet::Light, theme::ThemeSet::Charcoal, theme::ThemeSet::Classic] {
        theme::set_theme(set);
        let (.., drawn) = open("parametric_eq");
        // The band's button is the lowest "3": the plot's handle and the matrix head are above.
        let button = drawn.iter().filter(|(t, ..)| t == "3").max_by(|a, b| a.1.top().total_cmp(&b.1.top())).expect("band 3");
        let ratio = theme::contrast_ratio(button.2, theme::pal().well);
        assert!(ratio >= 3.0, "{set:?}: {ratio:.2}:1");
    }
    theme::set_theme(theme::ThemeSet::Dark);
}

/// The fills of every rectangle wider than a meter.
fn wide_fills(shape: &egui::Shape, out: &mut Vec<Color32>) {
    match shape {
        egui::Shape::Rect(r) if r.rect.width() > 200.0 && r.rect.height() > 60.0 => out.push(r.fill),
        egui::Shape::Vec(v) => v.iter().for_each(|s| wide_fills(s, out)),
        _ => {}
    }
}

#[test]
fn effect_plots_stand_on_the_plot_ground_in_light() {
    theme::set_theme(theme::ThemeSet::Light);
    for id in ["deesser", "notch", "dynamics_processing"] {
        let (ctx, mut d, _) = open(id);
        let mut fills = Vec::new();
        // The window fades in; its colours are only whole once that is over.
        for _ in 0..30 {
            let screen = Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
            let mut out = ctx.run_ui(egui::RawInput { screen_rect: screen, ..Default::default() }, |ui| {
                d.show(ui.ctx(), None);
            });
            out.textures_delta.clear();
            fills.clear();
            out.shapes.iter().for_each(|s| wide_fills(&s.shape, &mut fills));
        }
        assert!(fills.contains(&theme::pal().background), "{id}: {fills:?}");
        assert!(!fills.contains(&theme::pal().black), "{id} has a black plot");
    }
    theme::set_theme(theme::ThemeSet::Dark);
}
