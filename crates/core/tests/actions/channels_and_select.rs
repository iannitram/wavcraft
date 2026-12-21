//! Selection actions, drag-derived channel masks, multichannel toggling (>64 ch), and layouts.

use wavcraft_core::actions::{ActionId, Editor, action, by_name};

use super::{TempDir, editor, now, stereo};

#[test]
fn f42_select_actions_and_their_control_names() {
    let t = TempDir::new("f42select");
    let mut e = editor(&t.0, &stereo(1000));
    let sel = |e: &mut Editor, id, from| e.run(id, from).unwrap().selection;
    assert_eq!(sel(&mut e, by_name("select.all").unwrap().id, 10..20), 0..1000);
    assert_eq!(sel(&mut e, by_name("select.none").unwrap().id, 10..20), 10..10);
    assert_eq!(sel(&mut e, by_name("select.toStart").unwrap().id, 400..900), 0..400);
    assert_eq!(sel(&mut e, by_name("select.toEnd").unwrap().id, 400..900), 900..1000);
    assert!(!e.enabled(ActionId::SelectToStart, &(0..0)), "nothing before the start");
    assert!(!e.enabled(ActionId::SelectToEnd, &(1000..1000)), "nothing after the end");
    // Select Current View is the window's; the editor leaves the selection alone.
    assert_eq!(action(ActionId::SelectCurrentView).kind, wavcraft_core::actions::Kind::Window);
    assert_eq!(sel(&mut e, ActionId::SelectCurrentView, 5..9), 5..9);
    assert_eq!(e.history.steps().len(), 1, "selecting records no step");
}

#[test]
fn f42_a_channel_mask_from_a_drag_limits_edits_and_both_channels_undoes_it() {
    use wavcraft_core::ChannelMask;
    use wavcraft_core::view::channels_for_drag;
    let t = TempDir::new("f42dragmask");
    let data = stereo(1000);
    let mut e = editor(&t.0, &data);
    // A drag in the bottom strip selects the right channel only; the app hands that to the editor.
    e.channels = channels_for_drag(0.9, 2, true);
    assert_eq!(e.channels, ChannelMask::only(1));
    e.run(ActionId::Silence, 100..200).unwrap();
    let c = now(&e);
    assert_eq!(c[0], data[0], "left untouched");
    assert!(c[1][100..200].iter().all(|x| *x == 0.0));
    // Enable Channels > Both, then the same edit hits the left too.
    assert_eq!(e.label(ActionId::BothChannels), "Both Channels");
    e.run(ActionId::BothChannels, 100..200).unwrap();
    assert_eq!(e.channels, ChannelMask::ALL);
    e.run(ActionId::Silence, 300..400).unwrap();
    let c = now(&e);
    assert!(c[0][300..400].iter().all(|x| *x == 0.0) && c[1][300..400].iter().all(|x| *x == 0.0));
    // A top-strip drag: left only, and Delete silences in place.
    e.channels = channels_for_drag(0.1, 2, true);
    e.run(ActionId::Delete, 500..600).unwrap();
    assert_eq!(now(&e)[0].len(), 1000);
}

#[test]
fn f68_toggling_a_channel_enables_and_disables_it_for_edits() {
    let dir = TempDir::new("f68-toggle");
    let mut e = editor(&dir.0, &[vec![1.0; 1000], vec![2.0; 1000], vec![3.0; 1000]]);
    assert_eq!(e.channels.active(3), [0, 1, 2], "all on to start with");
    e.run(ActionId::ToggleChannel(1), 0..0).unwrap();
    assert_eq!(e.channels.active(3), [0, 2]);
    // Silence now acts on channels 0 and 2 only.
    e.run(ActionId::Silence, 100..200).unwrap();
    let c = now(&e);
    assert_eq!((c[0][150], c[1][150], c[2][150]), (0.0, 2.0, 0.0));
    e.run(ActionId::ToggleChannel(1), 0..0).unwrap();
    assert_eq!(e.channels.active(3), [0, 1, 2]);
    assert_eq!(e.channels, wavcraft_core::ChannelMask::ALL, "all on is the plain 'every channel' mask again");
}

#[test]
fn f68_switching_one_channel_off_keeps_the_others_past_sixty_four_selected() {
    let dir = TempDir::new("f68-65");
    let data: Vec<Vec<f32>> = (0..65).map(|_| vec![1.0; 1000]).collect();
    let mut e = editor(&dir.0, &data);
    assert_eq!(e.channels, wavcraft_core::ChannelMask::ALL, "all on to start with");
    e.run(ActionId::ToggleChannel(0), 0..0).unwrap();
    assert_eq!(e.channels.active(65), (1..65).collect::<Vec<_>>(), "channel 1 off, the other 64 still on");
    assert!(e.channels.contains(64), "channel 65 (index 64) stays selected");
    assert!(!e.channels.contains(0));
    e.run(ActionId::ToggleChannel(0), 0..0).unwrap();
    assert_eq!(e.channels, wavcraft_core::ChannelMask::ALL, "all on is the plain 'every channel' mask again");
}

#[test]
fn f68_the_last_enabled_channel_cannot_be_turned_off_and_a_missing_channel_is_refused() {
    let dir = TempDir::new("f68-last");
    let mut e = editor(&dir.0, &stereo(100));
    e.run(ActionId::ToggleChannel(0), 0..0).unwrap();
    let out = e.run(ActionId::ToggleChannel(1), 0..0).unwrap();
    assert_eq!(out.message.as_deref(), Some("At least one channel stays enabled"));
    assert_eq!(e.channels.active(2), [1]);
    assert!(!e.enabled(ActionId::ToggleChannel(2), &(0..0)), "a channel the file does not have cannot be toggled");
}

#[test]
fn f68_the_layout_actions_are_in_the_table_and_run_without_changing_the_document() {
    let dir = TempDir::new("f68-actions");
    let mut e = editor(&dir.0, &stereo(100));
    for name in ["view.channels.layered", "view.channels.stacked"] {
        let a = by_name(name).unwrap();
        assert!(e.enabled(a.id, &(0..0)));
        let out = e.run(a.id, 10..20).unwrap();
        assert!(!out.doc_changed);
    }
}
