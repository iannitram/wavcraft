//! Steps of the Podcast face, in user order.

/// One step of the Podcast face, in the order the user goes through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Record,
    Clean,
    Check,
    Publish,
}

impl Step {
    /// The four steps, in order.
    pub const ALL: [Step; 4] = [Step::Record, Step::Clean, Step::Check, Step::Publish];

    /// The step's name as shown to the user.
    pub fn label(self) -> &'static str {
        match self {
            Step::Record => "Record",
            Step::Clean => "Clean",
            Step::Check => "Check",
            Step::Publish => "Publish",
        }
    }

    /// The step's name as the control channel's `STEP` verb and `STATE`'s `step=` spell it.
    pub fn name(self) -> &'static str {
        match self {
            Step::Record => "record",
            Step::Clean => "clean",
            Step::Check => "check",
            Step::Publish => "publish",
        }
    }

    /// The step the name stands for (`None` for anything else).
    pub fn from_name(name: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|step| step.name() == name)
    }
}
