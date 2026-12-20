use super::gains::downmix_51_to_stereo;

/// Downmixes interleaved 6-channel 5.1 audio samples into stereo pairs in `output`.
/// Clears `output` first and ignores any trailing partial frame with fewer than 6 samples.
pub fn downmix_51_interleaved(input: &[f32], output: &mut Vec<f32>) {
    output.clear();

    let frame_count = input.len() / 6;
    for i in 0..frame_count {
        let start = i * 6;
        let frame = [input[start], input[start + 1], input[start + 2], input[start + 3], input[start + 4], input[start + 5]];
        let stereo = downmix_51_to_stereo(&frame);
        output.push(stereo[0]);
        output.push(stereo[1]);
    }
}
