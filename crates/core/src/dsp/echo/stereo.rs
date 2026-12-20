use super::echo;

/// Delay and feedback for one channel of the stereo echo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EchoChannel {
    pub delay_samples: usize,
    pub feedback: f32,
}

/// Applies the echo to interleaved stereo samples (L,R,L,R,...).
///
/// With `lock_left_right` the `left` settings drive both channels and `right`
/// is ignored; otherwise each channel uses its own settings. For odd-length
/// input the final unpaired sample is treated as a left sample (the right
/// channel simply has one fewer sample). Output length equals input length.
pub fn echo_stereo_interleaved(input: &[f32], left: EchoChannel, right: EchoChannel, mix: f32, lock_left_right: bool) -> Vec<f32> {
    let right = if lock_left_right { left } else { right };
    let left_in: Vec<f32> = input.iter().step_by(2).copied().collect();
    let right_in: Vec<f32> = input.iter().skip(1).step_by(2).copied().collect();
    let left_out = echo(&left_in, left.delay_samples, left.feedback, mix);
    let right_out = echo(&right_in, right.delay_samples, right.feedback, mix);
    let mut output = Vec::with_capacity(input.len());
    for (index, &l) in left_out.iter().enumerate() {
        output.push(l);
        if let Some(&r) = right_out.get(index) {
            output.push(r);
        }
    }
    output
}
