//! The Multitrack Editor's dialogs open in the middle (design audit dialogs-17), and their close
//! box and Esc do what Cancel does (dialogs-18).

use egui::{Context, Event, Id, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use wavcraft_core::multitrack::Multitrack;
use wavcraft_core::multitrack::soundcraft_model::{BitDepthSetting, ChannelFormat, ClipId, TrackId};

use super::super::MtView;
use super::super::state::{NewDialog, PropsForm};
use super::*;

/// One frame with every Multitrack dialog drawn.
fn frame(view: &mut MtView, ctx: &Context, events: Vec<Event>) {
    let screen_rect = Some(egui::Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0)));
    let mut out = ctx.run_ui(egui::RawInput { screen_rect, events, ..Default::default() }, |ui| {
        view.dialog_ui(ui.ctx());
        view.props_ui(ui.ctx());
        view.menu_dialogs(ui.ctx());
    });
    out.textures_delta.clear();
}

fn settle(view: &mut MtView, ctx: &Context) {
    for _ in 0..4 {
        frame(view, ctx, Vec::new());
    }
}

/// A dialog's title, how to open it and whether it is still up.
type Case = (&'static str, fn(&mut MtView), fn(&MtView) -> bool);

#[test]
fn the_close_box_and_esc_cancel() {
    let cases: [Case; 10] = [
        (
            "New Multitrack Session",
            |v| {
                v.dialog = Some(NewDialog {
                    name: "Take".into(),
                    folder: String::new(),
                    rate: 48_000,
                    bits: 32,
                    five_one: false,
                    focus_name: true,
                    opened_on: None,
                });
            },
            |v| v.dialog.is_some(),
        ),
        (
            "Clip Properties",
            |v| {
                v.mt = Multitrack::new("Menu", 48_000, BitDepthSetting::Float32).ok();
                v.props = Some(PropsForm {
                    track: TrackId::default(),
                    clip: ClipId::default(),
                    name: "X".into(),
                    gain: 0.0,
                    fade_in_ms: 0.0,
                    fade_out_ms: 0.0,
                    muted: false,
                    locked: false,
                    bpm: String::new(),
                    beats: String::new(),
                    key: String::new(),
                });
            },
            |v| v.props.is_some(),
        ),
        ("Clip / Group Color", |v| v.clip_color = Some(ClipColorForm { clips: Vec::new(), rgb: [1, 2, 3] }), |v| v.clip_color.is_some()),
        (
            "Rename Clip",
            |v| v.inline_rename = Some(InlineRenameForm { clip: ClipId::default(), name: "X".into(), focus: true }),
            |v| v.inline_rename.is_some(),
        ),
        ("Clip Gain", |v| v.inline_gain = Some(InlineGainForm { clips: Vec::new(), gain_db: 0.0, checkpointed: false }), |v| v.inline_gain.is_some()),
        (
            "Match Clip Loudness",
            |v| v.match_loudness = Some(MatchLoudnessForm { clips: Vec::new(), target_lufs: -16.0 }),
            |v| v.match_loudness.is_some(),
        ),
        (
            "Insert Silence",
            |v| v.silence_insert = Some(SilenceInsertForm { track: TrackId::default(), at_secs: 0.0, duration_secs: 1.0 }),
            |v| v.silence_insert.is_some(),
        ),
        (
            "Stretch Properties",
            |v| v.stretch_props = Some(StretchPropsForm { clip: ClipId::default(), ratio_pct: 100.0, base_secs: 1.0 }),
            |v| v.stretch_props.is_some(),
        ),
        (
            "Session Properties",
            |v| v.session_props = Some(SessionPropsForm { name: "S".into(), tempo: 120.0, beats: 4, beat_unit: 4 }),
            |v| v.session_props.is_some(),
        ),
        ("Add Tracks", |v| v.add_tracks = Some(AddTracksForm { count: 1, format: ChannelFormat::Stereo, bus: false }), |v| v.add_tracks.is_some()),
    ];
    let mut left = Vec::new();
    for (title, open, up) in cases {
        for by_box in [false, true] {
            let (ctx, mut view) = (Context::default(), MtView::default());
            open(&mut view);
            settle(&mut view, &ctx);
            assert!(up(&view), "{title} is up");
            // It opened in the middle (design audit dialogs-17).
            let rect = ctx.memory(|m| m.area_rect(Id::new(Some(title)))).unwrap_or_else(|| panic!("{title}"));
            assert!((rect.center() - pos2(640.0, 400.0)).length() < 2.0, "{title}: {rect:?}");
            let events = if by_box {
                let pos = pos2(rect.right() - 16.0, rect.top() + 16.0);
                let press = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
                frame(&mut view, &ctx, vec![Event::PointerMoved(pos)]);
                frame(&mut view, &ctx, vec![press(true)]);
                vec![press(false)]
            } else {
                vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]
            };
            frame(&mut view, &ctx, events);
            settle(&mut view, &ctx);
            if up(&view) {
                left.push((title, if by_box { "close box" } else { "Esc" }));
            }
        }
    }
    assert!(left.is_empty(), "still up: {left:?}");
}
