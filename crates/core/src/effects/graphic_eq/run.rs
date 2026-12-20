use std::io;

use crate::effects::Run;

use super::biquad::Coef;

/// Direct form II transposed memory of one stage on one channel.
#[derive(Clone, Copy, Default)]
struct State {
    z1: f64,
    z2: f64,
}

pub(super) struct EqRun {
    stages: Vec<Coef>,
    master: f64,
    /// `state[channel][stage]`.
    state: Vec<Vec<State>>,
}

impl EqRun {
    pub(super) fn new(stages: Vec<Coef>, channels: usize, master: f64) -> Self {
        let state = vec![vec![State::default(); stages.len()]; channels];
        Self { stages, master, state }
    }
}

impl Run for EqRun {
    fn process(&mut self, _first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        let unity = self.master == 1.0;
        for ((i, o), st) in input.iter().zip(output.iter_mut()).zip(self.state.iter_mut()) {
            if self.stages.is_empty() && unity {
                o.copy_from_slice(i);
                continue;
            }
            for (a, b) in i.iter().zip(o.iter_mut()) {
                let mut x = *a as f64;
                for (c, s) in self.stages.iter().zip(st.iter_mut()) {
                    let y = c.b0 * x + s.z1;
                    s.z1 = c.b1 * x - c.a1 * y + s.z2;
                    s.z2 = c.b2 * x - c.a2 * y;
                    x = y;
                }
                *b = (x * self.master) as f32;
            }
        }
        Ok(())
    }
}
