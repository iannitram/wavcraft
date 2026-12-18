//! A small control channel for scripted checks (the golden task): loopback only, one line per
//! request, one line per answer, no dependencies. Off unless `WAVCRAFT_CONTROL_PORT` is set.
//!
//! The first line on every connection must be `TOKEN <token>`, the contents of the file named
//! by `WAVCRAFT_CONTROL_TOKEN_FILE` (made owner-only with a CSPRNG token when missing; an
//! existing one must be owner-only, not a link, 64+ hex digits; see `token`). Then:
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
//! - `PREF set record_offset_ms <ms>` / `PREF set monitor_input true|false` (the recording offset and input monitoring, saved)
//! - `PREF set language <code>` / `PREF get language` → `OK language=<code>` (saved in the settings)
//! - `I18N missing` → `OK <n> <keys>`; `I18N get <key>` → `OK <text now>` (e.g. a menu title)
//! - `RECORD start [mode=… monitor=1|0 …]` etc. (see `recording.rs`); `STATE` carries `mon_*` and `rec_offset_*`
//! - `SAVE_CANCEL` → `OK` (stops the running save: temp file removed, target untouched, still unsaved)
//! - `OPEN_CANCEL` → `OK` (stops the file that is opening, as the status bar's Cancel does: no document is added,
//!   the files queued behind it are dropped); `ERR no file is opening` when none is opening
//! - `SAVEOPTS estimate <wav|aiff|flac> <16|24|32|float> [aiff=<kind>]` → `OK bytes=<n> exact=<0|1>` (the file size a save
//!   would make; exact for WAV/AIFF, an estimate for FLAC); `SAVEOPTS set …` chooses the export options (the Save As
//!   dialog's choice) and `SAVEOPTS show` prints them
//! - `EXPORTPRESET save|load|delete <name>` → `OK format=… type=… aiff=…` (`save` keeps the chosen options under the
//!   name in the config folder, `load` makes a preset the chosen options); `EXPORTPRESET list`
//! - `SAVE_SELECTION <path>` → `OK` (File › Save Selection As: only the selected range of the enabled
//!   channels, to a new WAV; the open document keeps its own path and unsaved mark)
//! - `EXPORT <path>` → `OK` (File › Export › File: the whole document to another WAV, same promise)
//! - `SCSOURCE test` → `OK frames=<n> checksum=<hex>` (the open document read back as a SoundCraft clip source)
//! - `VIDEO attach <path>` → `OK` (the Video panel opens the file on a worker; `ERR` with no file open)
//! - `VIDEO frame <seconds>` → `OK index=<i> size=<w>x<h> time=<t>` once the worker has decoded it, or `ERR <why>`
//!   (with a video clip in a Multitrack session, `<seconds>` is the session time, f129; the picture is the clip's movie frame)
//! - `VIDEO status` → `OK <text>` (what the panel says about the file); `VIDEO detach` → `OK`
//! - `SESSION new <name> [rate=48000] [depth=24]`, `SESSION state`, `TRACK add [name] [fmt=mono|stereo|5.1]|format|remove|rename|mute|solo|volume …`,
//!   `CLIP add <track> <path> <at_seconds>`, `CLIP adddoc <track> <at_seconds>`, `VIEW waveform|multitrack`, `CLIP select <track> <n>|none`, `MIXDOWN [selected] [normalize=<dB>]` (f111)
//!   `SESSION save <path>` / `SESSION open <path>` (the session file, f117; `OK offline=<n>`)
//!   `CLIPPROP <track> <i> tempo=<bpm> beats=<n> key=<text> name=<s> gain=<db>` (clip properties, f119)
//!   `CLIPTYPE <track> <i[,j..]|all> dialogue|music|sfx|ambience|none`, `CLIPTYPE filter <type>|all` (audio types, f123; clip numbers are 1-based)
//!   (multitrack basics, f103; see `multitrack_ui.rs`; `SESSION state` answers `OK view=… <json>`)
//!   `SMARKER add <t> [end]|rename <i> <name>|delete <i>|next|prev|playhead <t>|select <a> <b>|addhere|addsel|state`
//!   `SPLAY [seconds]`, `SSTOP` (play the session, f114; `SESSION state` adds `playing`, `position` in seconds and `underruns`)
//!   `TRACK arm <track> [input=<ch>]`, `TRACK disarm <track>`, `SREC start [seconds]`, `SREC stop` (record the armed tracks while the
//!   rest plays, f120; takes are listed in `SESSION state` under `takes`; `WAVCRAFT_FAKE_INPUT=1` is the only input built so far)
//!   `PUNCH set <in_s> <out_s>`, `PUNCH on|off`, `PUNCH preroll <s>` (punch in/out, f126: with punch on, `SREC start` without a time starts
//!   at the pre-roll before the range and the take is cut to the range; `SESSION state` adds `punch`)
//!   (session markers and ranges, f110)
//! - `METERS [PUSH <l> <r> | RESET | show <0|1>]` → `OK l=<dBFS> l_hold=<dBFS> l_clip=<0|1> r=… r_hold=… r_clip=…` (the Levels
//!   panel's bars; `PUSH` gives the tap linear peaks as the audio callback would, `RESET` clears the clip lights;
//!   `show <0|1>` shows or hides the Levels strip and saves the choice)
//! - `ACTION meter.input.toggle|meter.input.arm` (f56) switch the Levels panel to the input device while nothing
//!   plays (`METERS` then also reports `view=input|output armed=<0|1> input_open=<0|1>`); with
//!   `WAVCRAFT_FAKE_INPUT=sine:<hz>[:<dBFS>]|silence` the input is synthetic and no device is opened
//! - `MICCHECK [<seconds>]` (default 5) → after that time `OK seconds=<s> peak=<dBFS> average=<dBFS> clips=<n>
//!   verdict=<too-quiet|ok|clipping> source=<name>`; other connections keep being answered meanwhile
//! - `LOUDNESS [<start> <end>]` → `OK scope=<file|selection|range> frames=<n> integrated=<LUFS> range=<LU>
//!   true_peak=<dBTP> sample_peak=<dBFS> max_momentary=<LUFS>` (`-inf` for nothing to measure; runs on the
//!   window's thread, so a long file waits)
//! - `CLIP edit <track> <i>` (clip number from 1) → `OK`: the clip's source opens as the document in the
//!   Waveform editor (poll `STATE` until `busy=0`); edit it with the usual verbs. `SESSION return` →
//!   `OK frames=<new> was=<old> trimmed=<n> removed=<n>`: the edited audio becomes the source, clips on it
//!   keep their start and are trimmed to its new length, the Multitrack view shows (f116)
//! - `AUTO add|move|delete|thin <track> <param> …`, `AUTO show <track> <param>|off`, `AUTO state` (automation lanes, f109)
//! - `BATCH add <path>|op <step>|out <folder> [pattern=<p>]|overwrite on|off|clear|run|cancel|status` → the
//!   Batch Process panel (`status` lists `running= files= done= ok= failed= … results=`)
//! - `CD add <path>|adddoc|pause <i> <s>|meta <i> title=.. performer=.. isrc=..|move|remove|limit 74|80|view|state|export <dir>`
//!   (CD Layout, f121; see `cd_ui/control.rs`; `export` writes `disc.wav` and `disc.cue` in `<dir>`)
//! - `AUDIOINFO` → `OK host=<h> hosts=<a|b> buffer=<frames|default> buffer_range=<min-max|unknown> out_channels=<n> output_map=<1:3,2:4> input_map=<..> device=<name>`
//! - `AUDIOPROFILE list` → `OK active=<key> count=<n> setups=<key=label;..>`; `AUDIOPROFILE simulate <devices...>` (`_` is a space) treats those as the devices on offer and restores that setup's hardware settings → `OK outcome=<..> active=<key>`; `AUDIOINFO` also reports `profile=<key>`
//! - `CHANMAP out <file ch> <output ch|off>` / `CHANMAP in <input ch> <record ch|off>` / `CHANMAP reset` → `OK output_map=.. input_map=..` (channels count from 1)
//! - `DOCS` → `OK count=<n> current=<i> | <i> unsaved=<0|1> frames=<n> <name> | …` (the open documents, in the order opened)
//! - `SWITCH <i>` → `OK current=<i>` (every other verb acts on the current document; the View sync options carry the view over)
//! - `CLOSE` → `OK count=<n>` (closes the current document); with unsaved changes `ERR …` unless `CLOSE discard`
//! - `VIEWPORT <start frame> <frames per pixel>` → `OK view=…` (set the zoom and scroll, for scripted checks)
//! - `ACTION view.sync.selection|zoom|playhead` toggles that View option (shown in `STATE` as `sync=`)
//! - `QUIT` → `OK`, then the window closes; with unsaved changes in any document `ERR …` unless `QUIT discard`
//! - `FILES` → `OK count=<shown> total=<n> current=<i> sort=<col:asc|desc|none> filter="…" | <row> doc=<i> current=<0|1> unsaved=<0|1> frames=<n> rate=<hz> ch=<n> bits=<b> format=<f> name=<n> path=<p> | …` (the Files panel's table); `FILES sort <col> asc|desc` (or `sort none`), `FILES filter <text>`, `FILES select <row>` (makes that row's document current), `FILES expand <row>` / `FILES collapse <row>` (a line `<row>.<ch> channel label=<n> active=<0|1>` follows an expanded file; each file row ends `expanded=<0|1>` before `size=`), `FILES select <row>.<ch>` (channels from 0: makes the file current and edits only that channel), `FILES reveal [row]` (answers the command Reveal would run; it is not run)
//! - `SHORTCUTS` → `OK <command>=<chord>[|<chord>]…` for every command (`-` when it has none)
//! - `SHORTCUT set <command> <chord> [reassign]` → `OK …`, or `ERR conflict: <chord> is already <command>`
//!   (with `reassign` the chord is taken from that command); `SHORTCUT clear <command>`;
//!   `SHORTCUT reset` (the defaults). Each saves the user's key file.
//! - `SHORTCUTSETS` → `OK active=<name|default> sets=<name>|<name>…` (the saved sets; the built-in `default` is not listed)
//! - `SHORTCUTSET save|switch|delete <name>` → `OK …` or `ERR …`: save the current keys as a named set (it becomes
//!   the active one), switch to a set (`default` is the shipped table), delete a set (not `default`). The active set applies at start.
//! - `KEYBOARD <mods>` (`none`, `Ctrl`, `Ctrl+Shift`…) → `OK mods=<mods> keys=<Key>=<command> …` (the visual keyboard's coloured keys)
//! - `DIVIDER drag <left|right|bottom> <dx> <dy>` | `DIVIDER corner <dx> <dy> [left|right]` | `DIVIDER reset <zone>` → the same line as `PANELS` (which also carries `size.left=… size.right=… size.bottom=…`, in points); what dragging a divider, dragging a corner where two meet, and double-clicking a divider do; held to the zone minimum and the window; saved in the settings file
//! - `RECOVERTAKE [index]` → `OK` (repairs the `index`th unfinished take, default 0, and opens it as the document) / `ERR …`; `DISCARDTAKE [index]` deletes it (C032)
//! - `CONVERT rate=44100 channels=1 bits=16 dither=tpdf shaping=light quality=high mix=50,50` or `CONVERT preset=<name>` → `OK`
//!   (Convert Sample Type, in the background; poll `STATE` until `busy=0`; `ERR` for a bad setting)
//! - `INTERPRET <hz>` → `OK` (Interpret Sample Rate: relabel the rate, no resampling)
//! - `MATCH [target=<LUFS>] [tp=<dBTP>] [tol=<LU>] [limit=on|off] [lookahead=<ms>] [release=<ms>] [preset=podcast|broadcast]`
//!   → `OK gain=<dB> limited=<0|1> on_target=<0|1> before=<LUFS> after=<LUFS> true_peak=<dBTP> changed=<0|1>` (Match
//!   Loudness on the whole file as one undoable step, default the podcast preset; runs on the window's thread;
//!   poll `STATE` until `busy=0`, then `LOUDNESS` reads the result back)
//! - `XMP get [<ns>:<prop>]` / `XMP set <ns>:<prop> <value>` → `OK status=<ok|none|malformed> props=<n> …` / `OK <value>` / `OK changed=<0|1>` (`<ns>` is a namespace URI or a prefix such as `dc`; one undo step "Edit Metadata" per set; an empty value removes the property)
//! - `CONVPRESET list` | `CONVPRESET save <name> | <settings>` | `CONVPRESET delete <name>` → `OK …` (sample-type conversion presets)
//! - `PRESET save|load|delete|list <effect|rack> [name]` → `OK …` (effect and Effects Rack presets)
//! - `SETTINGS export <path>` / `SETTINGS import <path>` → `OK …` (the settings as one file; an import is checked whole first, `ERR …` changes nothing)
//! - `PREF reset` → `OK …` (Restore Preference Defaults; the old settings file stays as `settings.txt.reset-N`, never overwritten; custom shortcuts are kept); `PREF show` → `OK session_folder=… source=… saved_session_folder=…`
//! - `ABOUT` → `OK notices_bytes=<n> commit=<sha7>` (opens Help › About)
//! - `HELP shortcuts` → `OK rows=<n>` (opens Help › Keyboard Shortcuts; n is one row per bound chord in the list)
//!
//! Anything else, or an action that fails, answers `ERR <why>`.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

/// One request for the window's thread, with where its answer goes.
pub struct Request {
    pub line: String,
    pub reply: Sender<String>,
}

/// Start listening on `127.0.0.1:<port>` when the environment asks for it. Each request is
/// handed to the window's thread through the returned receiver, and `wake` is called so an
/// idle window looks at it.
pub fn start_from_env(wake: impl Fn() + Send + Sync + 'static) -> Option<Receiver<Request>> {
    let port: u16 = std::env::var("WAVCRAFT_CONTROL_PORT").ok()?.trim().parse().ok()?;
    let token_file = std::env::var_os("WAVCRAFT_CONTROL_TOKEN_FILE")?;
    let token = match token(Path::new(&token_file)) {
        Ok(t) => t,
        Err(e) => {
            log::warn!(target: "wavcraft", "control channel off: the token file {} was refused or could not be made: {e}", Path::new(&token_file).display());
            return None;
        }
    };
    let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, port)) {
        Ok(l) => l,
        Err(e) => {
            log::warn!(target: "wavcraft", "control channel: cannot listen on 127.0.0.1:{port}: {e}");
            return None;
        }
    };
    log::info!(target: "wavcraft", "control channel on 127.0.0.1:{port}");
    let (tx, rx) = channel();
    let wake = std::sync::Arc::new(wake);
    let _ = std::thread::Builder::new().name("control".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            let (tx, token, wake) = (tx.clone(), token.clone(), wake.clone());
            let _ = std::thread::Builder::new().name("control conn".into()).spawn(move || serve(stream, &token, &tx, &*wake));
        }
    });
    Some(rx)
}

/// The token in `path`, or a new one written there (Codex review CX-W4/W5, 2026-10-19):
/// - a new token is 32 bytes from the operating system's CSPRNG as 64 hex digits; no random
///   bytes, no control channel (fail closed);
/// - it is written with exclusive create (never through a link), owner-only: mode 0600 on Unix,
///   an owner-only ACL on Windows (protected, one entry: the SID of this process's user), and the
///   file is removed if that fails;
/// - an existing file is used only when it is a plain file (not a link), only its owner can read
///   it, and it holds at least 64 hex digits. Anything else is refused.
fn token(path: &Path) -> std::io::Result<String> {
    use std::io::{Error, ErrorKind};
    match std::fs::symlink_metadata(path) {
        Ok(meta) => {
            if !meta.file_type().is_file() {
                return Err(Error::new(ErrorKind::InvalidInput, "the token file is a link or not a file; refused"));
            }
            check_private(path, &meta)?;
            let t = std::fs::read_to_string(path)?.trim().to_string();
            if t.len() < 64 || !t.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error::new(ErrorKind::InvalidData, "the token file does not hold a token of 64 hex digits; refused"));
            }
            Ok(t)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            let t = wavcraft_core::random::hex(32)?;
            write_private(path, &t)?;
            Ok(t)
        }
        Err(e) => Err(e),
    }
}

/// Unix: only the owner may read or write it (no group or other bits).
#[cfg(unix)]
fn check_private(_path: &Path, meta: &std::fs::Metadata) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    if meta.permissions().mode() & 0o077 != 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "others can read the token file; refused (make it 0600)"));
    }
    Ok(())
}

/// Windows: an existing token file is used only when its DACL is protected (nothing inherited)
/// and every allow entry is this process's user (by SID). Anything else is refused, as on Unix;
/// it is never repaired, since others may already have read it (the Windows dev machine's check of wavcraft#8).
#[cfg(not(unix))]
fn check_private(path: &Path, _meta: &std::fs::Metadata) -> std::io::Result<()> {
    match crate::win_acl::others_can_read(path)? {
        None => Ok(()),
        Some(why) => Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("others can read the token file ({why}); refused (delete it and a new one is made)"),
        )),
    }
}

#[cfg(unix)]
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
    f.write_all(text.as_bytes())
}

/// Windows: exclusive create, an owner-only DACL before the token goes in; on failure the file goes.
#[cfg(not(unix))]
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Err(e) = crate::win_acl::set_owner_only(path) {
        drop(f);
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    f.write_all(text.as_bytes())
}

fn serve(stream: TcpStream, token: &str, tx: &Sender<Request>, wake: &(dyn Fn() + Send + Sync)) {
    let Ok(mut out) = stream.try_clone() else { return };
    let mut lines = BufReader::new(stream).lines();
    match lines.next() {
        Some(Ok(first)) if first.trim() == format!("TOKEN {token}") => {
            let _ = writeln!(out, "OK");
        }
        _ => {
            log::warn!(target: "wavcraft", "control channel: a connection from {} gave no valid token; closed", out.peer_addr().map_or_else(|_| "?".to_string(), |a| a.to_string()));
            let _ = writeln!(out, "ERR the first line must be TOKEN <token>");
            return;
        }
    }
    for line in lines.map_while(Result::ok) {
        let (reply, answer) = channel();
        if tx.send(Request { line: line.trim().to_string(), reply }).is_err() {
            return;
        }
        wake();
        let Ok(text) = answer.recv() else { return };
        if writeln!(out, "{text}").is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::token;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("wavcraft-token-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_new_token_is_64_hex_digits_in_an_owner_only_file() {
        let dir = scratch("new");
        let path = dir.join("control.token");
        let t = token(&path).unwrap();
        assert_eq!(t.len(), 64);
        assert!(t.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(token(&path).unwrap(), t, "the same file gives the same token");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Codex review CX-W5 (2026-10-19): an existing token file that others can read is refused
    /// (anyone who read it could drive the app), and so is a link.
    #[cfg(unix)]
    #[test]
    fn cx_w5_a_token_file_others_can_read_or_a_link_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("refuse");
        let open = dir.join("open.token");
        std::fs::write(&open, "a".repeat(64)).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(token(&open).is_err(), "world-readable");
        let real = dir.join("real.token");
        std::fs::write(&real, "b".repeat(64)).unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        let link = dir.join("link.token");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(token(&link).is_err(), "a link");
        // A link to nowhere must not be created through either.
        let dangling = dir.join("dangling.token");
        std::os::unix::fs::symlink(dir.join("made-through-link"), &dangling).unwrap();
        assert!(token(&dangling).is_err());
        assert!(!dir.join("made-through-link").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The Windows dev machine's check of wavcraft#8 (2026-10-19): on Windows an existing token file whose ACL
    /// lets others read it (inherited entries, or the Users group) is refused, not repaired.
    #[cfg(windows)]
    #[test]
    fn cx_w5_windows_a_token_file_others_can_read_is_refused() {
        let dir = scratch("win-acl");
        let open = dir.join("open.token");
        std::fs::write(&open, "a".repeat(64)).unwrap();
        // Inherited entries from the folder, plus read for Users (S-1-5-32-545).
        let ok = std::process::Command::new("icacls").arg(&open).args(["/grant", "*S-1-5-32-545:(RX)"]).status().unwrap().success();
        assert!(ok);
        assert!(token(&open).is_err(), "readable by Users: refused");
        assert_eq!(std::fs::read_to_string(&open).unwrap(), "a".repeat(64), "not rewritten");
        // A token this code made is owner-only and is accepted the next time.
        let made = dir.join("made.token");
        let t = token(&made).unwrap();
        assert_eq!(token(&made).unwrap(), t);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Codex review CX-W4: a token too short to be ours (or empty) is refused, not used.
    #[cfg(unix)]
    #[test]
    fn cx_w4_a_short_token_file_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch("short");
        let path = dir.join("short.token");
        std::fs::write(&path, "1234").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(token(&path).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
