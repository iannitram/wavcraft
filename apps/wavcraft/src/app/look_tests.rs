//! Tests for applying theme look and palette updates.

use super::*;

/// `apply_look` takes `dark` from `show_theme_set`, which is what makes `theme::pal()` return the
/// set the preference names. Without its `theme::set_dark` call every panel keeps painting the
/// set it painted before: this test fails on the first switch to light, and on the switch back.
#[test]
fn the_theme_preference_picks_the_set_every_panel_paints_with() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ctx = egui::Context::default();
    theme::set_green_accent(false);
    theme::set_dark(true);

    assert_eq!(show_theme_set(settings::Theme::Light, &ctx), theme::ThemeSet::Light);
    assert_eq!(theme::pal(), &theme::LIGHT);
    assert_eq!(show_theme_set(settings::Theme::Dark, &ctx), theme::ThemeSet::Dark);
    assert_eq!(theme::pal(), &theme::DARK);
    assert_eq!(show_theme_set(settings::Theme::Charcoal, &ctx), theme::ThemeSet::Charcoal);
    assert_eq!(theme::pal(), &theme::CHARCOAL);
    assert_eq!(show_theme_set(settings::Theme::Classic, &ctx), theme::ThemeSet::Classic);
    assert_eq!(theme::pal(), &theme::CLASSIC);

    // "System" follows the operating system, and is dark when the system doesn't say.
    assert_eq!(show_theme_set(settings::Theme::System, &ctx), theme::ThemeSet::Dark);
    assert_eq!(theme::pal(), &theme::DARK);
    let mut output = ctx.run_ui(egui::RawInput { system_theme: Some(egui::Theme::Light), ..Default::default() }, |_| {});
    output.textures_delta.clear();
    assert_eq!(show_theme_set(settings::Theme::System, &ctx), theme::ThemeSet::Light);
    assert_eq!(theme::pal(), &theme::LIGHT);

    theme::set_dark(true);
}

#[test]
fn workbench_layout_renders_waveform_and_multitrack_without_right_dock() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("wavcraft-workbench-layout-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(dir.join("sessions")), false);
    app.settings_path = None;
    app.recent_path = None;
    app.settings.theme = settings::Theme::Charcoal;
    app.settings.layout_style = settings::LayoutStyle::Workbench;
    app.settings.ui_accent = settings::UiAccent::Blue;
    app.mtv.show = false;
    let ctx = app.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 720.0));

    // Empty Waveform frame in Workbench layout (shows empty-state workspace, no right dock).
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
    });
    out.textures_delta.clear();
    assert!(app.zone_rects.is_empty(), "Workbench layout uses two-pane left column and no 3-zone right dock");

    // Multitrack startup view helper opens directly into a 6-track session when no file is open.
    app.settings.startup_view = settings::StartupView::Multitrack;
    app.apply_startup_view();
    if v1::offered(Feature::Multitrack) {
        assert!(app.mtv.show);
        assert_eq!(app.mtv.mt.as_ref().map(|m| m.track_count()), Some(6));
    }

    // Multitrack frame with 6 tracks in Charcoal Blue layout.
    app.mtv.ensure_session();
    app.mtv.show = true;
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
    });
    out.textures_delta.clear();
    assert_eq!(app.mtv.mt.as_ref().map(|m| m.track_count()), Some(6));
    assert_eq!(theme::pal(), &theme::CHARCOAL);

    // Switch UI accent to Green and verify CHARCOAL_GREEN palette is active.
    app.settings.ui_accent = settings::UiAccent::Green;
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        <WaveApp as eframe::App>::ui(&mut app, ui, &mut frame);
    });
    out.textures_delta.clear();
    assert_eq!(theme::pal(), &theme::CHARCOAL_GREEN);

    theme::set_green_accent(false);
    theme::set_dark(true);
    let _ = std::fs::remove_dir_all(&dir);
}
