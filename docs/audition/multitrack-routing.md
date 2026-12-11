# Audition 2025 multitrack routing: observed behaviour

How Audition routes tracks, buses and sends, written in our own words from a throwaway session
made from the Full Rock Band template (2026-12-09). Multitrack is after v1 in WavCraft
(`docs/v1/v1.md`). These notes are for that later phase.

## Mixer strip, top to bottom

1. Phase invert.
2. Input, for audio tracks only.
3. Output.
4. Effects rack: power, pre/post-fader, and pre-render.
5. Send 1: power, pre/post-fader, level, pan, and destination.
6. EQ: power, an edit button, and a curve thumbnail.
7. Pan.
8. Automation mode.
9. Mute, Solo, Record arm and Input monitoring. Buses have only Mute and Solo.
10. Fader and meter, dB scale +15 to -∞.
11. Track name.

## Inputs and outputs

- **Track input:**
  - None, the default;
  - a mono hardware input;
  - stereo inputs: the default device or a specific one;
  - a link to the audio hardware settings.
- **Track or bus output:**
  - the master (Mix);
  - any bus (a bus cannot output to itself), or a new bus;
  - hardware outputs, mono, stereo or 5.1;
  - the audio hardware settings.
- **Send destination:**
  - None;
  - any bus;
  - a new mono, stereo or 5.1 bus;
  - a side-chain input of an effect that takes one.

## Buses and the master

- Buses have no input row. They output to the master by default.
- A bus used for headphones can output straight to hardware.
- The master (Mix) goes to the default hardware output.
- The template routes:
  - drum mics to a Drums bus;
  - bass mic and DI to a Bass bus;
  - two guitars to a Guitar bus;
  - two vocals to a Vox bus;
  - a shared Reverb/Delay bus carrying a reverb and an echo;
  - a limiter on the master.

## Automation modes

Off, Read (the default), Write, Latch and Touch.

## Editor track headers

- A switch above the headers picks what every header shows:
  - inputs and outputs (input menu, phase invert, output menu);
  - the effects rack;
  - the sends;
  - the EQ.
- Each header always shows the name, Mute/Solo/Record/Input, volume, pan, automation mode and a
  meter.
- The metronome track has only Mute and Solo, a volume and a tempo.

## Multitrack menu

**Tracks submenu** (Default Set keys shown):

| Action | Key |
|---|---|
| Add Mono Audio Track | |
| Add Stereo Audio Track | Alt+A |
| Add 5.1 Audio Track | |
| Add Mono Bus Track | |
| Add Stereo Bus Track | Alt+B |
| Add 5.1 Bus Track | |
| Add Video Track | |
| Add Tracks... | Shift+A |
| Delete Empty Tracks | Shift+E |
| Duplicate Selected Track | |
| Delete Selected Track | Ctrl+Alt+Backspace |

**Other items:**
- Insert Files.
- Mixdown Session to New File: of the time selection, the whole session, or the selected clips.
- Bounce to New Track: of the selected track, the time selection, the selected clips in the time
  selection, or only the selected clips.
- Metronome: enable, edit the pattern, change the sound.
- Enable Clip Keyframe Editing.
- Track Visibility:
  - whether visibility applies to the Mixer too;
  - load and save visibility sets;
  - hide the selected track (Alt+H);
  - show all tracks (Alt+Shift+A);
  - show only audio tracks, only bus tracks, or only tracks with clips (overall, in the time
    selection, or at the playhead).

## Effects menu groups (Waveform view)

| Group | Items |
|---|---|
| Amplitude and Compression | Amplify, Channel Mixer, DeEsser, Dynamics, Dynamics Processing, Fade Envelope, Gain Envelope, Hard Limiter, Multiband Compressor, Normalize, Single-band Compressor, Speech Volume Leveler, Tube-modeled Compressor |
| Delay and Echo | Analog Delay, Delay, Echo |
| Diagnostics | DeClicker, DeClipper, Delete Silence, Mark Audio |
| Filter and EQ | FFT Filter, Graphic Equalizer 10 / 20 / 30 Bands, Notch Filter, Parametric Equalizer, Scientific Filter |
| Modulation | Chorus, Chorus/Flanger, Flanger, Phaser |
| Noise Reduction / Restoration | Capture Noise Print (Shift+P), Noise Reduction (Ctrl+Shift+P), Learn Sound Model, Sound Remover, Click/Pop Eliminator, Hiss Reduction, DeNoise, Adaptive Noise Reduction, Automatic Click Remover, Automatic Phase Correction, DeHummer, DeReverb |
| Reverb | Convolution Reverb, Full Reverb, Reverb, Studio Reverb, Surround Reverb |
| Special | Distortion, Doppler Shifter, Guitar Suite, Mastering, Loudness Meter, Loudness Radar Meter, Vocal Enhancer |
| Stereo Imagery | Center Channel Extractor, Graphic Phase Shifter, Stereo Expander |
| Time and Pitch | Automatic Pitch Correction, Manual Pitch Correction, Pitch Bender, Pitch Shifter, Stretch and Pitch |
| Generate | Noise, Speech, Tones |

**Other top-level Effects items:**
- Show Effects Rack (Alt+0).
- Edit Clip Effects and Edit Track Effects in the rack.
- Invert, Reverse and Silence.
- Match Loudness.
- Auto Heal Selection (Ctrl+U).
- The plug-in menus and the plug-in manager.
