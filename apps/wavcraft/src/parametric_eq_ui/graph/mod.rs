//! Interactive frequency-response graph, coordinate transforms, and vertical Master Gain fader.

mod coords;
mod fader;
mod grid;
mod response;
#[cfg(test)]
mod unit_tests;

pub(super) use fader::draw_gain_fader;
pub(super) use response::draw_response_graph;

pub(super) const GRAPH_W: f32 = 576.0;
pub(super) const GAIN_W: f32 = 58.0;
pub(super) const DB_AXIS_W: f32 = 34.0;
pub(super) const FREQ_AXIS_H: f32 = 22.0;
