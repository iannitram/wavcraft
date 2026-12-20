//! Core control-channel protocol commands: state, playback, editing, transcript, and diagnostics.
//!
//! The first line on every connection must be `TOKEN <token>`, the contents of the file named
//! by `WAVCRAFT_CONTROL_TOKEN_FILE` (made owner-only with a CSPRNG token when missing; an
//! existing one must be owner-only, not a link, 64+ hex digits; see `super::token`). Then:
//!
//! - `STATE` → `OK frames=<n> channels=<n> rate=<hz> selection=<a>-<b> steps=<n> cursor=<i> busy=<0|1> progress=<0-100> unsaved=<0|1> playing=<0|1> position=<frame> device=<name> reopens=<n> tool=<name> right_click=<menu|extend> view=<a>-<b> time_display=<format> selection_text=<range> snap_frames=<0|1> snap=<0|1> snapzero=<0|1> snaprc=<0|1> snaprf=<0|1> snapedges=<0|1> enabled=<one 0|1 per channel> cursor_frame=<frame> cursor_text=<time in the format> clipboard=<1-5> clip_frames=<n> labels=<a,b,..> active=<0-based,..> undo=<label> redo=<label> band=<lo-hi|none> path=<the document's own path>` (`band=` is after `redo=`, not last: a parser must split on it)`
//! - `HOVER <x_px> <y_px>` (from the editor's top-left corner) → `OK pane=wave|spectrum|ruler|outside channel=<n|-> frame=<n> time=<m:ss.mmm>` plus `amp= dbfs= sample=` over a waveform or `hz=` over the spectrogram; `HOVER` alone → the editor's size and view
//! - `STATE` also carries `last_op=<label> last_op_ms=<n>` (the last open, save or edit and how long it took; spaces as `_`)
//!   (`path=` is last: it may hold spaces; Save Selection As and Export do not change it)
//! - `PLAY <from> <to>` (frames) → `OK`; `PLAY` alone plays from the selection (as Space) → `OK playing=<0|1>`; `PLAYBACK` → see below
//! - `DEVICE_CHANGED` → `OK` (simulate the system's default output device changing: the output is reopened at the same place, `reopens` counts it; f48)
//! - `CHANNELS all|<0-based channel>,..` → `OK` (which channels edits act on; `ERR` for none or out of range)
//! - `OPEN <path>` → `OK` (the open runs in the background; poll `STATE` until `busy=0`)
//! - `OPEN_PICK <path> [...]` → `OK queued=<n> prompt=<0|1>` (what Ctrl+O and a dropped file do: with unsaved edits in the open document the files wait behind the Save / Don't Save / Cancel prompt, and `prompt=1`)
//! - `OPEN_ANSWER save|discard|cancel` → `OK prompt=<0|1>` (answers that prompt: save first, drop the edits, or drop the files; `ERR` when no prompt is up)
//! - `SELECT <start> <end>` (frames) → `OK selection=<a>-<b>`
//! - `GESTURE marquee <frame0> <frame1> <hz0> <hz1>` / `GESTURE marquee_move <dframes> <dhz>` → `OK selection=<a>-<b> band=<lo-hi>` (the Marquee tool: a time range and a frequency band; a plain selection change clears the band)
//! - `GESTURE lasso <frame0>,<hz0> <frame1>,<hz1> <frame2>,<hz2> [...]` → `OK selection=<a>-<b> band=lasso:<lo>-<hi> points=<n>` (the Lasso tool: a closed outline on the spectral display; sets selection to its time extent)
//! - `GESTURE right_click <frame>` → `OK selection=<a>-<b> moved=<0|1>` (Select tool, `right_click = extend`: the nearest edge moves; the menu setting turns it off)
//! - `GESTURE shift_click <frame> | double_click | triple_click | edge_drag <from> <to> | shift_left|shift_right [frames] | shift_home | shift_end` → `OK selection=<a>-<b>` (the editor's selection gestures)
//! - `GESTURE channel_drag <y_fraction> <start> <end>` → `OK selection=<a>-<b> selch=<L|R|LR|…>` (a drag from a height of the waveform area, 0 top to 1 bottom; with context-sensitive channel editing on, a stereo file's top quarter picks L, the bottom quarter R, the middle both)
//! - `ACTION <name>` (an action table name, `edit.delete`, or an effect, `effect.invert`; the snapping switches `view.snap.toggle`, `view.snap.zero.toggle`, `view.snap.ruler_coarse.toggle`, `view.snap.ruler_fine.toggle`, `view.snap.edges.toggle`; `channel.toggle.<n>` with n from 0) → `OK selection=<a>-<b> changed=<0|1>`
//! - `TRANSCRIPT run|cancel|confirm yes|no|state|click <i>|select <i> <j>` → start/cancel transcription or answer the model-download confirmation; state reports `[confirm=<0|1>] running=<0|1> words=<n> [first=<start>-<end>] [current=<i|->]` (`confirm` is present once a download prompt has been shown; `current` is the word under the playhead, `-` in a gap, left out until the first frame has tracked it); click puts the cursor at the start of word `<i>` and leaves playback alone; `select <i> <j>` sets the time selection to the words' `range_of` (the first word's start to the last word's end, the indices in either order) so Delete and Cut run on it as the ordinary edits (L3.5)
//! - `TRANSCRIPT find <text>` → `OK matches=<n>` (L5.5: the number of the query's matches in the open transcript, and the panel's query set to it, so the matches are highlighted and the chosen match cleared; the text runs to the line's end, so a phrase can hold spaces)
//! - `TRANSCRIPT export txt|srt <path>` → write the document's transcript as plain text or SubRip subtitles to `path`, atomically (L5.6)
//! - `TRANSCRIPT lane` → `OK width=<px> boxes=<n> [first=<x0>-<x1>]` (the transcript lane under the waveform: the lane width in pixels used for the last layout, the word boxes the visible frames give, and the first box's pixel span, left out when there are no boxes) (L2.6)
//! - `CHECK run|cancel|state|list|summary|click <row>|fix <row>|pin <row>|verify <mp3>` → start/cancel Episode Check; state reports `running=<0|1> progress=<0-100> findings=<n> stale=<0|1>`; list gives one `i,kind,start,end` row per finding; summary reports `lufs=<l> target=<t> peak=<p> left=<n> mp3=<spec>`; click and pin select and play that row's range; fix <row> (K4.8) runs the row's suggested fix as a background job and answers a plain `OK` at once (the step and the refreshed list land when the job ends; poll `STATE` or `CHECK state`), or `ERR ...` (no such row, no fix for it, a job or scan running, a stale list); verify measures an exported MP3's integrated loudness and true peak and reports whether it passes
//! - `FILLERS list|remove all|<i,j>|shorten <ms>` → `OK fillers=<n> pauses=<n>` / `OK removed=<n>` /
//!   `OK removed_frames=<n>` (the open transcript's fillers and 1.5 s+ pauses; Remove Fillers and
//!   Shorten Pauses each one undo step; indices are 0-based into the filler list)
//! - `PARAM <amplify.db|normalize.db> <number>` → `OK` (amplify.db: the gain Effects › Amplify uses; normalize.db: only the internal one-shot `ActionId::Normalize`, which has no action name or menu entry; Effects › Normalize is the registry effect: `EFFECT normalize unit=dB db=<n>`)
//! - `KEY <chord>` (`Ctrl+Z`, `Cmd+Shift+Z`, `Space`, `F3`; Ctrl and Cmd mean the same) → `OK command=<name> selection=<a>-<b> changed=<0|1>` (runs what the shortcut table binds the chord to, as the key would; `ERR` when none)
//! - `ACTION window.toggle.<panel>` (also `window.show.<panel>`, `window.hide.<panel>`; ids in `wavcraft_core::panels::REGISTRY`) → `OK selection=<a>-<b> changed=0 <panel>=<0|1> …`
//! - `PANELS` →`OK editor=<0|1> waveform=<0|1> spectral=<0|1> rack=<0|1> history=<0|1> selection=<0|1> freq=<0|1> playlist=<0|1> properties=<0|1> transport=<0|1> time=<0|1> zoom=<0|1> tools=<0|1> files=<0|1> markers=<0|1> match=<0|1> findings=<0|1> transcript=<0|1> levels=<0|1> zone.left=<ids|-> zone.right=… zone.bottom=… zone.center=… size.left=<pts> size.right=… size.bottom=… front.left=<id|-> front.right=… front.bottom=… maximized=<id|-> floating=<ids|-> [float.<id>=x,y,w,h floatmon.<id>=<monitor>]… [float_window=<id>]` (which panels are shown, in registry order; then the shown tabs of each dock zone in order, the zone sizes in points, the front tab of each zone, the maximised panel, and the floating panels with their windows)
//! - `PANEL move <id> <left|right|bottom>` | `PANEL maximize <id>` (again restores) | `PANEL close <id>` | `PANEL activate <id>` → the same line as `PANELS`; the layout is saved in the settings file
//! - `PANELMENU <panel> list` → `OK items=close,maximize,… maximized=<id|none>`; `PANELMENU <panel> run <item>` → `OK maximized=<id|none> confirm_clear_history=<0|1> <panel>=<0|1> …` (a panel's ≡ menu)
//! - `METADATA` → `OK fields=name,duration,… dialog=<0|1>`; `METADATA set <field,…|none>`; `METADATA open` (the Metadata Display dialog)
//! - `SELECT_TIME <start> <end>` (each in the chosen time format, no spaces inside) → `OK selection=<a>-<b>`; `STATE` also reports `time_display`, `selection_text` and `snap_frames`
//! - `SELBOX <start|end|duration> <time>` (types the time, in the chosen time format, into that Selection box as the panel does: start keeps the end, end keeps the start, duration keeps the start; clamped to the file) → `OK selection=<a>-<b>`; `ERR` when no file is open or the time does not read
//! - `SNAP <frame> [frames_per_px]` → `OK frame=<snapped>` (the snap step selection gestures call, with the selection's edges as targets and the ruler's ticks of the current time display)
//! - `SNAP_FRAME <frame>` → `OK frame=<snapped>` (what a ruler click or drag calls: SMPTE display and Snap to Frames on)
//! - `FREQ [fft=4096] [window=hann|blackman|rectangular] [start end]` → `OK range=<a>-<b> fft=<n> window=<w> ch1=<hz>Hz/<db>dB …` (the peak of each channel; `start end` in frames, else the selection, else the moment at the cursor, `at=<frame>`)
//! - `OSCLIP` → `OK ours=<0|1> path=<first file on the system clipboard or ->`; `OSCLIP set <path>` puts a file there as another program would
//! - `MARKERS` → `OK count=<n> <id>,<start>,<end>,<name>;…` (the markers of the current state; a point has start = end)
//! - `EXPORT_RANGES <folder> [pattern=<p>]` → `OK` (every range marker as its own WAV in `folder`, named by the pattern: `{name}` `{index}` `{base}`; poll `STATE` until `busy=0`). `ACTION edit.extract_channels` writes each channel of the file as `<name>_L.wav`, `<name>_R.wav` beside it the same way
//! - `MIXPASTE mode=insert|overlap|overwrite|modulate [copied=<pct>[,<pct>]] [existing=<pct>[,<pct>]] [invert=0|1] [fade=<ms>] [loops=<n>] [file=<path>]` → `OK selection=<a>-<b>` (Edit › Mix Paste at the cursor; the clipboard unless `file=`)
//! - `PREF set custom_fps <n>` (2 to 1000; the generic `PREF`, so it answers plain `OK`, `ERR` when out of range); `ACTION view.time_display.custom` / `.cd75` pick the formats; `STATE` reports `custom_fps`
//! - `FRAMETIMES` → `OK n=<n> median_ms=<x> p95_ms=<x> worst_ms=<x> over=<n>` (the work time of the last 20000 frames, from the start of `logic` to the end of `ui`; `over` counts frames above 16.7 ms); `FRAMETIMES reset` → `OK n=0` (B1.3)
//! - `SPECTRAL [show|hide|toggle | fft <n>|up|down | window <name> | range <db> | split <pct>]` → `OK spectral=<0|1> fft=<n> window=<name> range=<db> split=<pct> edit_to_picture_ms=<none|pending|n>` (`pending` from a document change until the first spectral picture of the new state is drawn; the number is the milliseconds that took; `none` before any edit in this run; opening or closing a file resets it to `none`; `view`, `scale`, `scroll` and `reset` answer with the frequency band alone) (B2.5)
//! - `NAV <start> <end>` (frames) → `OK view=<a>-<b>` (set the visible range as the zoom navigator does)
//! - `EPISODEMAP` → `OK cols=<n> silence=<n> speech=<n> loud=<n> markers=<n> ticks=<x,x,…> pins=<n> pin_spans=<start-end,start-end,…>` (the Episode Map as the navigator last painted it: the columns of the whole-file strip and how many are each class, the markers it drew, each point marker's tick in thousandths of the strip, comma separated, a range marker drawing a span, not a tick; `pins` counts the Episode Check findings and `pin_spans` is each finding's span in thousandths of the strip, comma separated)
//! - `PEAKCACHE info` → `OK files=<n> bytes=<n> cap=<n> last=<hit|miss|stale|corrupt|off|none> last_ms=<ms>` (the cache folder, and how the open file's overviews were made); `PEAKCACHE clear` → `OK removed=<n>`
//! - `PROPERTIES` → `OK path=… | format=… | sample_rate=… | channels=… | bit_depth=… | duration=… | size=…` (the Properties panel's rows; BWF fields and warnings follow when present)
//! - `KEYJKL l|j|k|k+l|k+j|up` (task f36) → `OK speed=<n>x level=<n>`: the JKL shuttle (`k+l`/`k+j` crawl until `up`)
//! - `SCRUB <frame>` / `SCRUB end` (task f36) → `OK pos=<frame> speed=<signed>`: drag the playhead, hearing a grain
//! - `WINDOW minimize|restore` → `OK` (requests keep being answered while it is minimised)
//! - `NOISE_PRINT` → `OK frames=<n> channels=<n> rate=<hz>` (the session's noise print, captured by `ACTION nr.capture_print`), or `OK none`
//! - `EFFECT` → `OK <id> [<key>=<default> (<range>)...]; ...` (every effect and its settings)
//! - `EFFECT <name> key=value ...` → `OK selection=<a>-<b> changed=<0|1>` (run an effect on the selection, the whole file when none; unset keys keep their defaults; a one-shot such as `reverse` or `fadeIn.linear` runs as `ACTION effect.<name>` does and takes no settings, #935)
//! - `STRETCH ratio=<0.1-10> pitch=<semitones>` → `OK selection=<a>-<b> changed=<0|1>` (Stretch and Pitch on the selection, the whole file when none; the result is selected); `PITCHDETECT` → `OK hz=<f0>|none` (median pitch of the selection)
//! - `EFFECT_DIALOG <name> [key=value ...]` opens the effect's dialog on those values; `EFFECT_DIALOG` → `OK open=<id|none> values=[..]`; `EFFECT_DIALOG PREVIEW` starts the dialog's preview (`OK preview=1`) and a second call stops it (`OK preview=0`); `EFFECT_DIALOG OK|CANCEL` presses the button; a one-shot has no dialog and answers ERR
//! - `GENERATE` → the generators and their settings; `GENERATE <tone|noise> key=value ... [seed=N]` → `OK selection=<a>-<b> changed=<0|1>` (insert at the cursor or replace the selection)
//! - `GENERATE_DIALOG <name> [key=value ...]` opens a Generate dialog; `GENERATE_DIALOG PREVIEW` → `OK preview=<frames>`; `GENERATE_DIALOG OK|CANCEL` presses the button
//! - `DECLIP [threshold_db=-0.1 min_run=3]` → `OK selection=<a>-<b> changed=<0|1>` (DeClipper on the selection, the whole file when none; one undo step "DeClipper"; `ACTION diagnostics.declip` runs it with the defaults)
//! - `DECLICK [sensitivity=50 max_width_ms=1]` → `OK selection=<a>-<b> changed=<0|1>` (DeClicker on the selection, the whole file when none; one undo step "DeClicker"; `ACTION diagnostics.declick` runs it with the defaults)
//! - `AUTOCLICK [threshold=50 complexity=20]` → same reply (Automatic Click Remover, scan and repair in one command; one undo step "Automatic Click Remover"; `ACTION diagnostics.autoClickRemover`)
//! - `DIAG scan <declip|declick> [key=value ...]` → `OK regions=<n> skipped=<m>` (scan the selection, the whole file when none, into the Diagnostics window's list; answered when the scan ends); `DIAG repair <all|i,j,k>` → `OK repaired=<n> skipped=<m>` (one undo step named for the tool; `ERR` when the list is stale)
//! - `INSERT_SILENCE <seconds>` → `OK selection=<a>-<b>` (Insert › Silence at the cursor)
//! - `INSERT_SILENCE_FMT <length>` → `OK selection=<a>-<b>` (the same, with the length written in the chosen time format)
//! - `GOTO <time>` → `OK cursor=<frame>` (Go to Time: the cursor moves to the time, written in the chosen time format, clamped to the file; `ERR` when no file is open or the time does not read)
//! - `DELETE_SILENCE [threshold_db=-48] [min_len_ms=500] [keep_ms=150]` → `OK stretches=<n> removed_s=<seconds> selection=<a>-<b>` (Edit › Delete Silence on the selection, the whole file when none; one undo step; `ERR <why>` when refused, e.g. everything is below the threshold)
//! - `STATS [<start> <end>]` (frames; the selection or the whole file without them) → `OK range=<a>-<b> ...` then, per channel, `ch<i> peak=.. peak_db=.. peak_frame=.. min=.. max=.. dc_pct=.. rms_*_db=.. dyn_db=.. clip_runs=.. clip_samples=.. bits=..`.
//!   Runs the scan at once and keeps it for `ACTION stats.goto_peak|stats.next_clip|stats.prev_clip` (the cursor moves; `ERR` when there is nowhere to go)
//! - `JOB testslow <ms>` → `OK` (a test-only background job over the selection, `<ms>` per 64K-frame chunk; `busy=1` and `progress` while it runs; `JOB cancel` stops it)
//! - `WORKSPACES` → `OK current=<name> modified=<0|1> workspaces=<a>|<b>…` (spaces in names shown as `_`; `Default` is built in; `modified` is 1 when the layout differs from the saved state of the workspace in use)
//! - `WORKSPACE save <name>` (keeps the layout under the name and makes it the one in use) | `switch <name>` | `reset [name]` (back to the saved layout) | `delete <name>` (not Default, not the one in use) → the same line as `WORKSPACES`; the one in use is kept in the settings file
//! - `INSERT_FILE <path>` → `OK` (Edit › Insert › Audio from File at the cursor, or over the selection; poll `STATE` until `busy=0`; a refused file shows in the app's log, not here)
//! - `HISTORY <step>` → `OK` (the History panel's click; 0 is Open)
//! - `META get [field]` / `META set <field> <value>` → `OK <value>` / `OK changed=<0|1>` (one undo step "Edit Metadata" per set; `\r` and `\n` in a value are line breaks)
//! - `CHNAME get` / `CHNAME set <ch from 1> <name>` → `OK <names>` / `OK changed=<0|1>` (channel names; one undo step "Edit Metadata"); `META set INFO.INAM <v>` (or any `INFO.XXXX`) sets a RIFF INFO tag
//! - `HISTORY_DELETE <step>` → `OK removed=<n>` (the step and every later one go; 0 can't)
//! - `HISTORY_CLEAR` → `OK` (Clear History, no confirmation; the current state stays)
//! - `HISTORY_KEY up|down` → `OK cursor=<i>` (the panel's arrow keys)
//! - `IMPORT_RAW <path> rate=<hz> ch=<n> fmt=<u8|s8|s16|s24|s32|f32|f64><le|be> [offset=<bytes>]` → `OK` (File › Import › Raw Data; poll `STATE`)
//! - `MIXER state` → `OK tracks=<n> any_solo=<0|1> | master vol=<db> pan= mute= solo= audible= peak=<db> | t1 ...` (the Mixer panel, over the multitrack session; `ERR` before `SESSION new`)
//! - `MIXER show|hide` → `OK` (the panel's window checkbox)
//! - `MIXER set <track|master> vol=<db> pan=<p> mute=0|1 solo=0|1` → the same line, after the change
//! - `AUTOSAVE` → `OK offered=<n> written=<n> failed=<n> pending=<0|1> scanned=<0|1> recoverable=<n>` (Auto Save's journal writer for the open file, and the sessions a crashed run left; poll until `scanned=1`)
//! - `RECOVER [index]` → `OK` (recover that crashed session, 0 by default; poll `STATE` until `busy=0`); `DISCARD_RECOVERY [index]` → `OK`
//! - `PLAYBACK [PLAY|STOP|QUALITY fast|high]` → `OK playing=<0|1> pos=<frame> underruns=<n> output=<ok|none> device_rate=<hz> doc_rate=<hz> resampling=<0|1> quality=<q> position=<frame> sink=<0|1>`
//!   (`PLAY` plays the selection like the Play button; `QUALITY` is stored in the settings;
//!   `WAVCRAFT_NO_AUDIO=1` swaps the sound card for a silent test sink, 48 kHz unless `WAVCRAFT_NO_AUDIO_RATE`)
//! - `SAVE [path] [bits=16|24|32] [float=0|1] [aiff=aiff|aifc|sowt] [quality=-1..10] [meta=0|1]` → `OK` (Save, or Save As to `path`, the format from
//!   its extension: .wav, .w64, .caf, .au, .aiff/.aif, .flac, .ogg; `bits`/`float=1` choose the sample type; `aiff=` the AIFF kind
//!   for this save (`sowt`: AIFF-C little-endian); `quality` is the Ogg Vorbis VBR quality (5 until given; it stays for later saves);
//!   `meta` sets "Include markers and other metadata" for this document first (A262); poll `STATE` until `busy=0`)
