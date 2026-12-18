//! Per-play cursor, transport plan and loop-wrap calculations.

use wavcraft_core::transport::Plan;

#[derive(Copy, Clone)]
pub(in crate::player) struct Playback {
    /// Bumped by every play/stop; a render pass started under an older value must not write back.
    pub(in crate::player) generation: u64,
    /// Play position, counted in frames of play order from `from` (equal to the file frame while
    /// nothing loops, skips or runs backward; see [`Playback::file_position`]).
    pub(in crate::player) pos: f64,
    /// Where playback finishes in the same count (clamped to the document by the read-ahead
    /// thread; infinite in a loop).
    pub(in crate::player) end: f64,
    pub(in crate::player) playing: bool,
    /// The part of the file being played and the file frame the play began at.
    pub(in crate::player) plan: Plan,
    pub(in crate::player) from: f64,
    /// Playing backward.
    pub(in crate::player) rev: bool,
    /// The speed (> 0; the direction is `rev`).
    pub(in crate::player) speed: f64,
    /// A scrub grain: its ends are faded.
    pub(in crate::player) grain: bool,
    /// Count-in frames (file frames) still to play before the audio starts (C201); the playhead
    /// waits at `from` meanwhile.
    pub(in crate::player) lead: f64,
    /// The click grid's beat 0, in play-order frames: `from - lead` with a count-in, else 0.
    pub(in crate::player) origin: f64,
}

impl Default for Playback {
    fn default() -> Playback {
        Playback {
            generation: 0,
            pos: 0.0,
            end: 0.0,
            playing: false,
            plan: Plan::new(0.0, 0.0),
            from: 0.0,
            rev: false,
            speed: 1.0,
            grain: false,
            lead: 0.0,
            origin: 0.0,
        }
    }
}

impl Playback {
    /// The file frame the play is at (where it finished, once it has).
    pub(in crate::player) fn file_position(&self) -> f64 {
        let mut wraps = 0;
        self.plan.position_after(self.from, (self.pos - self.from).max(0.0), self.rev, &mut wraps).unwrap_or(if self.rev {
            self.plan.start
        } else {
            self.plan.end
        })
    }

    /// How many times a loop has gone round since the play began.
    pub(in crate::player) fn wraps(&self) -> u32 {
        let mut wraps = 0;
        let _ = self.plan.position_after(self.from, (self.pos - self.from).max(0.0), self.rev, &mut wraps);
        wraps
    }
}
