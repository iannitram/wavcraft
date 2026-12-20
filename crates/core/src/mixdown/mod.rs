//! Mixdown (f111, roadmap C190, C188, C193): render a multitrack session, or only chosen clips of
//! it, through SoundCraft's offline mix engine (`soundcraft-mix`, `RangeRender`) into a new
//! waveform document. The engine is not rebuilt here: this module only streams its blocks into a
//! session store, a block of 65,536 frames per channel at a time, so the whole mix is never in
//! RAM. An optional normalise to a peak runs at the end as a second streamed pass.

mod bounce;
mod prepare;
mod render;

#[cfg(test)]
mod tests;

pub use bounce::render_to_buffer;
pub use prepare::MixdownOptions;
pub use render::mixdown;
