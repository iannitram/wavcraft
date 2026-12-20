use crate::chanmap::ChannelMap;
use crate::settings::Settings;

/// The audio hardware part of the settings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hardware {
    pub audio_host: Option<String>,
    pub output_device: Option<String>,
    pub input_device: Option<String>,
    pub buffer_frames: Option<u32>,
    pub output_map: ChannelMap,
    pub input_map: ChannelMap,
}

impl Hardware {
    /// The hardware settings now in `s`.
    pub fn of(s: &Settings) -> Hardware {
        Hardware {
            audio_host: s.audio_host.clone(),
            output_device: s.output_device.clone(),
            input_device: s.input_device.clone(),
            buffer_frames: s.buffer_frames,
            output_map: s.output_map.clone(),
            input_map: s.input_map.clone(),
        }
    }

    /// Put these into `s`.
    pub fn apply(&self, s: &mut Settings) {
        s.audio_host = self.audio_host.clone();
        s.output_device = self.output_device.clone();
        s.input_device = self.input_device.clone();
        s.buffer_frames = self.buffer_frames;
        s.output_map = self.output_map.clone();
        s.input_map = self.input_map.clone();
    }

    /// Drop a device that the setup does not offer (the system default is used instead).
    pub fn with_fallback(mut self, outputs: &[String], inputs: &[String]) -> (Hardware, bool) {
        let mut fell_back = false;
        if self.output_device.as_ref().is_some_and(|d| !outputs.contains(d)) {
            self.output_device = None;
            fell_back = true;
        }
        if self.input_device.as_ref().is_some_and(|d| !inputs.contains(d)) {
            self.input_device = None;
            fell_back = true;
        }
        (self, fell_back)
    }
}

/// The key of a device setup: the sorted, de-duplicated device names (outputs and inputs), as a
/// short hex hash (FNV-1a 64), so the order the system lists them in does not matter.
pub fn setup_key(outputs: &[String], inputs: &[String]) -> String {
    let mut names: Vec<&str> = outputs.iter().chain(inputs.iter()).map(String::as_str).collect();
    names.sort_unstable();
    names.dedup();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for n in names {
        for b in n.bytes().chain(std::iter::once(0)) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// A readable label for a setup (for the file and `AUDIOPROFILE list`).
pub fn setup_label(outputs: &[String], inputs: &[String]) -> String {
    let mut names: Vec<String> = outputs.iter().chain(inputs.iter()).map(|n| n.replace(['\n', '\r', '|'], " ")).collect();
    names.sort();
    names.dedup();
    names.join(" | ")
}
