//! Domain accessors and computed helpers on [`Settings`].

use std::path::Path;
use std::time::Duration;

use super::super::super::cli_kv;
use super::super::choices::{Theme, WaveColour};
use super::Settings;

impl Settings {
    /// The block cache budget in bytes: the setting, else the default.
    pub fn cache_bytes(&self) -> u64 {
        self.cache_mb.map_or_else(crate::store::default_cache_bytes, |mb| mb << 20)
    }

    /// The crossfade lengths as durations: `(cut_join, edge)`.
    pub fn crossfades(&self) -> (Duration, Duration) {
        (Duration::from_millis(u64::from(self.cut_join_ms)), Duration::from_millis(u64::from(self.edge_ms)))
    }

    /// The tempo kept for the document at `path` (the default, 120 bpm in 4/4, when none).
    pub fn tempo_for(&self, path: &Path) -> crate::tempo::Tempo {
        self.tempos.get(path.to_string_lossy().as_ref()).copied().unwrap_or_default()
    }

    /// Keep `tempo` for the document at `path`.
    pub fn set_tempo_for(&mut self, path: &Path, tempo: crate::tempo::Tempo) {
        self.tempos.insert(path.to_string_lossy().into_owned(), tempo);
    }

    /// The JKL playback speeds, ascending (1 to 8 of them).
    pub fn jkl_speed_steps(&self) -> &[f32] {
        &self.jkl_steps
    }

    /// Pre-roll: play this long before the cursor when previewing an edit point.
    pub fn preroll(&self) -> Duration {
        Duration::from_secs_f32(self.preroll_s)
    }

    /// Post-roll: play this long after the selection's end when previewing.
    pub fn postroll(&self) -> Duration {
        Duration::from_secs_f32(self.postroll_s)
    }

    /// The spectral display's FFT length, window function and lowest level (dBFS) from the
    /// preferences, put into `params`.
    pub fn apply_to_spectrogram(&self, params: &mut crate::SpectrogramParams) {
        params.fft_size = self.spec_resolution as usize;
        params.window = self.spec_window;
        params.floor_db = -(self.spec_db_range as f32);
        params.ceil_db = 0.0;
    }

    /// Default loudness target in LUFS (-16 unless changed).
    pub fn loudness_target(&self) -> f32 {
        self.loudness_target_lufs
    }

    /// Default true-peak ceiling in dBTP (-1 unless changed).
    pub fn true_peak_ceiling(&self) -> f32 {
        self.true_peak_ceiling_dbtp
    }

    /// The waveform colour as red, green, blue. Under `Classic` or `Charcoal` with the default
    /// `Green` wave choice, returns that theme's characteristic phosphor/emerald green.
    pub fn waveform_rgb(&self) -> [u8; 3] {
        match (self.theme, self.waveform_colour) {
            (Theme::Classic, WaveColour::Green) => [0, 240, 72],
            (Theme::Charcoal, WaveColour::Green) => [56, 224, 144],
            (_, c) => c.rgb(),
        }
    }

    /// The name for marker number `n` from the pattern (`{n}` replaced; a pattern without it
    /// gets the number appended).
    pub fn marker_name(&self, n: u32) -> String {
        cli_kv::marker_name(&self.marker_name_pattern, n)
    }
}
