use crate::view::Viewport;

use super::Shuttle;

/// What the transport is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Stopped,
    Playing,
    Paused,
}

impl Mode {
    /// The name `STATE` reports.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Stopped => "stopped",
            Mode::Playing => "playing",
            Mode::Paused => "paused",
        }
    }
}

/// How the view follows the playhead during playback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Follow {
    /// The view jumps a page when the playhead leaves it (the default).
    #[default]
    Page,
    /// The playhead stays in the middle of the view.
    Center,
}

impl Follow {
    pub fn name(self) -> &'static str {
        match self {
            Follow::Page => "page",
            Follow::Center => "center",
        }
    }
}

/// Move `view` so the playhead is followed (the caller skips this when auto-scroll is off).
pub fn follow_view(mode: Follow, view: &mut Viewport, playhead: f64, width_px: f32, total_frames: usize) {
    let span = view.frames_per_px * f64::from(width_px);
    match mode {
        Follow::Page => {
            if playhead < view.start || playhead >= view.end(width_px) {
                // The playhead lands a twentieth in from the left of the new page.
                view.start = playhead - span * 0.05;
            }
        }
        Follow::Center => view.start = playhead - span * 0.5,
    }
    view.clamp(width_px, total_frames);
}

/// The transport's mode and options (what the Transport panel shows).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transport {
    pub mode: Mode,
    pub looping: bool,
    pub skip_selection: bool,
    /// On stop the cursor goes back to where play started (Audition's default; Shift+X).
    pub return_on_stop: bool,
    pub follow: Follow,
    /// Auto-scroll during playback; a manual scroll turns it off.
    pub auto_scroll: bool,
    /// Where the current or last play started.
    pub play_start: usize,
    /// Play a selection with its pre-roll and post-roll.
    pub roll: bool,
    /// The JKL shuttle.
    pub shuttle: Shuttle,
}

impl Default for Transport {
    fn default() -> Transport {
        Transport {
            mode: Mode::Stopped,
            looping: false,
            skip_selection: false,
            return_on_stop: true,
            follow: Follow::Page,
            auto_scroll: true,
            play_start: 0,
            roll: false,
            shuttle: Shuttle::default(),
        }
    }
}

impl Transport {
    /// Where the cursor goes when playback stops at `stopped_at` after starting at `play_start`.
    pub fn cursor_after_stop(&self, stopped_at: usize) -> usize {
        if self.return_on_stop { self.play_start } else { stopped_at }
    }
}
