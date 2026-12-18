//! Graphic EQ (B055): fixed-band sliders for quick tonal shaping. One peaking filter per band
//! (RBJ cookbook form), cascaded, with the filter memory of every channel carried from chunk to
//! chunk by the [`Run`]. In the 20- and 30-band layouts the top slider is instead an RBJ high
//! shelf from [`SHELF_HZ`] (16 kHz, at most 0.4 times the rate), labelled >16k in the dialog:
//! bands below the shelf are fitted around it, bands at or above it add to it.
//!
//! Settings: `bands` (10, 20 or 30), `g01_db`..`g30_db`, `range_db`, `master_db`. Sliders beyond the chosen
//! band count are ignored (they keep their value, so switching to more bands brings them back).
//! Neighbouring filters overlap, so the filter gains are fitted to make the combined response hit
//! the slider values at the band centres. With every slider and the master at 0 no filter is
//! left, so the audio comes out bit-identical. Peaking bands at or above 0.45 times the sample rate are skipped too. Sliders
//! travel -60 to +60 dB and the master -50 to +50 dB; `range_db` is Audition's Range (the span
//! the dialog's sliders show, 12 to 120 dB) and does not change the sound.

mod biquad;
mod fit;
mod params;
mod run;

use std::f64::consts::PI;
use std::io;

use super::{Effect, ParamDesc, Run, RunContext};
use biquad::{Coef, high_shelf, peaking, response_db};
use fit::fit_gains;
pub use params::{CENTRES_10, CENTRES_20, CENTRES_30, MASTER, Q_10, Q_20, Q_30, RANGE, SHELF_HZ};
use params::{MAX_CENTRE, PARAMS};
use run::EqRun;

pub struct GraphicEq;

impl Effect for GraphicEq {
    fn id(&self) -> &'static str {
        "graphic_eq"
    }
    fn name(&self) -> &'static str {
        "Graphic EQ"
    }
    fn parameters(&self) -> &'static [ParamDesc] {
        &PARAMS
    }
    fn begin(&self, params: &[f64], ctx: &RunContext) -> io::Result<Option<Box<dyn Run>>> {
        let (centres, q): (&[f64], f64) = match params[0] as usize {
            0 => (&CENTRES_10, Q_10),
            1 => (&CENTRES_20, Q_20),
            _ => (&CENTRES_30, Q_30),
        };
        let rate = ctx.sample_rate as f64;
        // 20 and 30 bands: the top slider is a treble shelf on top of the curve. Bands below its
        // corner are fitted around it so they still read as set; bands above it add to it.
        let top = centres.len() - 1;
        let shelf = (top > 9 && params[1 + top] != 0.0).then(|| high_shelf(SHELF_HZ.min(0.4 * rate), params[1 + top], rate));
        // Only bands below the limit take part; the rest are skipped whatever their slider says.
        let live: Vec<usize> = (0..centres.len()).filter(|i| centres[*i] < MAX_CENTRE * rate && !(top > 9 && *i == top)).collect();
        let shelf_at = |c: f64| shelf.as_ref().filter(|_| c < SHELF_HZ).map_or(0.0, |s| response_db(s, 2.0 * PI * c / rate));
        let targets: Vec<f64> = live.iter().map(|i| params[1 + i] - shelf_at(centres[*i])).collect();
        let fitted = fit_gains(&live.iter().map(|i| centres[*i]).collect::<Vec<_>>(), q, &targets, rate);
        let mut stages: Vec<Coef> =
            live.iter().zip(&fitted).filter(|(_, g)| g.abs() > 1e-9).map(|(i, g)| peaking(centres[*i], q, *g, rate)).collect();
        stages.extend(shelf);
        let master = params[MASTER];
        Ok(Some(Box::new(EqRun::new(stages, ctx.channels.len(), 10f64.powf(master / 20.0)))))
    }
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> io::Result<()> {
        Err(io::Error::other("Graphic EQ runs through its Run"))
    }
}
