//! Integrated loudness measurement (ITU-R BS.1770) and matching for audio clips.

use soundcraft_dsp::meter::LoudnessMeter;
use soundcraft_model::{ClipContent, ClipId};

use crate::multitrack::{MtError, Multitrack, err};

impl Multitrack {
    /// Integrated loudness (ITU-R BS.1770 LUFS) of a clip over its trimmed audio window, accounting
    /// for its current `gain_db`. Returns `None` for silent or non-audio clips.
    pub fn measure_clip_lufs(&self, clip: ClipId) -> Option<f64> {
        let c = self.clip(clip)?;
        let ClipContent::Audio { source, offset } = c.content else { return None };
        let audio = self.session.pool.get(source)?;
        let chs = audio.buffer.channels.len();
        if chs == 0 || c.length <= 0 {
            return None;
        }
        let start = usize::try_from(offset.max(0)).ok()?;
        let frames = audio.frames();
        if start >= frames {
            return None;
        }
        let len = usize::try_from(c.length).unwrap_or(0).min(frames - start);
        if len == 0 {
            return None;
        }
        let gain = 10f32.powf(c.gain_db / 20.0);
        let mut meter = LoudnessMeter::new(audio.buffer.sample_rate as f32, chs);
        const CHUNK: usize = 4096;
        let mut block: Vec<Vec<f32>> = vec![vec![0.0; CHUNK]; chs];
        let mut at = 0;
        while at < len {
            let n = (len - at).min(CHUNK);
            for (ci, dst) in block.iter_mut().enumerate() {
                let src = &audio.buffer.channels[ci][start + at..start + at + n];
                for (d, &s) in dst.iter_mut().zip(src) {
                    *d = s * gain;
                }
            }
            meter.process(&block, n);
            at += n;
        }
        let lufs = f64::from(meter.integrated_lufs());
        (lufs.is_finite() && lufs > -120.0).then_some(lufs)
    }

    /// Clip > Match Clip Loudness: adjust each selected audio clip's `gain_db` so its integrated
    /// loudness matches `target_lufs`. Returns how many clips were adjusted.
    pub fn match_clips_loudness(&mut self, clips: &[ClipId], target_lufs: f64) -> Result<usize, MtError> {
        if !target_lufs.is_finite() || !(-60.0..=-1.0).contains(&target_lufs) {
            return err("target loudness must be between -60 and -1 LUFS");
        }
        let mut adjusted = 0;
        for &cid in clips {
            let Some(lufs) = self.measure_clip_lufs(cid) else { continue };
            let delta = (target_lufs - lufs) as f32;
            if let Some(c) = self.session.find_clip_mut(cid) {
                c.gain_db = (c.gain_db + delta).clamp(-60.0, 24.0);
                adjusted += 1;
            }
        }
        if adjusted == 0 {
            return err("no audible selected clips to match");
        }
        Ok(adjusted)
    }
}
