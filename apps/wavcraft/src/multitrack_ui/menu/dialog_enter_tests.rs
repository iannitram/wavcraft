//! The filled button against what a real Enter press does in the Multitrack Editor's dialogs
//! (design audit dialogs-18).

use egui::{Context, Event, Key, Modifiers, Shape};

use super::super::MtView;
use super::super::state::NewDialog;
use super::*;

/// One frame with the dialogs drawn: whether the last `label` drawn is in a filled button's ink.
fn frame(view: &mut MtView, ctx: &Context, events: Vec<Event>, label: &str) -> Option<bool> {
    run(view, ctx, events, true, label)
}

/// As [`frame`], with the window in front or not.
fn run(view: &mut MtView, ctx: &Context, events: Vec<Event>, focused: bool, label: &str) -> Option<bool> {
    fn walk(shape: &Shape, label: &str, ink: egui::Color32, found: &mut Option<bool>) {
        match shape {
            Shape::Text(t) if t.galley.text() == label => {
                *found = Some(t.galley.job.sections.first().is_some_and(|s| s.format.color == ink));
            }
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, label, ink, found)),
            _ => {}
        }
    }
    let screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)));
    let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, focused, ..Default::default() }, |ui| {
        view.dialog_ui(ui.ctx());
        view.menu_dialogs(ui.ctx());
    });
    out.textures_delta.clear();
    let ink = ctx.global_style().visuals.selection.stroke.color;
    let mut found = None;
    out.shapes.iter().for_each(|s| walk(&s.shape, label, ink, &mut found));
    found
}

fn settle(view: &mut MtView, ctx: &Context, label: &str) -> bool {
    for _ in 0..4 {
        frame(view, ctx, Vec::new(), label);
    }
    frame(view, ctx, Vec::new(), label).unwrap_or_else(|| panic!("no {label}"))
}

fn press(view: &mut MtView, ctx: &Context, key: Key) {
    let event = Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    frame(view, ctx, vec![event], "");
    for _ in 0..4 {
        frame(view, ctx, Vec::new(), "");
    }
}

fn session(view: &mut MtView) {
    view.dialog =
        Some(NewDialog { name: "Take".into(), folder: String::new(), rate: 48_000, bits: 32, five_one: false, focus_name: true, opened_on: None });
}

fn rename(view: &mut MtView) {
    view.inline_rename = Some(InlineRenameForm { clip: Default::default(), name: "X".into(), focus: true });
}

/// How to open a dialog with a name field, and whether it is still up.
type Named = (fn(&mut MtView), fn(&MtView) -> bool);

/// egui's own memory says who has the keyboard, in front or not: the mark does not flicker off.
#[test]
fn ok_stays_filled_when_the_window_is_not_in_front() {
    for open in [session as fn(&mut MtView), rename] {
        let (ctx, mut view) = (Context::default(), MtView::default());
        open(&mut view);
        settle(&mut view, &ctx, "OK");
        run(&mut view, &ctx, Vec::new(), false, "OK");
        assert_eq!(run(&mut view, &ctx, Vec::new(), false, "OK"), Some(true));
    }
}

#[test]
fn ok_is_filled_while_the_name_has_the_keyboard_and_not_after() {
    let cases: [Named; 2] = [(session, |v| v.dialog.is_some()), (rename, |v| v.inline_rename.is_some())];
    for (open, up) in cases {
        let (ctx, mut view) = (Context::default(), MtView::default());
        open(&mut view);
        assert!(settle(&mut view, &ctx, "OK"));
        press(&mut view, &ctx, Key::Enter);
        assert!(!up(&view), "Enter pressed OK");
        let (ctx, mut view) = (Context::default(), MtView::default());
        open(&mut view);
        settle(&mut view, &ctx, "OK");
        // Out of the name field, with nothing else holding the keyboard.
        ctx.memory_mut(|m| m.focused().inspect(|id| m.surrender_focus(*id)));
        assert!(!settle(&mut view, &ctx, "OK"));
        press(&mut view, &ctx, Key::Enter);
        assert!(up(&view), "Enter did nothing");
    }
}

#[test]
fn clip_gain_s_done_stays_filled_with_the_slider_in_hand_and_enter_presses_it() {
    for tabs in 0..4 {
        let (ctx, mut view) = (Context::default(), MtView::default());
        view.inline_gain = Some(InlineGainForm { clips: Vec::new(), gain_db: 0.0, checkpointed: false });
        settle(&mut view, &ctx, "Done");
        for _ in 0..tabs {
            press(&mut view, &ctx, Key::Tab);
        }
        assert!(settle(&mut view, &ctx, "Done"), "{tabs} tabs");
        press(&mut view, &ctx, Key::Enter);
        assert!(view.inline_gain.is_none(), "{tabs} tabs");
    }
}
