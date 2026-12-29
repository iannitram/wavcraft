//! Built-in factory presets for effect dialogs: `(Default)` is always first and equals the
//! effect's parameter defaults.
//!
//! A preset names only the settings it changes ([`preset`] starts from the defaults), so adding
//! a setting to an effect leaves its presets intact. Controls WavCraft does not implement
//! (Graphic Equalizer Accuracy, Pitch Shifter splicing settings) are omitted.

mod center_channel;
mod distortion;
mod dynamics;
mod dynamics_processing;
mod eq;
mod filters;
mod mastering;
mod modulation;
mod reverb_delay;

use super::{Effect, find};

/// The name of the defaults entry, as Audition writes it.
pub const DEFAULT: &str = "(Default)";

/// One preset: `name` and the values of `effect` with `set` (setting id, value) changed from the
/// defaults. An unknown setting id is a programming error caught by the tests.
fn preset(effect: &dyn Effect, name: &'static str, set: &[(&str, f64)]) -> (&'static str, Vec<f64>) {
    let descs = effect.parameters();
    let mut values: Vec<f64> = descs.iter().map(|d| d.default).collect();
    for (id, v) in set {
        if let Some(i) = descs.iter().position(|d| d.id == *id) {
            values[i] = *v;
        }
    }
    (name, values)
}

/// The factory presets for the effect `id`, `(Default)` first. An effect without any lists only
/// `(Default)`; an unknown id lists nothing.
pub fn factory_presets(id: &str) -> Vec<(&'static str, Vec<f64>)> {
    let Some(e) = find(id) else { return Vec::new() };
    let mut out = vec![preset(e, DEFAULT, &[])];
    match id {
        "amplify" => dynamics::amplify(e, &mut out),
        "channel_mixer" => modulation::channel_mixer(e, &mut out),
        "deesser" => dynamics::deesser(e, &mut out),
        "dehummer" => filters::dehummer(e, &mut out),
        "graphic_eq" => out = eq::graphic_eq(e),
        "pitch_shift" => modulation::pitch_shift(e, &mut out),
        "notch" => filters::notch(e, &mut out),
        "delay" => reverb_delay::delay(e, &mut out),
        "speech_leveler" => dynamics::speech_leveler(e, &mut out),
        "dynamics" => dynamics::dynamics(e, &mut out),
        "echo" => reverb_delay::echo(e, &mut out),
        "analog_delay" => reverb_delay::analog_delay(e, &mut out),
        "chorus" => modulation::chorus(&mut out),
        "flanger" => modulation::flanger(&mut out),
        "phaser" => modulation::phaser(&mut out),
        "guitar_suite" => modulation::guitar_suite(&mut out),
        "chorus_flanger" => modulation::chorus_flanger(e, &mut out),
        "hard_limiter" => dynamics::hard_limiter(e, &mut out),
        "single_band_compressor" | "tube_compressor" => dynamics::single_band_and_tube(e, &mut out),
        "multiband_compressor" => dynamics::multiband_compressor(e, &mut out),
        "dynamics_processing" => dynamics_processing::dynamics_processing(e, &mut out),
        "graphic_phase_shifter" => filters::graphic_phase_shifter(e, &mut out),
        "stereo_expander" => modulation::stereo_expander(e, &mut out),
        "fft_filter" => filters::fft_filter(e, &mut out),
        "vocal_enhancer" => vocal_enhancer(e, &mut out),
        "center_channel" => center_channel::center_channel(e, &mut out),
        "distortion" => distortion::distortion(e, &mut out),
        "mastering" => mastering::mastering(e, &mut out),
        "studio_reverb" => reverb_delay::studio_reverb(e, &mut out),
        "scientific_filter" => filters::scientific_filter(&mut out),
        "parametric_eq" => out = eq::parametric_eq(),
        _ => {}
    }
    out
}

/// Vocal Enhancer's presets are its three modes by name.
fn vocal_enhancer(e: &dyn Effect, out: &mut Vec<(&'static str, Vec<f64>)>) {
    out.extend([("High Tone", 1.0), ("Low Tone", 0.0), ("Music", 2.0)].map(|(name, mode)| preset(e, name, &[("mode", mode)])));
}

#[cfg(test)]
mod tests {
    use super::super::{all, compressors, notch, validate};
    use super::*;

    #[test]
    fn every_preset_checks_out_and_default_comes_first() {
        for e in all() {
            let list = factory_presets(e.id());
            assert_eq!(list.first().map(|(n, _)| *n), Some(DEFAULT), "{}", e.id());
            for (name, values) in &list {
                assert_eq!(validate(*e, values), Ok(()), "{} preset {name}", e.id());
            }
            let mut names: Vec<_> = list.iter().map(|(n, _)| *n).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), list.len(), "{}: names are unique", e.id());
        }
        assert!(factory_presets("no_such_effect").is_empty());
    }

    #[test]
    fn presets_change_what_they_name() {
        let amp = factory_presets("amplify");
        assert_eq!(amp.len(), 9);
        assert_eq!(amp.iter().find(|(n, _)| *n == "-6dB Cut").map(|(_, v)| v.clone()), Some(vec![-6.0, -6.0, 1.0]));
        let geq = factory_presets("graphic_eq");
        let hi = geq.iter().find(|(n, _)| *n == "Quick Hi-Pass Filter").map(|(_, v)| v.clone()).unwrap_or_default();
        assert_eq!((&hi[1..6], hi[6], hi[super::super::GEQ_RANGE]), (&[-60.0; 5][..], 0.0, 120.0));
        let notch = factory_presets("notch");
        assert_eq!(notch.len(), 28);
        let dtmf = notch.iter().find(|(n, _)| *n == "DTMF Upper Tones Removal").map(|(_, v)| v.clone()).unwrap_or_default();
        assert_eq!((dtmf[6], dtmf[2], dtmf[8], dtmf[notch::FIX_GAIN_DB]), (1209.0, 0.0, 1.0, -24.0));
        assert_eq!(factory_presets("delay").len(), 14);
        assert_eq!(factory_presets("dynamics").len(), 11);
        assert_eq!(factory_presets("echo").len(), 14);
        assert_eq!(factory_presets("analog_delay").len(), 21);
        assert_eq!(factory_presets("chorus").len(), 15);
        assert_eq!(factory_presets("flanger").len(), 18);
        assert_eq!(factory_presets("phaser").len(), 18);
        assert_eq!(factory_presets("guitar_suite").len(), 19);
        assert_eq!(factory_presets("chorus_flanger").len(), 13);
        assert_eq!(factory_presets("speech_leveler").len(), 5);
        assert_eq!(factory_presets("hard_limiter").len(), 10);
        assert_eq!(factory_presets("single_band_compressor").len(), 17);
        assert_eq!(factory_presets("tube_compressor").len(), 17);
        assert_eq!(factory_presets("multiband_compressor").len(), 19);
        assert_eq!(factory_presets("dynamics_processing").len(), 33);
        assert_eq!(factory_presets("stereo_expander").len(), 7);
        assert_eq!(factory_presets("scientific_filter").len(), 8);
        assert_eq!(factory_presets("graphic_phase_shifter").len(), 11);
        assert_eq!(factory_presets("distortion").len(), 11);
        assert_eq!(factory_presets("fft_filter").len(), 24);
        assert_eq!(factory_presets("center_channel").len(), 8);
        assert_eq!(factory_presets("vocal_enhancer").len(), 4);
        assert_eq!(factory_presets("mastering").len(), 11);
        assert_eq!(factory_presets("parametric_eq").len(), 12);
        assert_eq!(factory_presets("dehummer").len(), 9);
        assert_eq!(factory_presets("studio_reverb").len(), 15);
        // 15 for 10 bands, 14 for 20 and 21 for 30, one (Default) shared.
        assert_eq!(factory_presets("graphic_eq").len(), 50);
        let toy = factory_presets("multiband_compressor").into_iter().find(|(n, _)| *n == "Toy").map(|(_, v)| v).unwrap_or_default();
        let solo = |b: usize| toy[compressors::multiband::BAND + b * compressors::multiband::STRIDE + 5];
        assert_eq!((toy[0], solo(0), solo(1), solo(2), solo(3)), (921.0, 0.0, 1.0, 1.0, 0.0));
        let swap = factory_presets("channel_mixer");
        assert_eq!(swap.iter().find(|(n, _)| *n == "Swap Left & Right").map(|(_, v)| v[..4].to_vec()), Some(vec![0.0, 100.0, 100.0, 0.0]));
    }
}
