//! Absolute `first_frame` propagation tests for stateless and stateful effects.

use super::*;

/// Copies its input and records the `first_frame` of every chunk it is given, in order.
struct Recorder(std::sync::Mutex<Vec<u64>>);

impl effects::Effect for Recorder {
    fn id(&self) -> &'static str {
        "recorder"
    }
    fn name(&self) -> &'static str {
        "Recorder"
    }
    fn process(&self, _params: &[f64], first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> std::io::Result<()> {
        if let Ok(mut seen) = self.0.lock() {
            seen.push(first_frame);
        }
        for (i, o) in input.iter().zip(output.iter_mut()) {
            for (a, b) in i.iter().zip(o.iter_mut()) {
                *b = *a;
            }
        }
        Ok(())
    }
}

/// Test-only effect: each output sample is its absolute frame number in the document.
struct FrameIndex;

impl effects::Effect for FrameIndex {
    fn id(&self) -> &'static str {
        "frame_index"
    }
    fn name(&self) -> &'static str {
        "Frame Index"
    }
    fn process(&self, _params: &[f64], first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> std::io::Result<()> {
        for (i, o) in input.iter().zip(output.iter_mut()) {
            for (k, (_, b)) in i.iter().zip(o.iter_mut()).enumerate() {
                *b = (first_frame + k as u64) as f32;
            }
        }
        Ok(())
    }
}

/// Runs [`Recorder`] over `range` of a stereo document of `frames` frames and returns the
/// `first_frame` it was given for each chunk.
fn recorded_first_frames(name: &str, range: std::ops::Range<u64>, frames: usize) -> Vec<u64> {
    let tmp = TempDir::new(name);
    let e = editor(&tmp.0, &stereo(frames));
    let rec = Recorder(std::sync::Mutex::new(Vec::new()));
    let cancel = std::sync::atomic::AtomicBool::new(false);
    effects::apply(&rec, &[], e.history.current(), range, wavcraft_core::ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    rec.0.into_inner().unwrap()
}

#[test]
fn a_chunk_gets_its_absolute_first_frame_inside_a_selection() {
    // Chunks start at start, start + BLOCK_FRAMES and start + 2 * BLOCK_FRAMES (the last one 17 frames).
    let start = 1_000u64;
    let block = BLOCK_FRAMES as u64;
    let range = start..start + 2 * block + 17;
    let seen = recorded_first_frames("first-frame-sel", range, (start + 2 * block + 17 + 500) as usize);
    assert_eq!(seen, vec![start, start + block, start + 2 * block]);
}

#[test]
fn a_selection_from_frame_zero_gets_frames_from_zero() {
    let block = BLOCK_FRAMES as u64;
    let seen = recorded_first_frames("first-frame-zero", 0..2 * block + 17, (2 * block + 17) as usize);
    assert_eq!(seen, vec![0, block, 2 * block]);
}

#[test]
fn first_frame_is_the_absolute_frame_for_a_selection_not_at_zero() {
    let tmp = TempDir::new("firstframe");
    let frames = BLOCK_FRAMES * 3 + 500;
    let e = editor(&tmp.0, &stereo(frames));
    let range = 1234..(frames as u64 - 77);
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let edit =
        effects::apply(&FrameIndex, &[], e.history.current(), range.clone(), wavcraft_core::ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    let doc = &edit.state;
    for c in 0..2 {
        let mut v = vec![f32::NAN; frames];
        assert_eq!(doc.read(c, 0, &mut v).unwrap(), frames);
        for f in 0..frames as u64 {
            if range.contains(&f) {
                assert_eq!(v[f as usize], f as f32, "channel {c} frame {f}");
            }
        }
    }
}

/// A stateful effect whose run records the `first_frame` each chunk gets (the `run.process`
/// path that a chain effect with state takes; #459's test covers the stateless path).
struct RunRecorder(std::sync::Arc<std::sync::Mutex<Vec<u64>>>);

/// Per-run state for [`RunRecorder`].
struct RunRecorderRun(std::sync::Arc<std::sync::Mutex<Vec<u64>>>);

impl effects::Run for RunRecorderRun {
    fn process(&mut self, first_frame: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> std::io::Result<()> {
        if let Ok(mut seen) = self.0.lock() {
            seen.push(first_frame);
        }
        for (i, o) in input.iter().zip(output.iter_mut()) {
            for (a, b) in i.iter().zip(o.iter_mut()) {
                *b = *a;
            }
        }
        Ok(())
    }
}

impl effects::Effect for RunRecorder {
    fn id(&self) -> &'static str {
        "run-recorder"
    }
    fn name(&self) -> &'static str {
        "Run Recorder"
    }
    fn process(&self, _params: &[f64], _first_frame: u64, _input: &[&[f32]], _output: &mut [&mut [f32]]) -> std::io::Result<()> {
        Ok(())
    }
    fn begin(&self, _params: &[f64], _ctx: &effects::RunContext) -> std::io::Result<Option<Box<dyn effects::Run>>> {
        Ok(Some(Box::new(RunRecorderRun(self.0.clone()))))
    }
}

#[test]
fn a_stateful_run_gets_its_absolute_first_frame_inside_a_selection() {
    // The run.process path: chunks start at start, start + BLOCK_FRAMES and start + 2 * BLOCK_FRAMES.
    let start = 1_000u64;
    let block = BLOCK_FRAMES as u64;
    let range = start..start + 2 * block + 17;
    let tmp = TempDir::new("run-first-frame-sel");
    let frames = (start + 2 * block + 17 + 500) as usize;
    let e = editor(&tmp.0, &stereo(frames));
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let cancel = std::sync::atomic::AtomicBool::new(false);
    effects::apply(&RunRecorder(seen.clone()), &[], e.history.current(), range, wavcraft_core::ChannelMask::ALL, Crossfades::NONE, &cancel).unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![start, start + block, start + 2 * block]);
}
