# Audition 2025 effect dialogs: controls and measured behaviour

Clean-room notes for WavCraft's Audition-style effects (see `AGENTS.md`). They record each
dialog's controls and their ranges, read from the running program, and what was measured by
running effects on synthetic test signals. Descriptions are our own words. Adobe's text, files
and code were not used.

Factory presets are not listed here. For effects WavCraft has, the preset values live in
`crates/core/src/effects/factory_presets.rs`, which is the single source. For effects WavCraft
does not have yet, the values that were read are kept outside the repository until the effect is
built.

Ranges are the ends of each slider or field. A range written "about" was read from the slider's
tick marks rather than its end stop.

## Amplitude and Compression

### Amplify
Left and Right gain in dB, with a Link Sliders check box. Presets in WavCraft.

### Channel Mixer
One tab per output channel. Each tab has an input percentage for every source channel and an
Invert check box per source. Presets in WavCraft.

### DeEsser
- Mode: Broadband or Multiband.
- Threshold: -80 to 0 dB.
- Center Frequency and Bandwidth, in Hz.
- Output Sibilance Only check box.
- A gain-reduction meter.

Presets in WavCraft.

### Dynamics
Four sections, each with its own on/off switch:
- AutoGate: threshold, attack, release, hold.
- Compressor: threshold, ratio, attack, release, make-up gain.
- Expander: threshold, ratio.
- Limiter: threshold, release.

All four are off at the default. Presets in WavCraft.

### Dynamics Processing
Two tabs.

**Dynamics tab:**
- A transfer graph: input level across, output level up, both -100 to 0 dB, gridded every 5 dB.
  A gain-reduction meter sits beside it.
- Add-point, remove-point and reset buttons, a Spline Curves check box and a Make-Up Gain field.
- A segment table with the columns Segment, Ratio, Type and Threshold. The first segment covers
  the levels above the top threshold. Each later one covers the levels below the threshold
  listed on its row. Type is Neutral, Compressor or Expander, and an expander's ratio can be
  Infinite.

How the table maps to the graph, checked against the points Audition draws:
- The top threshold sits on the unity line.
- Each segment runs from its threshold with slope 1 (Neutral), 1/ratio (Compressor) or ratio
  (Expander). An Infinite expander sends everything below its threshold to silence.
- Example: Neutral above -10, a 3:1 expander below -10, a 15.31:1 compressor below -38.8 and an
  Infinite expander below -93.9. This gives the points (-38.8, -96.4) and (-93.9, -100) that the
  graph shows.

**Settings tab:**
- General: Look-Ahead Time 0 to 500 ms, and Noise Gating (gates any expander steeper than 50:1).
- Level Detector: Input Gain -40 to 40 dB, Attack 0 to 500 ms, Release 0 to 2000 ms, Peak or
  RMS.
- Gain Processor: Output Gain -40 to 40 dB, Attack 0 to 500 ms, Release 0 to 2000 ms, Link
  Channels.
- Band Limiting: Low Cutoff and High Cutoff, 20 Hz to the Nyquist frequency, on a log scale.

The default is two Neutral segments at -20 dB. Presets in WavCraft.

### Hard Limiter
- Peak or True Peak.
- Maximum Amplitude: -100 to 0 dB.
- Input Boost: -100 to 50 dB.
- Look-Ahead Time: 5 to 20 ms (tick labels 6 to 20 ms). WavCraft accepts 1 to 20 ms.
- Release Time: the slider is labelled 50 to 200 ms. WavCraft accepts 10 to 200 ms.
- Link Channels.

Presets in WavCraft.

### Single-band Compressor and Tube-modeled Compressor
Both have the same five controls:
- Threshold: -60 to 0 dB.
- Ratio: 1 to 30.
- Attack: 0 to 500 ms.
- Release: 0 to 5000 ms.
- Output Gain: -30 to 30 dB.

The single-band dialog uses sliders. The tube dialog shows value fields beside an input meter, a
vertical threshold slider and a gain-reduction meter. Their preset lists are identical in names
and values. Presets in WavCraft.

Measured in Audition 2025 at 48 kHz, on 1 kHz sines stepped from -60 to 0 dBFS, a square, a
level step and a loud-left, quiet-right pair:
- The Tube-modeled Compressor's output is bit-identical to the Single-band Compressor's at the
  same settings. "Tube" names the dialog, not a different sound.
- One gain for all channels, set by the louder one.
- Hard knee. Above the threshold the output rises 1/ratio dB per dB of input: a square 8 dB over
  a -20 dB threshold at 4:1 loses 6.0 dB.
- The level detector follows the peak but sags slightly between a sine's peaks, so a -6 dBFS sine
  at -20 dB, 4:1 loses 10.3 dB, not the 10.5 of its peak.
- It looks about 1 ms ahead: gain starts falling before a loud onset, and the output is not
  delayed.
- Release: the gain recovers on a single exponential in linear gain, with a time constant of half
  the Release time.
- Attack: the gain falls through two cascaded stages, each with a time constant of about 0.35 x
  the Attack time.
- Observed Attack 0 / Release 0 behaviour (intentionally matched): with Attack and Release both at
  0, Audition applies gain reduction only on odd frames (counted from the start of the processed
  range) and on frames where its level detector rises (a sine's peaks). Every other frame passes
  unchanged. In that mode the detector looks 47 frames ahead at 48 kHz, rises at once and falls
  with a 14.2 ms time constant, and the gain has no smoothing. WavCraft reproduces this observed
  behaviour to within 0.0005 dB RMS.

WavCraft's model matches Audition's output to within 0.03 dB RMS (0.4 dB at worst, at the onset
of a step) at Attack 1 / Release 50 and at Attack 10 / Release 200.

### Multiband Compressor
- A spectrum display with three crossover lines. Crossover Low, Mid and High fields default to
  120, 2000 and 10000 Hz.
- Four band strips. Each has Solo and Bypass buttons, an input meter, a threshold slider, a
  gain-reduction meter, and Threshold, Gain, Ratio, Attack and Release fields.
- Output Gain.
- A Limiter box: Bypass, Threshold, Margin, Attack and Release.
- Options: Spectrum on Input, Brickwall Limiter and Link Band Controls.

Two presets ship with bands soloed. Presets in WavCraft.

### Speech Volume Leveler
- Target Volume Level and Leveling Amount.
- Advanced: Target Dynamic Range, Boost Low Signals, a Compressor with its threshold, and a
  Noise Gate with its offset.

Presets in WavCraft.

## Delay and Echo

### Delay
Left and Right each have a Delay Time from -500 to 500 ms, a dry-to-wet Mix and an Invert check
box.

Measured: a negative delay places the copy earlier than the dry signal. Presets in WavCraft.

### Echo
- Left and Right each have Delay Time, Feedback and Echo Level.
- Successive Echo Equalization: eight bands at about 86, 172, 344 and 689 Hz and 1.4, 3, 7.4 and
  22 kHz, each -15 to 15 dB.
- Lock Left & Right and Echo Bounce.

Measured:
- The k-th echo is Echo Level × (Feedback × EQ)^k.
- With Echo Bounce, successive repeats alternate between the channels.

Presets in WavCraft.

### Analog Delay
- Mode: Tape, Tape/Tube or Analog.
- Dry Out and Wet Out: 0 to 100 %.
- Delay: 10 to 8000 ms, log scale.
- Feedback: 0 to 200 %.
- Trash: 0 to 100 %.
- Spread: 0 to 200 %.

Measured: the fitted filter shape per mode, the drive curve of Trash, and Spread acting as the
echoes' side gain. These are written up in `analog_delay.rs`. Presets in WavCraft.

## Modulation

### Chorus
Controls:
- Characteristics: Voices, Delay Time 0 to 50 ms, Delay Rate 0 to 12 Hz, Feedback 0 to 50 %,
  Spread 0 to 200 ms, Modulation Depth 0 to 15 dB, Modulation Rate 0 to 30 Hz.
- Check boxes: Highest Quality, Average Left & Right Channel Inputs, Add Binaural Cues.
- Stereo Field.
- Dry and Wet: 0 to 200 %.

Measured:
- Each voice's delay wanders smoothly between 0.5 and 1.25 times the Delay Time.
- A voice's gain is wet × √2.
- A voice stays on its own side unless averaging is on.

Presets in WavCraft.

### Flanger
- Initial and Final Delay: 0 to 20 ms.
- Stereo Phasing: 0 to 360 degrees.
- Feedback: 0 to 100 %.
- Modulation Rate: 0 to 60 Hz.
- Inverted, Special Effects and Sinusoidal check boxes.
- A dry-to-wet Mix.

Measured:
- The dry level is 1 − mix.
- The delayed copy is inverted, and feedback alternates its sign.
- Near zero delay a tap also appears just before the dry signal (through-zero).

Presets in WavCraft.

### Phaser
- Stages.
- Intensity and Depth.
- Modulation Rate: 0 to 5 Hz.
- Phase Difference: -180 to 180 degrees.
- Upper Frequency: 20 Hz to 20 kHz.
- Feedback: -90 to 90 %.
- Mix.
- Output Gain: -18 to 6 dB.

Presets in WavCraft.

### Chorus/Flanger
- Mode: Chorus or Flanger.
- Speed: 0 to 10 Hz.
- Width, Intensity and Transience.

Presets in WavCraft.

## Filter and EQ

### Graphic Equalizer (10, 20 and 30 Bands)
Band sliders labelled as follows:

| Version | Band labels |
|---|---|
| 10 bands | <31, 63, 125, 250, 500, 1k, 2k, 4k, 8k, >16k |
| 20 bands | <31, 44, 63, 88, 125, 180, 250, 355, 500, 710, 1k, 1.4k, 2k, 2.8k, 4k, 5.6k, 8k, 11.3k, 16k, >22k |
| 30 bands | <31, 40, 50, 63, 80, 100, 125, 160, 200, 250, 315, 400, 500, 630, 800, 1k, 1.25k, 1.6k, 2k, 2.5k, 3.2k, 4k, 5k, 6.3k, 8k, 10k, 12.5k, 16k, 20k, >25k |

These are Audition's labels. In WavCraft the top slider of the 20- and 30-band layouts is a treble shelf from 16 kHz, labelled >16k, because a band above 22 kHz cannot be heard at 44.1 or 48 kHz.

Below the sliders are Range (dB), Accuracy (points) and a master Gain of -50 to 50 dB. Each
version has its own preset list. Presets in WavCraft for all three.

### Notch Filter
- Six notches, each with a frequency, a gain and an on/off switch.
- Notch Width: Narrow, Very Narrow or Super Narrow.
- Ultra Quiet.
- Fix Gain To, with a gain field.

Presets in WavCraft.

### Scientific Filter
- A response display switchable between Frequency Response (dB), Phase (deg) and Group Delay (ms).
- Type: Bessel, Butterworth, Chebychev or Elliptical. Audition spells it "Chebychev"; the filter
  family is Chebyshev.
- Mode: LowPass, HighPass, BandPass or BandStop.
- Gain: -50 to 50 dB.
- Cutoff and High Cutoff.
- Order, or Transition Bandwidth with Stop Attenuation. Band modes add High width, the transition
  above High Cutoff.
- Pass Ripple, and a read-only Actual Ripple.
- Fields that do not apply to the chosen type and mode are greyed out.

When the filter is set by transition bandwidth, the greyed-out Order field shows the order the
design needs. For band modes this counts both skirts. Example: a Chebychev band-stop from 950 to
1050 Hz with a 10 Hz transition, 6 dB stop attenuation and 0.01 dB ripple shows order 12.
The steeper skirt decides: with an 80 Hz High width, the 10 Hz transition below sets the order.
The order is worked out from the analog band edges; prewarping them gives 14 for this example.
Not matched yet: "Strictly 1kHz" (Butterworth band-pass, 500 to 1500 Hz, 62.5 Hz and 187.5 Hz
widths, 15 dB) shows order 66 in Audition, and no textbook Butterworth estimate gives that.

Presets in WavCraft.

### FFT Filter
- A curve editor with Logarithmic or Linear frequency scale and a Spline Curves check box.
- Advanced settings: FFT Size from 32 to 32768, and Window: Triangular, Hann, Hamming, Blackman,
  Gaussian, Blackman-Harris, Kaiser (140 dB) or Kaiser (180 dB).

Measured in Audition 2025 at 48 kHz by running every preset and window over impulses:
- It is a linear filter with no delay: a symmetric FIR with FFT Size taps, shaped by the window.
- Gain is drawn on a warped axis: a level of d dB sits at 10^(d / 85) up to 0 dB and at
  2 - 10^(-d / 85) above it, with minus infinity at 0.
- Between points the curve is a straight line over Hz on that axis. The Scale setting changes the
  drawing only.
- Spline Curves makes the points control points of a uniform cubic B-spline in the same plane,
  each end point used three times.
- The Kaiser windows use the standard shape for 140 and 180 dB sidelobes.
- Two observed Audition behaviours, intentionally matched in WavCraft: the bins at 0 Hz and at
  half the sample rate get twice their gain, and the window called Gaussian is a parabola.

WavCraft's version is within 1 % of Audition's impulse response on 22 of the 23 presets (Rap
Vocals: 4 %). A flat 0 dB curve passes audio through unchanged; Audition's was not checked.
Presets in WavCraft.

### Parametric Equalizer
- Master Gain (`-96` to `+48 dB`, fader ticks `-80` to `+40 dB`).
- High-Pass (`HP`) and Low-Pass (`LP`): enable button, frequency (`20` to `24000 Hz`), slope (`6`, `12`, `18`, `24`, `30`, `36`, `48 dB/Oct`, default `24 dB/Oct`).
- Low Shelf (`L`) and High Shelf (`H`): enable button, frequency (`20` to `24000 Hz`), gain (`-48` to `+48 dB`), shelf slope toggle between gentle (`6 dB/oct`) and steep (`12 dB/oct`).
- Five peaking bands (`1` to `5`): enable button, frequency (`20` to `24000 Hz`), gain (`-48` to `+48 dB`), `Q` (`0.05` to `10000`, default `2`) or `Width` (`Hz`).
- Mode controls: `Constant: Q / Width`, `Ultra-Quiet`, `Range: 30 dB / 96 dB`.

Measured in Audition 2025 at 48 kHz on impulses and tones:
- Peaking bands match standard RBJ peaking biquads, with Constant Width mapping `Q = fc / width`.
- Low and High Shelves match standard RBJ shelf biquads where Gain is the full passband gain (`S = 0.5` for 6 dB/oct gentle, `S = 1.0` for 12 dB/oct steep).
- HP and LP match Butterworth filters of order `slope / 6` (orders 1 to 6 and 8).
- Ultra-Quiet matches the normal magnitude response while running in 64-bit precision.

Presets in WavCraft (`parametric_eq_factory_presets`).

## Reverb

Studio Reverb is built with Audition's controls and presets (`OUT_OF_V1`). WavCraft's existing v1 `reverb` effect stays unchanged. Full Reverb, Audition Reverb, and Convolution Reverb are not built with these controls yet.

### Reverb
- Decay Time, Pre-Delay Time, Diffusion and Perception (Absorbent to Reflective).
- Dry and Wet output levels.
- Sum Inputs.

### Full Reverb
Two tabs and an output section.
- Reverb Settings tab:
  - Reverberation: Decay Time, Pre-Delay Time, Diffusion, Perception.
  - Early Reflections: Room Size in cubic metres, Dimension (width to depth), Left/Right
    Location, High Pass Cutoff, the resulting room dimensions, and Set Reverb Based on Room Size.
- Coloration tab: a three-point EQ (low shelf, a peak with Q, high shelf) and its own decay time.
- Output Level: Dry, Reverberation and Early Reflections, with Include Direct and Sum Inputs.

### Convolution Reverb
- An Impulse menu and a Load button.
- Mix, Room Size, Damping LF, Damping HF, Pre-Delay, Width and Gain.

Audition's impulses are its own recordings. WavCraft would need its own impulses.

### Studio Reverb
- Characteristics: Room Size (`1` to `100`, default `70`), Decay (`200` to `10000 ms`, default `2500 ms`), Early Reflections (`0` to `100 %`, default `52 %`), Width (`0` to `100`, default `25`), High Frequency Cut (`20` to `20000 Hz`, default `13800 Hz`), Low Frequency Cut (`20` to `4000 Hz`, default `880 Hz`), Damping (`0` to `100 %`, default `50 %`), Diffusion (`0` to `100 %`, default `50 %`).
- Output Level: Dry (`0` to `100 %`, default `75 %`), Wet (`0` to `100 %`, default `25 %`).

Measured in Audition 2025 at 48 kHz on left-only and dual-mono impulses:
- Dry scales linearly as `dry / 100`.
- Width applies a linear stereo crossmix after independent dual-mono reverb tanks: `L' = (1 + w)/2 * L + (1 - w)/2 * R`, `R' = (1 - w)/2 * L + (1 + w)/2 * R` (`w = width / 100`). At `Width = 100` an L-only impulse leaves R completely dry; at `Width = 0` L and R receive equal mono `(L + R) / 2`.
- Onset delay scales linearly with Room Size (`31.25 ms` at Room Size `70`, `41.67 ms` at Room Size `90`).
- Early Reflections lifts early and late wet energy (+12 dB from 0 % to 100 %); Damping darkens high frequencies and shortens tail decay.

Presets in WavCraft.

## Special

Not in WavCraft with these controls yet, apart from Guitar Suite.

### Distortion
- Separate Positive and Negative transfer graphs, with link and copy buttons between them.
- Curve Smoothing for each graph.
- Time Smoothing, dB Range and Linear Scale.

Measured in Audition 2025 at 48 kHz with staircases, tones, sweeps and impulses:
- Each curve maps input level to output level in dB, from dB Range to 0. Curve Smoothing makes it
  a Bezier curve over all the points, with the Bernstein weights raised to the power 1 / smoothing
  and scaled to add up to 1. 0 % is straight lines and 100 % is the plain Bezier curve.
- The curve is read through 4096 steps of linear amplitude. Below the first point the amplitude
  carries on in a straight line.
- Time Smoothing follows the positive and the negative half with a one-pole envelope each, of
  10 ms x (Time Smoothing)^2. The sample is scaled by the sum of the two curves' outputs over the
  sum of the two envelopes. At 0 % the curves work on every sample directly.
- The output stops at full scale. There is no delay.
- In Audition, a Curve Smoothing or Linear Scale value typed into the dialog reaches the audio
  only the next time the effect is applied. WavCraft applies it at once.

WavCraft is within 2 % of Audition's output (RMS of the difference against the signal) on nine of
the ten presets. RingMode Bitsmasher matches on staircases and low tones but differs above 5 kHz. Linear
Scale is within 0.3 %.

### Doppler Shifter
A process effect: its dialog opens a preview editor.
- Path Type: straight line or circle.
- Straight line: starting distance, velocity, direction, and the passing distances in front and
  to the right.
- Circle: radius, velocity, starting angle, and the centre's distances in front and to the
  right.
- Volume adjusted by Distance and by Direction.
- Quality setting.

### Guitar Suite
- Compressor: amount and bypass.
- Filter: kind, type, frequency, resonance and bypass.
- Distortion: type, amount and bypass.
- Amplifier: cabinet and bypass.
- Mix.

Measured: each amplifier cabinet behaves as a linear filter, and each distortion type as a
static curve. The fits are in `guitar_suite.rs`. Presets in WavCraft.

### Mastering
- Equalizer: Low Shelf, Peaking and High Shelf, each switchable (`20` to `20000 Hz`, `-30` to `+15 dB`, `0.2` to `12 Q`), with an interactive response graph.
- Reverb Amount (`0` to `100 %`).
- Exciter: Retro, Tape or Tube, with Amount (`0` to `100 %`).
- Widener Amount (`-100` to `100 %`).
- Loudness Maximizer Amount (`0` to `100 %`).
- Output Gain (`-30` to `+15 dB`).

Measured in Audition 2025 at 48 kHz on impulses, stereo tones, a loudness ladder and stereo white noise:
- Flat settings (all EQ bands off, all amounts 0 %, Output Gain 0 dB) pass audio bit-identically with zero latency.
- Equalizer: Peaking is a standard RBJ peaking biquad. Low Shelf and High Shelf treat the UI Gain as the midpoint gain at the corner frequency (so the passband reaches `2 x gain_db`), with shelf `Q` (`0.2` to `12`) mapping linearly to RBJ shelf slope `S` (`Q = 1` -> `0.160`, `Q = 6` -> `0.542`, `Q = 12` -> `1.000`).
- Widener leaves Mid untouched and applies a 2000 Hz Linkwitz-Riley 4th-order crossover to Side, scaling the high band by `1 + amount / 100`.
- Loudness Maximizer applies `+18.5 * a dB` pre-gain into a brickwall limiter with ceiling `-1.5 * a dBFS` (`a = amount / 100`), keeping steady sines undistorted.
- Reverb scales dry gain as `1 - 0.15 * a`, starts its stereo-decorrelated wet tail around 23.25 ms, and increases both wet level and decay time with Amount.
- Exciter adds parallel high-frequency harmonic saturation above ~3 kHz (Retro odd harmonics + subtle broadband lift, Tape clean lows + bright HF sheen, Tube asymmetric even and odd harmonics + mild low-mid trim).

Presets in WavCraft.

### Vocal Enhancer
One choice: Low Tone, High Tone or Music.

Measured in Audition 2025 at 48 kHz with tones, sweeps, steps and impulses:

| Mode | Filters before the compressor | After it | Compressor | Gain |
|---|---|---|---|---|
| Low Tone | High-pass 120 Hz (Q 0.84), peak 2771 Hz +2.1 dB (Q 0.91), low-pass 16.1 kHz (Q 0.56) | High-pass 105 Hz (Q 1.35) | about 5:1 over -14.5 dBFS | +4 dB |
| High Tone | High-pass 219 Hz (Q 0.78), peak 4713 Hz +3 dB (Q 0.91), low-pass 15.3 kHz (Q 0.56) | High-pass 157 Hz (Q 0.91) | about 5:1 over -14.5 dBFS | +4 dB |
| Music | High-pass 37 Hz (Q 1.21) and 20 Hz (Q 0.29), peaks 2552 Hz -4.2 dB (Q 0.4) and 326 Hz +2.1 dB (Q 1.09) | none | about 3.7:1 over -9.6 dBFS | -1.3 dB |

- The filters are second-order sections with no added delay. In the voice modes they fit
  Audition's response to 0.03 dB from 25 Hz to 19 kHz, and in Music to 0.001 dB.
- The compressor looks 1 ms ahead and releases with a 50 ms time constant on linear gain.
- In the voice modes the gain reduction stops growing at 11.7 dB: the level detector reads no
  higher than full scale.
- The voice modes also soften onsets. A level jump starts at the old level and rises
  over 7 to 40 ms, longer for lower sounds, and the change begins about 3 ms early, which points to block-based
  spectral processing. Very quiet steps pass unchanged.

WavCraft has the filters and the compressor. Its onset softening is a fit: a fade on the whole
signal, within 4 to 9 % on most tone starts. On voice-like test sounds the result is within 2 to 16 %.
Low Tone's gain at 200 Hz is up to 0.9 dB off just under the threshold.

## Stereo Imagery

### Stereo Expander
- Center Channel Pan: -100 (left) to 100 (right).
- Stereo Expand: 0 to 300 %, where 100 % leaves the image unchanged.

Presets in WavCraft.

### Center Channel Extractor
- Extraction tab:
  - Extract: Center, Left, Right, Surround or Custom (phase angle, pan and delay).
  - Frequency Range: Low Voice, High Voice, Bass, Full Spectrum or Custom start and end.
- Discrimination tab: Crossover Bleed, Phase Discrimination, Amplitude Discrimination, Amplitude
  Bandwidth and Spectral Decay Rate.
- Center and side level faders.
- Advanced settings: FFT size, overlays and window width.

Measured in Audition 2025 at 48 kHz with panned, phase-shifted and independent noise:
- Audio is taken in blocks of FFT Size x Window Width samples with a Blackman-Harris window, a
  new block every 1 / Overlays of that, starting at the beginning of the audio.
- Each bin gets a center share for both channels. By level it is 1 while the channels are within
  Amplitude Discrimination of each other, then falls in a straight line to 0 over Amplitude
  Bandwidth more dB. The bin's gain is the larger of share x center level and
  (1 - share) x side level. Outside the frequency range everything is side.
- At Crossover Bleed 0 the phase difference does not matter. More of it narrows the phase
  differences that count as center.

WavCraft matches panned and centred sound to 1 to 5 % on the presets. The phase rule is a fit: 2
to 33 % off on independent noise in the two channels, depending on the preset, and further off
for a channel shifted by a constant 45 degrees or more. High Voice spans 140 to 20000 Hz. Extract
modes other than Center and Spectral Decay Rate follow their names and have not been measured.
Presets in WavCraft.

### Graphic Phase Shifter
- A phase-curve editor with points and a Spline Curves check box.
- Frequency Scale: Linear or Logarithmic.
- Range: 180 or 360 degrees.
- Channel: Both, Left or Right.
- FFT Size: 4096, 8192, 16384 or 32768.

Measured in Audition 2025 at 48 kHz by running every preset over an impulse:
- It is a linear filter with no delay: the same impulse two seconds later gives the same
  response, centred on the impulse.
- The filter has FFT Size / 4 taps. Each bin between DC and Nyquist gets the curve's phase at
  unit gain; DC and Nyquist stay at 0 degrees. The taps are then shaped by a Hann window over
  their full length.
- Between points the phase runs in a straight line over log frequency (Logarithmic) or frequency
  (Linear), and stays flat beyond the first and last points.
- Spline Curves turns the points into the control points of a uniform cubic B-spline in the same
  plane, with each end point doubled. The curve does not pass through the inner points.
- The channel not chosen passes unchanged.

WavCraft's version matches Audition's output to the 24-bit rounding on eight of the ten presets.
On Mono to Stereo it is within 0.1 % and on Super Widener within 0.5 % of the impulse: their
points were fitted to Audition's response.

## Noise Reduction / Restoration

### DeNoise and DeReverb
- A spectrum display.
- Processing Focus: five focus buttons, from the whole spectrum to lows, mids or highs.
- Amount.
- An output gain fader. DeNoise also has Output Noise Only; DeReverb has Auto Gain.

### Adaptive Noise Reduction
Reduce Noise By, Noisiness, Fine Tune Noise Floor, Signal Threshold, Spectral Decay Rate,
Broadband Preservation, FFT Size and High Quality Mode.

### Automatic Click Remover
Threshold and Complexity.

### Automatic Phase Correction
- Global Time Shift, with left and right shifts in microseconds.
- Auto Align Channels, with a time resolution.
- Auto Center Panning, with a responsiveness.
- Channel.
- Analysis Size.

### DeHummer
- Base Filter: Frequency (`20` to `20000 Hz`, default `60 Hz`), Q (`30` to `3000`, default `60`), Gain (`-80` to `+5 dB`, default `-60 dB`), with an interactive frequency response graph.
- Number of Harmonics (`1` to `8`, default `8`).
- Harmonic Slope (`0` to `100 %`, default `50 %`).
- Output Hum Only check box (default Off).

Measured in Audition 2025 at 48 kHz on hum harmonics and a 1 kHz reference tone:
- Normal mode cascades `N` RBJ peaking biquads at `k * f0` (`k = 1..N`) with `Q` directly, supporting both deep cuts (`-80 dB`) and positive boost (`+5 dB`).
- Harmonic Slope tapers harmonic gains linearly in dB: `gain_k = gain_db * (1 - (slope / 100) * (k - 1) / (N - 1))`.
- Output Hum Only isolates the harmonic bands through narrow bandpass resonators while attenuating non-hum frequencies by > 40 dB.

Presets in WavCraft.
