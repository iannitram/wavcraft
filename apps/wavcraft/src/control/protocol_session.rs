//! Extended control-channel protocol commands: preferences, export, video, multitrack, and UI.
//!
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
//! - `QUIT` → `OK`, then the window closes; with unsaved changes in any document `ERR …` unless `QUIT discard`; unsaved Multitrack session changes are not checked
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
//! - `UI state|find|click|hover|rclick|click_at|hover_at|rclick_at|key|size|open` → `OK …` (act on the drawn window as a pointer
//!   would, by the text on screen, for scripted captures; see `app/ui_driver.rs`)
//!
//! Anything else, or an action that fails, answers `ERR <why>`.
