//! Monitoring frame counters and control-channel `STATE` field formatting.

use super::Mon;

/// What monitoring did during a take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::recording) struct MonStats {
    pub(in crate::recording) on: bool,
    pub(in crate::recording) played: u64,
    pub(in crate::recording) overflow: u64,
    pub(in crate::recording) underrun: u64,
}

impl MonStats {
    pub(in crate::recording) fn of(m: &Mon) -> MonStats {
        MonStats { on: m.audible, played: m.ring.played_frames(), overflow: m.ring.overflow_frames(), underrun: m.ring.underrun_frames() }
    }

    pub(in crate::recording) fn fields(&self) -> String {
        format!(" mon={} mon_played={} mon_overflow={} mon_underrun={}", u8::from(self.on), self.played, self.overflow, self.underrun)
    }
}
