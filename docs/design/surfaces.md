# Surface inventory (S6.2)

Every surface a release build shows, and the S6.1 capture that shows it. `tools/alpha/design-shots.py`
takes the captures from `tools/alpha/design-surfaces.tsv`, which lists the same ids; each capture is
`<id>.<scale>x.<theme>.png`. The test `apps/wavcraft/src/app/surface_tests/mod.rs` fails, naming the
surface, when a panel, menu, window, effect or generator dialog, or Preferences page in the code is
missing from either list, or when the two lists differ.

To capture what a release ships, run `python3 tools/alpha/design-shots.py --build --out <folder>`: it
builds with `--features whisper`, as `.github/workflows/release.yml` does.

M5 hides the Multitrack, CD Layout, Video, Batch Process, Mix Paste, Diagnostics and VST3 surfaces, the
Frequency Analysis panel and the out-of-v1 effects in a release build; they are not listed. Nor are the
Preferences pages Multitrack, Multitrack Clips, Video, Control Surface and Effects, or View > Language
while English is the only language a release offers.

Names are Audition's (docs/v1/audition-behaviour.md, docs/v1/v1.md) except those marked (W), which are
WavCraft's own.

Not captured: the operating system's own file and folder choosers, hover tooltips, the drag-and-drop
hint (it needs a file carried by the desktop) and the drop-down lists of dialog combo boxes.

## Panels

| Capture id | Surface |
|---|---|
| `panel.editor` | Editor (waveform and spectral), toolbar, Levels strip, status bar, Studio face |
| `panel.waveform` | Waveform display alone |
| `panel.spectral` | Spectral Frequency Display alone |
| `panel.rack` | Effects Rack panel, docked |
| `panel.history` | History panel, docked |
| `panel.selection` | Selection/View panel, docked |
| `panel.playlist` | Playlist panel, docked (W) |
| `panel.properties` | Properties panel, docked |
| `panel.transport` | Transport panel, docked |
| `panel.time` | Time panel, docked |
| `panel.zoom` | Zoom panel, docked |
| `panel.tools` | Tools panel, docked |
| `panel.files` | Files panel, docked |
| `panel.markers` | Markers panel, docked |
| `panel.match` | Match Loudness panel, docked |
| `panel.findings` | Episode Check panel, docked (W) |
| `panel.transcript` | Transcript panel, docked (W) |
| `panel.levels.hidden` | Levels strip hidden |
| `panel.metadata` | Metadata Panel |
| `panel.maximized` | A maximized panel |

## Floating panels

| Capture id | Surface |
|---|---|
| `float.rack` | Effects Rack panel, floating |
| `float.history` | History panel, floating |
| `float.selection` | Selection/View panel, floating |
| `float.playlist` | Playlist panel, floating (W) |
| `float.properties` | Properties panel, floating |
| `float.transport` | Transport panel, floating |
| `float.time` | Time panel, floating |
| `float.zoom` | Zoom panel, floating |
| `float.tools` | Tools panel, floating |
| `float.files` | Files panel, floating |
| `float.markers` | Markers panel, floating |
| `float.match` | Match Loudness panel, floating |
| `float.findings` | Episode Check panel, floating (W) |
| `float.transcript` | Transcript panel, floating (W) |

## Editor

| Capture id | Surface |
|---|---|
| `editor.hud` | Amplitude HUD over a selection |
| `editor.documents` | Two documents open (document tabs) |
| `editor.workbench` | Workbench layout (W) |

## Faces

| Capture id | Surface |
|---|---|
| `face.podcast.record` | Podcast face, Record step (W) |
| `face.podcast.clean` | Podcast face, Clean step (W) |
| `face.podcast.check` | Podcast face, Check step (W) |
| `face.podcast.publish` | Podcast face, Publish step (W) |

## States

| Capture id | Surface |
|---|---|
| `state.empty` | Empty: no file open |
| `state.disabled` | Disabled entries: File menu with no file |
| `state.busy` | Busy: a job running |
| `state.error` | Error: a file that cannot be opened |
| `state.check.findings` | Episode Check with a finished report (W) |

## Menus and submenus

| Capture id | Surface |
|---|---|
| `menu.file` | File menu |
| `menu.edit` | Edit menu |
| `menu.effects` | Effects menu |
| `menu.favorites` | Favorites menu |
| `menu.view` | View menu |
| `menu.window` | Window menu |
| `menu.help` | Help menu |
| `menu.file.open_recent` | File > Open Recent |
| `menu.file.open_append` | File > Open Append |
| `menu.file.new` | File > New |
| `menu.file.sample_type_on_save` | File > Sample Type on Save |
| `menu.file.import` | File > Import |
| `menu.file.export` | File > Export |
| `menu.edit.select` | Edit > Select |
| `menu.edit.enable_channels` | Edit > Enable Channels |
| `menu.edit.set_current_clipboard` | Edit > Set Current Clipboard |
| `menu.edit.zero_crossings` | Edit > Zero Crossings |
| `menu.edit.marker` | Edit > Marker |
| `menu.edit.snapping` | Edit > Snapping |
| `menu.edit.preferences` | Edit > Preferences |
| `menu.effects.generate` | Effects > Generate |
| `menu.effects.amplitude_and_compression` | Effects > Amplitude and Compression |
| `menu.effects.delay_and_echo` | Effects > Delay and Echo |
| `menu.effects.diagnostics` | Effects > Diagnostics |
| `menu.effects.filter_and_eq` | Effects > Filter and EQ |
| `menu.effects.modulation` | Effects > Modulation |
| `menu.effects.noise_reduction_restoration` | Effects > Noise Reduction / Restoration |
| `menu.effects.reverb` | Effects > Reverb |
| `menu.effects.special` | Effects > Special |
| `menu.effects.time_and_pitch` | Effects > Time and Pitch |
| `menu.view.frequency_scale` | View > Frequency Scale |
| `menu.view.spectral_display` | View > Spectral Display |
| `menu.view.playback_resampling` | View > Playback Resampling |
| `menu.view.zoom_to_time` | View > Zoom to Time |
| `menu.view.snapping` | View > Snapping |
| `menu.view.time_display` | View > Time Display |
| `menu.window.workspace` | Window > Workspace |
| `menu.columns.files` | Files panel Columns menu |
| `menu.columns.markers` | Markers panel Columns menu |
| `menu.rack.load` | Effects Rack: Load rack menu (W) |
| `menu.rack.delete` | Effects Rack: Delete rack menu (W) |
| `menu.rack.slot` | Effects Rack: a slot's menu (W) |
| `menu.rack.picker` | Effects Rack: slot effect picker (W) |
| `menu.window.delete_workspace` | Window > Workspace > Delete Workspace |
| `dialog.delete_saved` | Delete a saved rack or workspace, the question |

## Right-click and button menus

| Capture id | Surface |
|---|---|
| `context.editor` | Right-click menu of the editor |
| `context.ruler` | Right-click menu of the time ruler |
| `context.history` | Right-click menu of the History panel |
| `context.history_row` | Right-click menu of a History state |
| `context.panel_tab` | Right-click menu of a panel tab |
| `context.panel_button` | A panel's menu button |
| `context.history_button` | History panel's menu button |
| `context.files_row` | Right-click menu of a file in the Files panel |
| `context.status` | Status bar field menu |
| `context.zoom_preset` | Right-click menu of a Zoom panel preset |

## Dialogs

| Capture id | Surface |
|---|---|
| `dialog.preferences.general` | Preferences, General page |
| `dialog.preferences.appearance` | Preferences, Appearance page |
| `dialog.preferences.audio_channel_mapping` | Preferences, Audio Channel Mapping page |
| `dialog.preferences.audio_hardware` | Preferences, Audio Hardware page |
| `dialog.preferences.auto_save` | Preferences, Auto Save page |
| `dialog.preferences.data` | Preferences, Data page |
| `dialog.preferences.media_disk_cache` | Preferences, Media & Disk Cache page |
| `dialog.preferences.memory` | Preferences, Memory page |
| `dialog.preferences.markers_metadata` | Preferences, Markers & Metadata page |
| `dialog.preferences.playback_and_recording` | Preferences, Playback and Recording page |
| `dialog.preferences.spectral_displays` | Preferences, Spectral Displays page |
| `dialog.preferences.time_display` | Preferences, Time Display page |
| `dialog.preferences.loudness` | Preferences, Loudness page |
| `dialog.shortcuts.editor` | Keyboard Shortcuts editor |
| `dialog.shortcuts.help` | Keyboard Shortcuts list (Help) |
| `dialog.about` | About WavCraft |
| `dialog.convert` | Convert Sample Type |
| `dialog.interpret` | Interpret Sample Rate |
| `dialog.insert_silence` | Insert Silence |
| `dialog.tempo` | Edit Tempo |
| `dialog.frame_rate` | Custom frame rate |
| `dialog.new_audio` | New Audio File |
| `dialog.new_recording` | New Recording |
| `dialog.mic_check` | Mic Check |
| `dialog.metadata_display` | Metadata Display |
| `dialog.restore_defaults` | Restore Preference Defaults |
| `dialog.save_as` | Save As / Export |
| `dialog.raw_import` | Import Raw Data |
| `dialog.unsaved_close` | Unsaved changes, on closing |
| `dialog.unsaved_open` | Unsaved changes, on opening another file |
| `dialog.quit_working` | Quitting while work is running |
| `dialog.clear_history` | Clear History |
| `dialog.speech_model` | Download Speech Model (W) |
| `dialog.recovery` | Recover unsaved work (W) |
| `dialog.amplitude_stats` | Amplitude/Loudness Statistics |
| `dialog.sample_stats` | Sample Statistics |
| `dialog.effect.gain` | Effect: Gain |
| `dialog.effect.parametric_eq` | Effect: Parametric Equalizer |
| `dialog.effect.high_pass` | Effect: High-Pass Filter |
| `dialog.effect.low_pass` | Effect: Low-Pass Filter |
| `dialog.effect.notch` | Effect: Notch Filter |
| `dialog.effect.dynamics` | Effect: Dynamics |
| `dialog.effect.deesser` | Effect: DeEsser |
| `dialog.effect.reverb` | Effect: Reverb |
| `dialog.effect.delay` | Effect: Delay |
| `dialog.effect.plate` | Effect: Plate |
| `dialog.effect.pitch_shift` | Effect: Pitch Shifter |
| `dialog.effect.saturator` | Effect: Saturator |
| `dialog.effect.fade_in` | Effect: Fade In |
| `dialog.effect.fade_out` | Effect: Fade Out |
| `dialog.effect.noise_reduction` | Effect: Noise Reduction |
| `dialog.effect.fft_filter` | Effect: FFT Filter |
| `dialog.effect.phase_correction` | Effect: Automatic Phase Correction |
| `dialog.effect.channel_mixer` | Effect: Channel Mixer |
| `dialog.effect.graphic_eq` | Effect: Graphic EQ |
| `dialog.effect.speech_leveler` | Effect: Speech Volume Leveler |
| `dialog.effect.time_shift` | Effect: Time Shift |
| `dialog.effect.normalize` | Effect: Normalize |
| `dialog.effect.amplify` | Effect: Amplify |
| `dialog.effect.echo` | Effect: Echo |
| `dialog.effect.analog_delay` | Effect: Analog Delay |
| `dialog.effect.chorus` | Effect: Chorus |
| `dialog.effect.flanger` | Effect: Flanger |
| `dialog.effect.phaser` | Effect: Phaser |
| `dialog.generate.tone` | Generate Tones |
| `dialog.generate.noise` | Generate Noise |

