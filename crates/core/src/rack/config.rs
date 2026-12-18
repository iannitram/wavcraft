use crate::effects;

/// Slots a new rack starts with.
pub const DEFAULT_SLOTS: usize = 10;
/// Range of the input and output gain, dB.
pub const GAIN_DB: (f64, f64) = (-60.0, 24.0);

/// One slot: an effect (by [`effects::Effect::id`]) with its settings, and its power switch.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotConfig {
    /// `None` for an empty slot.
    pub effect: Option<String>,
    pub params: Vec<f64>,
    /// Power: off means bypassed (costs nothing).
    pub enabled: bool,
}

impl SlotConfig {
    pub fn empty() -> SlotConfig {
        SlotConfig { effect: None, params: Vec::new(), enabled: false }
    }
}

/// The whole rack's settings.
#[derive(Debug, Clone, PartialEq)]
pub struct RackConfig {
    /// Master power: off bypasses the whole rack.
    pub power: bool,
    pub input_db: f64,
    pub output_db: f64,
    /// Share of the processed signal in the output, 0 to 100 (100 is fully wet).
    pub mix_pct: f64,
    pub slots: Vec<SlotConfig>,
}

impl Default for RackConfig {
    fn default() -> RackConfig {
        RackConfig::new()
    }
}

impl RackConfig {
    /// A rack of [`DEFAULT_SLOTS`] empty slots, power on, unity gains, fully wet.
    pub fn new() -> RackConfig {
        RackConfig { power: true, input_db: 0.0, output_db: 0.0, mix_pct: 100.0, slots: vec![SlotConfig::empty(); DEFAULT_SLOTS] }
    }

    /// Put `effect` (an id) with `params` (`None`: its defaults) in `slot`, powered on.
    pub fn set_slot(&mut self, slot: usize, effect: &str, params: Option<Vec<f64>>) -> Result<(), String> {
        let n = self.slots.len();
        let s = self.slots.get_mut(slot).ok_or_else(|| format!("slot {} does not exist (the rack has {n})", slot + 1))?;
        if crate::vst3::is_vst3(effect) {
            // A hosted plugin (f128): found by the last scan; no settings of its own yet.
            let f = crate::vst3::resolve(effect)?;
            *s = SlotConfig { effect: Some(format!("{}{}", crate::vst3::PREFIX, f.name)), params: Vec::new(), enabled: true };
            return Ok(());
        }
        let Some(e) = effects::find(effect) else { return Err(format!("no effect named {effect:?}")) };
        let params = params.unwrap_or_else(|| effects::Params::defaults(e));
        effects::validate(e, &params)?;
        *s = SlotConfig { effect: Some(e.id().to_string()), params, enabled: true };
        Ok(())
    }

    /// Empty `slot`.
    pub fn clear_slot(&mut self, slot: usize) -> Result<(), String> {
        let n = self.slots.len();
        *self.slots.get_mut(slot).ok_or_else(|| format!("slot {} does not exist (the rack has {n})", slot + 1))? = SlotConfig::empty();
        Ok(())
    }

    /// Switch `slot` on or off.
    pub fn set_slot_power(&mut self, slot: usize, on: bool) -> Result<(), String> {
        let n = self.slots.len();
        self.slots.get_mut(slot).ok_or_else(|| format!("slot {} does not exist (the rack has {n})", slot + 1))?.enabled = on;
        Ok(())
    }

    pub fn set_input_db(&mut self, db: f64) -> Result<(), String> {
        check_gain("input gain", db)?;
        self.input_db = db;
        Ok(())
    }

    pub fn set_output_db(&mut self, db: f64) -> Result<(), String> {
        check_gain("output gain", db)?;
        self.output_db = db;
        Ok(())
    }

    pub fn set_mix(&mut self, pct: f64) -> Result<(), String> {
        if !pct.is_finite() || !(0.0..=100.0).contains(&pct) {
            return Err(format!("Mix {pct} is not 0 to 100 %"));
        }
        self.mix_pct = pct;
        Ok(())
    }

    /// Reset to bypass, as after Apply: master power and every slot's power off. The slots keep
    /// their effects and settings.
    pub fn bypass(&mut self) {
        self.power = false;
        for s in &mut self.slots {
            s.enabled = false;
        }
    }

    /// The powered slots that hold an effect.
    pub fn active_slots(&self) -> impl Iterator<Item = &SlotConfig> {
        self.slots.iter().filter(|s| s.enabled && s.effect.is_some())
    }

    /// Whether running this rack would change the signal at all.
    pub fn is_active(&self) -> bool {
        self.power && (self.active_slots().next().is_some() || self.input_db != 0.0 || self.output_db != 0.0)
    }

    /// One line for the control channel.
    pub fn describe(&self) -> String {
        let slots: Vec<String> = self
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| match &s.effect {
                None => format!("{}:-", i + 1),
                Some(id) => {
                    let named =
                        effects::find(id).map(|e| e.parameters().iter().zip(&s.params).map(|(p, v)| format!(" {}={v}", p.id)).collect::<String>());
                    format!("{}:{id}:{}{}", i + 1, if s.enabled { "on" } else { "off" }, named.unwrap_or_default())
                }
            })
            .collect();
        format!(
            "power={} in={} out={} mix={} slots={}",
            if self.power { "on" } else { "off" },
            self.input_db,
            self.output_db,
            self.mix_pct,
            slots.join("; ")
        )
    }
}

fn check_gain(what: &str, db: f64) -> Result<(), String> {
    if db.is_finite() && db >= GAIN_DB.0 && db <= GAIN_DB.1 { Ok(()) } else { Err(format!("{what} {db} is not {} to {} dB", GAIN_DB.0, GAIN_DB.1)) }
}
