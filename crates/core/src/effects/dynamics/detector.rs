//! Level conversion, peak-following detector and AutoGate state for [`super::Dynamics`].

/// How far a closed AutoGate turns the audio down, dB.
const GATE_CLOSED_DB: f64 = -96.0;

/// The level floor, in dB, for silence.
const FLOOR_DB: f64 = -140.0;

/// The detector's view of a sample: a NaN or infinite sample counts as full scale, so the
/// detector state always stays finite.
pub(super) fn level_db(x: f32) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    (20.0 * (x.abs() as f64).max(1e-12).log10()).max(FLOOR_DB)
}

#[derive(Clone, Copy, Default)]
pub(super) struct Detector {
    started: bool,
    /// The release-smoothed peak, dB.
    held: f64,
    /// That, smoothed again for the attack, dB.
    level: f64,
}

impl Detector {
    pub(super) fn follow(&mut self, x_db: f64, attack: f64, release: f64) -> f64 {
        if !self.started {
            self.started = true;
            self.held = x_db;
            self.level = x_db;
        }
        self.held = x_db.max(release * self.held + (1.0 - release) * x_db);
        self.level = attack * self.level + (1.0 - attack) * self.held;
        self.level
    }
}

/// The AutoGate's state for one detector: its gain in dB and the hold left, in frames.
#[derive(Clone, Copy, Default)]
pub(super) struct Gate {
    gain_db: f64,
    hold_left: usize,
}

impl Gate {
    pub(super) fn step(&mut self, level: f64, threshold_db: f64, hold: usize, attack: f64, release: f64) -> f64 {
        let open = if level >= threshold_db {
            self.hold_left = hold;
            true
        } else if self.hold_left > 0 {
            self.hold_left -= 1;
            true
        } else {
            false
        };
        let (want, coef) = if open { (0.0, attack) } else { (GATE_CLOSED_DB, release) };
        self.gain_db += coef * (want - self.gain_db);
        self.gain_db
    }
}
