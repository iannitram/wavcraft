# Audition 2025 reference notes

These notes are the clean-room reference for WavCraft's Audition-style work (see `AGENTS.md`).
They were made by watching Adobe Audition 2025 run, on 2026-12-09 and 2026-12-10: reading its
dialogs, menus and panels, and measuring what its effects do to synthetic test signals. They are
written in our own words. No Adobe preset files, code, binaries or help text were used, and no
raw export from Audition is pasted in.

| File | What it holds |
|---|---|
| [effects.md](effects.md) | Each effect dialog's controls and ranges, and the behaviour measured on test signals. |
| [multitrack-routing.md](multitrack-routing.md) | Mixer strip rows, track inputs and outputs, sends, buses, the master, automation modes, track-header views, and the Multitrack and Effects menus. |
| [markers.md](markers.md) | Marker kinds, the marker lane, the Markers panel, and the marker keys. |
| [keyboard-shortcuts.md](keyboard-shortcuts.md) | The keys Audition's default shortcut set binds, as action and key only. |

## Rules these notes follow

- **Facts in our own words.** A control's name, its range, the key it uses and how it behaves are
  facts. Adobe's descriptions and help text are not copied.
- **Factory presets live in code.** Presets go in `crates/core/src/effects/factory_presets.rs`
  for the effects WavCraft has, and nowhere else. Preset values read for effects WavCraft does
  not have yet are kept outside the repository until the effect is built.
- **Commands only where they matter.** Commands with no key, and commands for Adobe-only
  services or for features WavCraft leaves out, are not listed.

## How values were read

- Each preset was chosen in the dialog and its settings read from the screen.
- Some dialogs redraw late, process effects especially. When two presets looked identical, their
  values were read again after a 2.5 s wait.
- Behaviour was measured on probe files containing impulses, tone steps, a sweep, bursts and
  noise. Each time the effect was applied, the result exported and analysed, and the change
  undone.

## Coverage

| Effects | What WavCraft has |
|---|---|
| Amplify, Analog Delay, Channel Mixer, Chorus, DeEsser, Delay, Dynamics, Echo, Flanger, Graphic Equalizer (10 bands), Notch Filter, Phaser, Pitch Shifter, Speech Volume Leveler | Audition layouts and presets (upstream #1758) |
| Chorus/Flanger, Guitar Suite | Audition layouts and presets. Release builds leave these effects out until after 1.0 (owner ruling, 2026-12-14) |
| Hard Limiter, Single-band and Tube-modeled Compressor, Multiband Compressor, Dynamics Processing, Scientific Filter, Stereo Expander, Graphic Phase Shifter, Graphic Equalizer (20 and 30 bands), Mastering | Audition layouts and presets. Release builds leave these effects out: v1 scope is locked |
| Distortion | Audition layout and presets. Release builds leave it out |
| FFT Filter | Audition layout and presets |
| Center Channel Extractor | Audition layout and presets; the phase rule is a fit. Release builds leave it out |
| Vocal Enhancer | The three modes and presets; the onset softening is a fit. Release builds leave it out |
| Full Reverb, Reverb, Convolution Reverb, Studio Reverb, Doppler Shifter, DeNoise, Adaptive Noise Reduction, Automatic Click Remover, Automatic Phase Correction, DeReverb | Not built with these controls yet |
| Parametric Equalizer | Audition-style dialog and all 12 Audition factory presets |
| DeHummer | Audition layout, controls, rack streaming, and all 9 presets (hidden in release builds via `OUT_OF_V1`; used internally by Episode Check MainsHum fix) |

Markers, multitrack routing and keyboard shortcuts are recorded here. WavCraft's differences
from them have not been worked through yet.
