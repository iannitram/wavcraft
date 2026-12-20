//! The window keeper: restores the saved window rectangle at start, clamps it onto a connected
//! monitor, and saves it again as the window moves.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::dpi::sane_scale;
use super::rect::{PxRect, clamp_to_monitors};

/// How the start-up placement came out, for `STATE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Startup {
    /// Not decided yet (no frame has run).
    Pending,
    /// Nothing was saved and the window opened on a monitor.
    Fresh,
    /// The saved rectangle was on a monitor and was used as it was.
    Restored,
    /// The saved (or opening) rectangle was off every monitor and was moved onto the primary one.
    Clamped,
}

impl Startup {
    pub fn name(self) -> &'static str {
        match self {
            Startup::Pending => "pending",
            Startup::Fresh => "fresh",
            Startup::Restored => "restored",
            Startup::Clamped => "clamped",
        }
    }
}

/// What the window looks like to the operating system, in physical pixels.
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowInfo {
    /// Outer position with the inner size (the rectangle that is saved and restored).
    pub rect: Option<PxRect>,
    pub primary: Option<PxRect>,
    pub monitors: usize,
}

pub struct WindowKeeper {
    path: Option<PathBuf>,
    saved: Option<PxRect>,
    pub startup: Startup,
    started_at: Option<Instant>,
    /// What start-up asked the window to become; writes wait until it gets there (or a while).
    target: Option<PxRect>,
    last_written: Option<PxRect>,
    last_write_at: Option<Instant>,
    warned: bool,
    pub info: WindowInfo,
}

/// Is the window within a few pixels of `want`? (Window managers round and add decorations.)
fn near(a: &PxRect, b: &PxRect) -> bool {
    (a.x - b.x).abs() <= 40 && (a.y - b.y).abs() <= 80 && (a.w - b.w).abs() <= 40 && (a.h - b.h).abs() <= 80
}

impl WindowKeeper {
    /// `<config dir>/wavcraft/window.txt`, next to the settings file.
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("wavcraft").join("window.txt"))
    }

    pub fn new(path: Option<PathBuf>) -> WindowKeeper {
        let saved = path.as_deref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| PxRect::parse(&t));
        WindowKeeper {
            path,
            saved,
            startup: Startup::Pending,
            started_at: None,
            target: None,
            last_written: None,
            last_write_at: None,
            warned: false,
            info: WindowInfo::default(),
        }
    }

    /// Called before every frame. The first call places the window; later calls keep the saved
    /// rectangle current. Does nothing while the window is minimised (its position is not real).
    pub fn tick(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        let Some(window) = frame.winit_window() else { return };
        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            return;
        }
        let rect = match (window.outer_position(), window.inner_size()) {
            (Ok(p), s) if s.width > 0 && s.height > 0 => Some(PxRect::new(p.x, p.y, s.width as i32, s.height as i32)),
            _ => None,
        };
        let monitors: Vec<PxRect> =
            window.available_monitors().map(|m| PxRect::new(m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)).collect();
        let primary_rect =
            window.primary_monitor().map(|m| PxRect::new(m.position().x, m.position().y, m.size().width as i32, m.size().height as i32));
        let primary = primary_rect.and_then(|p| monitors.iter().position(|m| *m == p)).unwrap_or(0);
        self.info = WindowInfo { rect, primary: monitors.get(primary).copied(), monitors: monitors.len() };

        if self.startup == Startup::Pending {
            self.started_at = Some(Instant::now());
            let want = self.saved.or(rect);
            let Some(want) = want else { return };
            let target = clamp_to_monitors(want, &monitors, primary);
            self.startup = match (self.saved.is_some(), target != want) {
                (_, true) => Startup::Clamped,
                (true, false) => Startup::Restored,
                (false, false) => Startup::Fresh,
            };
            log::info!(target: "wavcraft", "window start-up: {} (saved {:?}, monitors {}, scale {})", self.startup.name(), self.saved, monitors.len(), ctx.pixels_per_point());
            if self.startup != Startup::Fresh && rect != Some(target) {
                // Points = physical pixels / pixels_per_point (egui-winit multiplies back).
                let ppp = sane_scale(ctx.pixels_per_point());
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(target.x as f32 / ppp, target.y as f32 / ppp)));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(target.w as f32 / ppp, target.h as f32 / ppp)));
                self.target = Some(target);
            }
            return;
        }

        // Keep the file current: not before the window has reached where start-up put it (or a
        // few seconds have passed), and at most once a second.
        let Some(now_rect) = rect else { return };
        if let Some(t) = self.target {
            let waited = self.started_at.is_some_and(|s| s.elapsed() > Duration::from_secs(3));
            if !near(&now_rect, &t) && !waited {
                return;
            }
            self.target = None;
        }
        if Some(now_rect) != self.last_written && self.last_write_at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
            self.write(now_rect);
        }
    }

    fn write(&mut self, rect: PxRect) {
        let Some(path) = &self.path else { return };
        let done = path.parent().is_none_or(|d| std::fs::create_dir_all(d).is_ok()) && std::fs::write(path, format!("{}\n", rect.to_text())).is_ok();
        if done {
            self.last_written = Some(rect);
        } else if !self.warned {
            self.warned = true;
            log::warn!(target: "wavcraft", "could not save the window position to {}", path.display());
        }
        self.last_write_at = Some(Instant::now());
    }

    /// On exit: save the rectangle once more.
    pub fn save_now(&mut self) {
        if self.target.is_none()
            && self.startup != Startup::Pending
            && let Some(r) = self.info.rect
            && Some(r) != self.last_written
        {
            self.write(r);
        }
    }
}
