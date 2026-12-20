//! Noise Reduction measure and timing benchmark (G2.7; the `wavcraft-nr-bench` binary prints it).

mod time;

#[cfg(test)]
mod tests;

pub use time::nr_time;

/// The Noise Reduction settings [`nr_measure`] runs with. The default is Audition's: Reduce By
/// 16 dB, Noise Reduction 50 %, FFT size 4096.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NrSettings {
    pub reduce_db: f64,
    pub reduction: f64,
    pub fft_size: u32,
}

impl Default for NrSettings {
    /// Returns Audition's default Noise Reduction settings.
    fn default() -> NrSettings {
        NrSettings { reduce_db: 16.0, reduction: 50.0, fft_size: 4096 }
    }
}

/// What [`nr_measure`] found, all in dB except `print_frames`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NrMeasure {
    /// The level of the gaps before minus after (positive when the floor dropped).
    pub floor_drop_db: f64,
    /// The level of the speech windows after minus before (0 when speech is untouched).
    pub speech_change_db: f64,
    /// The length in frames of the stretch the noise print was captured from.
    pub print_frames: u64,
}

/// Run Noise Reduction on `noisy` and measure it against `clean` (the same audio without the
/// noise; same rate, length and channel count, or the answer is an error). Channel 0 is measured;
/// every channel is processed.
///
/// Windows are 100 ms. A window is a gap when the clean file's power in it is at most 1e-4 (-40 dB)
/// of the loudest window's, and speech when it is at least 1e-2 (-20 dB) of it. The print is
/// captured from the longest run of gap windows in `noisy` (an error if the run is under 4096
/// frames, or there is no gap or no speech window). The print is the session-wide one in
/// `wavcraft_core::noise`, and this replaces it.
pub fn nr_measure(clean: &wavcraft_core::DocState, noisy: &wavcraft_core::DocState, s: &NrSettings) -> Result<NrMeasure, String> {
    use wavcraft_core::actions::Editor;
    use wavcraft_core::doc::history::History;
    use wavcraft_core::noise;

    if clean.sample_rate() != noisy.sample_rate() || clean.len_frames() != noisy.len_frames() || clean.channel_count() != noisy.channel_count() {
        return Err("the clean and noisy files differ in rate, length or channel count".to_string());
    }
    let window = (u64::from(noisy.sample_rate()) / 10).max(1);
    let windows = noisy.len_frames() / window;
    let read = |doc: &wavcraft_core::DocState, w: u64| -> Result<Vec<f32>, String> {
        let mut buf = vec![0.0f32; window as usize];
        let n = doc.read(0, w * window, &mut buf).map_err(|e| e.to_string())?;
        buf.truncate(n);
        Ok(buf)
    };
    let power = |x: &[f32]| x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
    let clean_power: Vec<f64> = (0..windows).map(|w| read(clean, w).map(|x| power(&x))).collect::<Result<_, _>>()?;
    let loudest = clean_power.iter().copied().fold(0.0f64, f64::max);
    let is_gap = |w: u64| clean_power.get(w as usize).is_some_and(|p| *p <= loudest * 1e-4);
    let is_speech = |w: u64| clean_power.get(w as usize).is_some_and(|p| *p >= loudest * 1e-2);
    let (mut best, mut run_start, mut run) = ((0u64, 0u64), 0u64, 0u64);
    for w in 0..=windows {
        if w < windows && is_gap(w) {
            if run == 0 {
                run_start = w;
            }
            run += 1;
            if run > best.1 {
                best = (run_start, run);
            }
        } else {
            run = 0;
        }
    }
    let print_frames = best.1 * window;
    if print_frames < 4096 || !(0..windows).any(is_speech) {
        return Err("the clean file needs a gap of at least 4096 frames and some speech".to_string());
    }
    let print = noise::capture(noisy, best.0 * window..best.0 * window + print_frames)?;
    noise::set_current(print);

    let (index, params) = nr_effect(s)?;
    let mut editor = Editor::new(History::new(noisy.clone(), u64::MAX));
    editor.run_effect(index, params, 0..0).map_err(|e| e.to_string())?;
    let after = editor.history.current();

    let (mut gap_before, mut gap_after, mut speech_before, mut speech_after) = (0.0, 0.0, 0.0, 0.0);
    for w in 0..windows {
        let (gap, speech) = (is_gap(w), is_speech(w));
        if gap || speech {
            let (before, now) = (power(&read(noisy, w)?), power(&read(after, w)?));
            if gap {
                gap_before += before;
                gap_after += now;
            } else {
                speech_before += before;
                speech_after += now;
            }
        }
    }
    let db = |a: f64, b: f64| 10.0 * (a.max(1e-30) / b.max(1e-30)).log10();
    Ok(NrMeasure { floor_drop_db: db(gap_before, gap_after), speech_change_db: db(speech_after, speech_before), print_frames })
}

/// The Noise Reduction effect's index and parameters for `s`, as the editor runs them.
pub(super) fn nr_effect(s: &NrSettings) -> Result<(u16, Vec<f64>), String> {
    use wavcraft_core::effects;

    let index = effects::all().iter().position(|e| e.id() == "noise_reduction").ok_or("no Noise Reduction effect")?;
    let text = format!("reduce_db={} reduction={} fft_size={}", s.reduce_db, s.reduction, s.fft_size);
    let params = effects::parse_params(effects::all()[index], &text)?;
    Ok((u16::try_from(index).map_err(|e| e.to_string())?, params))
}
