//! M4.3 tests: `WaveApp::apply_look` wires `large_controls` to `theme::set_large` and egui's
//! `spacing.interact_size`.
//!
//! Hook-up, in apps/wavcraft/src/app.rs: `#[cfg(test)] #[path = "m4_large_tests.rs"] mod m4_large_tests;`

use super::*;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("wavcraft-m4-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a scratch folder");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn a_window(scratch: &Scratch) -> WaveApp {
    let cc = eframe::CreationContext::_new_kittest(egui::Context::default());
    let mut app = WaveApp::new(&cc, None, Some(scratch.0.join("sessions")), false);
    app.settings_path = Some(scratch.0.join("settings.txt"));
    app.recent_path = None;
    app
}

#[test]
fn large_controls_set_the_interact_size() {
    let _guard = theme::SET_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let scratch = Scratch::new("interact");
    let mut app = a_window(&scratch);
    let ctx = app.ctx.clone();

    let on = app.control_request("PREF set large_controls true", &ctx);
    assert!(on.starts_with("OK"), "PREF set true failed: {on}");
    app.apply_look(&ctx);
    let big = ctx.style_of(ctx.theme()).spacing.interact_size;
    assert_eq!(big.y, 44.0, "large controls must set interact_size.y to 44.0: {big:?}");
    assert!(big.x >= 44.0, "large controls must set interact_size.x >= 44.0: {big:?}");
    assert_eq!(theme::metrics().handle_grab, 22.0);

    let off = app.control_request("PREF set large_controls false", &ctx);
    assert!(off.starts_with("OK"), "PREF set false failed: {off}");
    app.apply_look(&ctx);
    let normal = ctx.style_of(ctx.theme()).spacing.interact_size;
    assert_eq!(normal.y, 18.0, "default controls must restore interact_size.y to 18.0: {normal:?}");
    assert_eq!(theme::metrics().handle_grab, 6.0);
    theme::set_large(false);
}
