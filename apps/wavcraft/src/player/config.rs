//! Playback configuration: channel routing, downmix layout, conversion quality, Effects Rack,
//! and status reporting.

use std::sync::atomic::Ordering;

use wavcraft_core::chanmap::ChannelMap;
use wavcraft_core::rack::RackConfig;
use wavcraft_core::resample::Quality;

use super::callback::park_rack;
use super::state::{Command, Downmix, quality_code};
use super::{PlaybackInfo, Player};

impl Player {
    /// Route the document's channels to the device's from now on (takes effect at once).
    pub fn set_map(&self, map: ChannelMap) {
        if let Ok(mut slot) = self.shared.map.lock() {
            *slot = map;
        }
    }

    /// Say how the audio handed over by [`set_audio`](Self::set_audio) folds down to the device:
    /// its speaker mask (`None` when unlabelled). Files of one or two channels need no layout.
    pub fn set_layout(&self, mask: Option<u32>, channels: usize) {
        if let Ok(mut slot) = self.shared.downmix.lock() {
            *slot = Downmix::for_file(mask, channels);
        }
    }

    /// Use conversion quality `quality` from now on (the resampler is rebuilt off the audio thread).
    pub fn set_quality(&self, quality: Quality) {
        self.shared.quality.store(quality_code(quality), Ordering::Relaxed);
        let _ = self.commands.send(Command::Rebuild);
    }

    /// The conversion state, for the status bar and the control channel's `PLAYBACK`.
    pub fn info(&self) -> PlaybackInfo {
        let doc_rate = self.shared.rate.load(Ordering::Acquire);
        PlaybackInfo {
            device_rate: self.out_rate,
            doc_rate,
            resampling: self.has_output() && doc_rate != 0 && doc_rate != self.out_rate,
            quality: self.shared.quality(),
            playing: self.is_playing(),
            position: self.position(),
            underruns: self.underruns(),
            test_sink: self.sink.is_some(),
        }
    }

    /// Set the Effects Rack the player runs on what it plays (f31). An inactive rack (power off,
    /// nothing switched on) is removed. The swap into the audio callback is lock-free; calling
    /// this while playing is fine. Takes effect for the next audio buffer.
    /// The settings are kept for the next device reopen only once the rack built from them is
    /// parked, so a rejected configuration is not retried (and re-errors) on every reopen.
    pub fn set_rack(&self, config: &RackConfig) -> Result<(), String> {
        park_rack(&self.shared, config, self.out_channels, self.out_rate)?;
        *self.rack_config.lock().map_err(|e| format!("could not store Effects Rack settings: {e}"))? = Some(config.clone());
        Ok(())
    }
}
