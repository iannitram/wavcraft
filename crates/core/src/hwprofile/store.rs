use super::hardware::{Hardware, setup_key, setup_label};

/// One stored setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub key: String,
    pub label: String,
    pub hw: Hardware,
}

/// What [`ProfileStore::activate`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The setup was already the active one: nothing changed.
    Unchanged,
    /// No profile was stored yet at all: the current settings became this setup's profile.
    Adopted,
    /// A stored profile was restored.
    Restored,
    /// A stored profile was restored but a device it names is not on offer: system default used.
    RestoredWithFallback,
    /// A setup not seen before (others exist): it starts from the system defaults.
    NewSetup,
}

/// All stored setups, and which one is active.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileStore {
    pub profiles: Vec<Profile>,
    pub active: Option<String>,
}

impl ProfileStore {
    /// Remember `hw` as the settings of the active setup (call after a hardware preference changes).
    pub fn remember(&mut self, hw: &Hardware) {
        if let Some(key) = self.active.clone()
            && let Some(p) = self.profiles.iter_mut().find(|p| p.key == key)
        {
            p.hw = hw.clone();
        }
    }

    /// The device setup is now `outputs`/`inputs`; `current` is what the settings hold. Saves
    /// `current` into the setup being left, then returns the hardware settings to use now.
    pub fn activate(&mut self, outputs: &[String], inputs: &[String], current: &Hardware) -> (Outcome, Hardware) {
        let key = setup_key(outputs, inputs);
        if self.active.as_deref() == Some(&key) {
            return (Outcome::Unchanged, current.clone());
        }
        self.remember(current);
        let had_any = !self.profiles.is_empty();
        self.active = Some(key.clone());
        match self.profiles.iter().find(|p| p.key == key) {
            Some(p) => {
                let (hw, fell) = p.hw.clone().with_fallback(outputs, inputs);
                (if fell { Outcome::RestoredWithFallback } else { Outcome::Restored }, hw)
            }
            None => {
                let (outcome, hw) = if had_any { (Outcome::NewSetup, Hardware::default()) } else { (Outcome::Adopted, current.clone()) };
                self.profiles.push(Profile { key, label: setup_label(outputs, inputs), hw: hw.clone() });
                (outcome, hw)
            }
        }
    }
}
