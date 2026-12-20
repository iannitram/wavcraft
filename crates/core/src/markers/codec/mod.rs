//! Marker chunk codecs for WAV (`cue ` / `LIST`/`adtl`) and AIFF (`MARK`).

mod aiff;
mod wav;

fn pad_even(out: &mut Vec<u8>) {
    if out.len() & 1 == 1 {
        out.push(0);
    }
}
