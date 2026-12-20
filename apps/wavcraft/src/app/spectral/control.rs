//! Control-channel handlers for `SPECTRAL …` and `STATUSBAR …` verbs.

use wavcraft_core::freq_axis::{FreqAxis, Scale};
use wavcraft_core::settings::{MAX_SPEC_DB_RANGE, MAX_SPEC_SPLIT_PCT, MIN_SPEC_DB_RANGE, MIN_SPEC_SPLIT_PCT, SPEC_RESOLUTIONS, SpecWindow};
use wavcraft_core::statusbar::StatusField;

use super::super::WaveApp;

impl WaveApp {
    /// `SPECTRAL …` on the control channel.
    pub(in crate::app) fn control_spectral(&mut self, rest: &str) -> String {
        const USAGE: &str = "ERR SPECTRAL [show|hide|toggle | fft <256..8192>|up|down | window <name> | range <40..160> | split <10..90> | view <lo_hz> <hi_hz> [lin|log_partial|log] | scale lin|log_partial|log_full | scroll <hz> | reset]";
        // The frequency band's verbs answer with the band alone.
        if matches!(rest.split_whitespace().next(), Some("view" | "scale" | "scroll" | "reset")) {
            return self.control_freq_band(rest);
        }
        let mut words = rest.split_whitespace();
        let (verb, arg) = (words.next(), words.next());
        match (verb, arg, words.next()) {
            (None, None, _) => {}
            (Some("show"), None, None) => self.set_panel("spectral", true),
            (Some("hide"), None, None) => self.set_panel("spectral", false),
            (Some("toggle"), None, None) => {
                let shown = self.panels.is_shown("spectral");
                self.set_panel("spectral", !shown);
            }
            (Some("fft"), Some("up"), None) => self.step_resolution(1),
            (Some("fft"), Some("down"), None) => self.step_resolution(-1),
            (Some("fft"), Some(n), None) => match n.parse::<u32>() {
                Ok(n) if SPEC_RESOLUTIONS.contains(&n) => {
                    self.settings.spec_resolution = n;
                    self.spectral_changed();
                }
                _ => return format!("ERR fft must be one of {SPEC_RESOLUTIONS:?}"),
            },
            (Some("window"), Some(name), None) => match SpecWindow::from_name(name) {
                Some(w) => {
                    self.settings.spec_window = w;
                    self.spectral_changed();
                }
                None => return format!("ERR window must be one of {:?}", SpecWindow::NAMES),
            },
            (Some("range"), Some(db), None) => match db.parse::<u32>() {
                Ok(db) if (MIN_SPEC_DB_RANGE..=MAX_SPEC_DB_RANGE).contains(&db) => {
                    self.settings.spec_db_range = db;
                    self.spectral_changed();
                }
                _ => return format!("ERR range must be {MIN_SPEC_DB_RANGE}..{MAX_SPEC_DB_RANGE} dB"),
            },
            (Some("split"), Some(pct), None) => match pct.parse::<u32>() {
                Ok(p) if (MIN_SPEC_SPLIT_PCT..=MAX_SPEC_SPLIT_PCT).contains(&p) => {
                    self.settings.spec_split_pct = p;
                    self.spectral_dirty = true;
                }
                _ => return format!("ERR split must be {MIN_SPEC_SPLIT_PCT}..{MAX_SPEC_SPLIT_PCT} (percent of the height the waveform keeps)"),
            },
            _ => return USAGE.to_string(),
        }
        if self.spectral_dirty {
            self.save_spectral_now();
        }
        format!("OK {} {}", self.spectral_state(), self.edit_picture.answer())
    }

    /// `SPECTRAL view <lo_hz> <hi_hz> [lin|log_partial|log]`, `SPECTRAL scale lin|log_partial|log_full`,
    /// `SPECTRAL scroll <hz>` (the band's low edge, as dragging the ruler would move it) and
    /// `SPECTRAL reset` from the control channel.
    fn control_freq_band(&mut self, rest: &str) -> String {
        const USAGE: &str = "ERR SPECTRAL view <lo_hz> <hi_hz> [lin|log_partial|log] | scale lin|log_partial|log_full | scroll <hz> | reset";
        let current = self.freq_axis().scale();
        let mut words = rest.split_whitespace();
        match words.next() {
            Some("view") => {
                let (lo, hi) = (words.next().and_then(|w| w.parse::<f32>().ok()), words.next().and_then(|w| w.parse::<f32>().ok()));
                let scale = match words.next() {
                    None => Some(current),
                    Some(word) => Scale::parse(word),
                };
                match (lo, hi, scale) {
                    (Some(lo), Some(hi), Some(scale)) if lo.is_finite() && hi.is_finite() && lo >= 0.0 && hi > lo => {
                        self.set_freq_axis(FreqAxis { min_hz: lo, max_hz: hi, log: scale != Scale::Linear, partial: scale == Scale::LogPartial });
                        format!("OK {}", self.freq_band_state())
                    }
                    _ => USAGE.to_string(),
                }
            }
            Some("scale") => match words.next().and_then(Scale::parse) {
                Some(scale) => {
                    let axis = self.freq_axis().with_scale_kind(scale, self.rate());
                    self.set_freq_axis(axis);
                    format!("OK {}", self.freq_band_state())
                }
                None => USAGE.to_string(),
            },
            Some("scroll") => match words.next().and_then(|w| w.parse::<f32>().ok()).filter(|hz| hz.is_finite()) {
                Some(hz) => {
                    let axis = self.freq_axis().scroll_to(hz, self.rate());
                    self.set_freq_axis(axis);
                    format!("OK {}", self.freq_band_state())
                }
                None => USAGE.to_string(),
            },
            Some("reset") => {
                self.set_freq_axis(FreqAxis::full_scale(current, self.rate()));
                format!("OK {}", self.freq_band_state())
            }
            _ => USAGE.to_string(),
        }
    }

    /// `STATUSBAR show|hide <field>` and `STATUSBAR list` from the control channel.
    pub(in crate::app) fn control_statusbar(&mut self, rest: &str) -> String {
        let mut words = rest.split_whitespace();
        let (verb, name) = (words.next(), words.next());
        let usage = || {
            let names: Vec<&str> = StatusField::ALL.iter().map(|f| f.key()).collect();
            format!("ERR STATUSBAR show|hide <field> | STATUSBAR list; fields: {}", names.join(" "))
        };
        match (verb, name.map(StatusField::parse)) {
            (Some("list"), _) => format!("OK {}", self.status_state()),
            (Some(v @ ("show" | "hide")), Some(Some(field))) => {
                self.settings.status_fields.set(field, v == "show");
                self.persist_settings();
                format!("OK {}", self.status_state())
            }
            _ => usage(),
        }
    }
}
