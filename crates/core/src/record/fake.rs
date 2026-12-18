use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::format::{MAX_INPUTS, RecFormat};
use super::ring::Ring;

/// The environment variable that replaces the input device with a generated one (`sine:440`).
pub const ENV_FAKE_INPUT: &str = "WAVCRAFT_FAKE_INPUT";

/// A generated input: a sine on every channel (one tone per input, see [`FakeSpec`]), produced on a timer thread at the take's rate.
/// Stands in for a microphone in tests and scripted runs (`WAVCRAFT_FAKE_INPUT=sine:440`, or `sine:440+660+880+1100` for four inputs).
pub struct FakeInput {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

/// What `WAVCRAFT_FAKE_INPUT` asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct FakeSpec {
    /// The tone on each input of the fake device (`sine:440+660+880`): input `k` plays tone `k`.
    /// A single tone plays on every input.
    pub tones: Vec<f64>,
    /// `ring=<ms>`: the queue holds only this much (default: two seconds).
    pub ring_ms: Option<u32>,
    /// `stall=<ms>`: the writer waits this long before it starts, so a small ring overflows.
    pub stall_ms: u32,
}

impl FakeSpec {
    /// `sine:440`, optionally with `,ring=<ms>` and `,stall=<ms>` (an overflow on purpose, C035).
    /// `Ok(None)` when the variable is unset or empty.
    pub fn parse(text: Option<&str>) -> Result<Option<FakeSpec>, String> {
        let Some(text) = text.map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
        let bad = || format!("{ENV_FAKE_INPUT}={text:?}: expected sine:<hz>[+<hz>...][,ring=<ms>][,stall=<ms>]");
        let mut parts = text.split(',');
        let tones = parts
            .next()
            .and_then(|p| p.strip_prefix("sine:"))
            .and_then(|v| v.split('+').map(|t| t.trim().parse::<f64>().ok().filter(|h| h.is_finite() && *h > 0.0)).collect::<Option<Vec<_>>>())
            .filter(|t| !t.is_empty() && t.len() <= MAX_INPUTS as usize)
            .ok_or_else(bad)?;
        let mut spec = FakeSpec { tones, ring_ms: None, stall_ms: 0 };
        for p in parts {
            match p.trim().split_once('=') {
                Some(("ring", v)) => spec.ring_ms = Some(v.trim().parse::<u32>().ok().filter(|v| *v > 0).ok_or_else(bad)?),
                Some(("stall", v)) => spec.stall_ms = v.trim().parse().map_err(|_| bad())?,
                _ => return Err(bad()),
            }
        }
        Ok(Some(spec))
    }

    /// The tone of each channel of a take recorded as `fmt`: channel `k` carries the tone of the
    /// device input it was picked from. A fake device with several tones has that many inputs.
    pub fn tones_for(&self, fmt: RecFormat) -> Result<Vec<f64>, String> {
        fmt.pick()
            .indices()
            .iter()
            .map(|&i| match (self.tones.len(), self.tones.get(usize::from(i))) {
                (1, _) => Ok(self.tones[0]),
                (_, Some(t)) => Ok(*t),
                (n, None) => Err(format!("the fake input has {n} inputs, and input {} was asked for", i + 1)),
            })
            .collect()
    }

    pub fn from_env() -> Result<Option<FakeSpec>, String> {
        FakeSpec::parse(std::env::var(ENV_FAKE_INPUT).ok().as_deref())
    }
}

impl FakeInput {
    /// Feed `ring` from a timer thread, in step with the clock (a slow wake-up catches up).
    pub fn spawn(spec: FakeSpec, fmt: RecFormat, ring: Arc<Ring>) -> io::Result<FakeInput> {
        let tones = spec.tones_for(fmt).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = std::thread::Builder::new().name("fake input".into()).spawn(move || {
            let (rate, ch) = (f64::from(fmt.rate), usize::from(fmt.channels));
            let start = Instant::now();
            let mut made: u64 = 0;
            let mut chunk = vec![0.0f32; 480 * ch];
            while !flag.load(Ordering::Relaxed) {
                let due = (start.elapsed().as_secs_f64() * rate) as u64;
                while made < due && !flag.load(Ordering::Relaxed) {
                    let frames = ((due - made) as usize).min(480);
                    for f in 0..frames {
                        for (k, hz) in tones.iter().enumerate() {
                            chunk[f * ch + k] = (std::f64::consts::TAU * hz * (made + f as u64) as f64 / rate).sin() as f32 * 0.5;
                        }
                    }
                    ring.push(&chunk[..frames * ch]);
                    made += frames as u64;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        })?;
        Ok(FakeInput { stop, handle: Some(handle) })
    }

    /// Stop producing and wait for the thread.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for FakeInput {
    fn drop(&mut self) {
        self.shutdown();
    }
}
