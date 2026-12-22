# `docs/code-map.md` & `ROADMAP.md` 2026-12-20 Wave 1–115 Audit Delta

This companion audit record captures the exact `docs/code-map.md` and `ROADMAP.md` updates through **Waves 1–115** (`R1.10`–`R1.167` including `R1.15` `effect_bodies.rs` and `R1.159` `apps/wavcraft/src/main.rs`; `R2.1`–`R2.285` including `R2.6` / `R2.215` `crates/core/src/multitrack.rs`):

1. **Workspace & Codemap Totals (at tip of Wave 115, `train/2026-12-20-w115`)**:
   - `632` top-level codemap rows (`380` in `Files by area` + `252` in `Tests`), covering **`1,914 / 1,914`** `.rs` files in `crates/` and `apps/` (`189,972` lines across 6 workspace crates; **`1,814 / 1,914` = 94.78%** at `<= 160` lines, `100` remaining `> 160` lines), `0` missing paths, `0` ghost rows.
   - Per-crate footprint:
     - `crates/core`: **`1,215`** `.rs` files / `115,367` lines / **`1,117` `<= 160L` = `91.93%`** (**`0` non-test production `src/` files `> 160`L remaining**; only `98` unit/integration test files `> 160`L remain).
     - `apps/wavcraft`: **`582`** `.rs` files / `63,978` lines / **`580` `<= 160L` = `99.66%`** (leaving only `app.rs` `17,841`L and Windows-only `#![allow(unsafe_code)]` `win_acl.rs` `177`L).
     - `crates/testkit`: **`46`** `.rs` files / `3,962` lines / **`46` `<= 160L` = `100.00%`**.
     - `crates/craft-log`: **`37`** `.rs` files / `3,453` lines / **`37` `<= 160L` = `100.00%`**.
     - `crates/automation`: **`32`** `.rs` files / `2,953` lines / **`32` `<= 160L` = `100.00%`**.
     - `crates/craft-stage`: **`2`** `.rs` files / `259` lines / **`2` `<= 160L` = `100.00%`**.
   - File-table status counts: `226` `present, wired`, `119` `present, core only`, `27` `present, out of v1`, `0` `stub`, `0` `dead code` (`apps/wavcraft/src/reveal.rs` deleted in `R0.5` and removed from `docs/code-map.md`), `5` `present`, and `3` 2-cell `control/` sub-rows.

2. **Merged & In-Flight Stage-R PR Ledger**:
   - **Waves 1–95 (`91` Stage-R PRs merged through `bf66d272`)**: `#2008`–`#2088`, `#2090`–`#2098`, `#2099`–`#2138` (including `R1.15` `effect_bodies.rs` and `100%` `<= 160`L across `craft-log` and `wavcraft-automation`).
   - **Waves 96–100 (`train/2026-12-20-w96` .. `w100`, 20 modules → 64 files, max 141L, Carbon-1 verified 0 defects)**: `R1.159`–`R1.167` (`apps/wavcraft/src/main.rs` + `100%` `<= 160`L across `crates/testkit`), `R2.215`–`R2.225` (including `R2.6` `crates/core/src/multitrack.rs` 1,251L → 127L root + 11 `<= 136`L submodules).
   - **Waves 101–105 (`train/2026-12-20-w101` .. `w105`, 20 modules → 86 files, max 144L, Carbon-2 verified 0 defects)**: `R2.226`–`R2.245` (10 largest `crates/core` integration/unit test monoliths `edits`, `actions`, `settings`, `save`, `episode_check`, `episode_check_fix`, `store_and_doc`, `ruler`, `autosave`, `spectrogram/tests`, plus 10 `crates/core/src/` production modules).
   - **Waves 106–115 (`train/2026-12-20-w106` .. `w115`, 40 modules → 125 files, max 152L, Carbon-3 verified 0 remaining defects)**: `R2.246`–`R2.285` (all `23` remaining `> 160`L non-test `crates/core/src/` production modules + top `17` `crates/core` test suites, bringing **100% of non-test production `crates/*` `.rs` code to `<= 160` lines**).

3. **Waves 96–105 Stacked Train Decompositions (40 modules → 150 files, max 144 lines, all `<= 160` lines)**:

| Wave | Step | Module Root | Extracted Submodules (`<= 160` lines each) |
|---|---|---|---|
| **Wave 96** | `R1.159` | `apps/wavcraft/src/main.rs` | `main.rs` (141L), `main_boot/{cli_run,graphics,headless,window,tests}.rs` (81L, 44L, 85L, 56L, 29L) |
| **Wave 96** | `R1.160` | `crates/testkit/tests/open.rs` | `open.rs` (130L), `open/{damaged,encodings,layouts,streams_and_cancel}.rs` (77L, 73L, 128L, 101L) |
| **Wave 96** | `R2.215` (`R2.6`) | `crates/core/src/multitrack.rs` | `multitrack.rs` (127L), `multitrack/{tracks,buses_mixer,clip_queries,clip_types,session_state,markers,session_tests,clip_import_tests,format_master_tests,render_source_tests,types_markers_tests}.rs` (max 136L) |
| **Wave 96** | `R2.216` | `crates/core/src/metronome.rs` | `metronome.rs` (119L), `metronome/tests.rs` (73L) |
| **Wave 97** | `R1.161` | `crates/testkit/tests/hostile.rs` | `hostile.rs` (100L), `hostile/{headers,session_folder}.rs` (96L, 84L) |
| **Wave 97** | `R1.162` | `crates/testkit/tests/formats.rs` | `formats.rs` (100L), `formats/{containers,raw_import}.rs` (75L, 79L) |
| **Wave 97** | `R2.217` | `crates/core/src/effects/analog_delay.rs` | `analog_delay.rs` (78L), `analog_delay/run.rs` (119L) |
| **Wave 97** | `R2.218` | `crates/core/src/effects/dereverb.rs` | `dereverb.rs` (92L), `dereverb/run.rs` (116L) |
| **Wave 98** | `R1.163` | `crates/testkit/tests/edits.rs` | `edits.rs` (52L), `edits/{channels_and_long,ramp}.rs` (119L, 75L) |
| **Wave 98** | `R1.164` | `crates/testkit/tests/kit.rs` | `kit.rs` (123L), `kit/signals.rs` (95L) |
| **Wave 98** | `R2.219` | `crates/core/src/autosave/writer.rs` | `writer.rs` (138L), `writer/worker.rs` (66L) |
| **Wave 98** | `R2.220` | `crates/core/src/effects/chorus_flanger.rs` | `chorus_flanger.rs` (61L), `chorus_flanger/run.rs` (135L) |
| **Wave 99** | `R1.165` | `crates/testkit/src/bin/wavcraft-store-bench/main.rs` | `main.rs` (129L), `reads.rs` (90L) |
| **Wave 99** | `R1.166` | `crates/testkit/src/bin/wavcraft-bench/main.rs` | `main.rs` (93L), `measures.rs` (100L) |
| **Wave 99** | `R2.221` | `crates/core/src/doc/channel.rs` | `channel.rs` (140L), `channel/piece.rs` (61L) |
| **Wave 99** | `R2.222` | `crates/core/src/diagnostics/mod.rs` | `diagnostics/mod.rs` (129L), `diagnostics/tool.rs` (66L) |
| **Wave 100** | `R1.167` | `crates/testkit/tests/space.rs` | `space.rs` (119L), `space/refusal.rs` (63L) |
| **Wave 100** | `R2.223` | `crates/core/src/panels/tests.rs` | `tests.rs` (104L), `tests/{codec,dividers,floating,layout,monitors_menu}.rs` (max 116L) |
| **Wave 100** | `R2.224` | `crates/core/src/jobs.rs` | `jobs.rs` (83L), `jobs/spawn.rs` (114L) |
| **Wave 100** | `R2.225` | `crates/core/src/diagnostics/declick/repair.rs` | `repair.rs` (136L), `repair/solver.rs` (57L) |
| **Wave 101** | `R2.226` | `crates/core/tests/edits.rs` | `edits.rs` (127L), `edits/{boundary_cases,crossfades,history_cap,history_steps,labels,model,one_channel,paste_channels,places,random_model,replace_stream}.rs` (max 144L) |
| **Wave 101** | `R2.227` | `crates/core/tests/actions.rs` | `actions.rs` (103L), `actions/{basic_edits,channels_and_select,insert_file,markers_edits,markers_manage,navigation_and_repeat,zero_crossings,zoom_and_tooltips}.rs` (max 142L) |
| **Wave 101** | `R2.236` | `crates/core/src/effects/scientific_filter/design.rs` | `design.rs` (101L), `design/transform.rs` (110L) |
| **Wave 101** | `R2.241` | `crates/core/src/doc/state.rs` | `state.rs` (125L), `state/derived.rs` (73L) |
| **Wave 102** | `R2.228` | `crates/core/tests/settings.rs` | `settings.rs` (43L), `settings/{autosave_and_metadata,f83_preferences,folder_hex,panels_and_file,playback_and_input,session_folder,view_and_ui}.rs` (max 130L) |
| **Wave 102** | `R2.229` | `crates/core/tests/save.rs` | `save.rs` (84L), `save/{aiff_and_flac,atomic_and_temps,markers,rf64_and_options,wav_roundtrip}.rs` (max 140L) |
| **Wave 102** | `R2.237` | `crates/core/src/shortcuts/keymap.rs` | `keymap.rs` (122L), `keymap/edit.rs` (72L) |
| **Wave 102** | `R2.242` | `crates/core/src/playlist.rs` | `playlist.rs` (105L), `playlist/tests.rs` (77L) |
| **Wave 103** | `R2.230` | `crates/core/tests/episode_check.rs` | `episode_check.rs` (110L), `episode_check/{drift_hum_plosive,every_fault,planted_faults,progress_and_cancel}.rs` (max 127L) |
| **Wave 103** | `R2.231` | `crates/core/tests/episode_check_fix.rs` | `episode_check_fix.rs` (104L), `episode_check_fix/{apply_all,clipping_chain,fixtures,stale_and_cancel,true_peak}.rs` (max 142L) |
| **Wave 103** | `R2.238` | `crates/core/src/settings/cli_kv/set.rs` | `set.rs` (108L), `set/ui_and_system.rs` (91L) |
| **Wave 103** | `R2.243` | `crates/core/src/dsp/doppler.rs` | `doppler.rs` (67L), `doppler/tests.rs` (116L) |
| **Wave 104** | `R2.232` | `crates/core/tests/store_and_doc.rs` | `store_and_doc.rs` (120L), `store_and_doc/{blocks_and_concurrency,cache,packs_and_sessions,piece_table}.rs` (max 126L) |
| **Wave 104** | `R2.233` | `crates/core/tests/ruler.rs` | `ruler.rs` (114L), `ruler/{format_labels,nice_step,ticks,validation}.rs` (max 119L) |
| **Wave 104** | `R2.239` | `crates/core/src/meta/source_link.rs` | `source_link.rs` (97L), `source_link/codec.rs` (91L) |
| **Wave 104** | `R2.244` | `crates/core/src/actions/editor/menu.rs` | `menu.rs` (135L), `menu/label.rs` (53L) |
| **Wave 105** | `R2.234` | `crates/core/tests/autosave.rs` | `autosave.rs` (122L), `autosave/{autosaver,rates_and_extras,recovery,safety}.rs` (max 109L) |
| **Wave 105** | `R2.235` | `crates/core/src/spectrogram/tests.rs` | `tests.rs` (87L), `tests/{grid_and_bounds,overview,params_and_windows,zoom_and_bands}.rs` (max 115L) |
| **Wave 105** | `R2.240` | `crates/core/src/io/symphonia/decode.rs` | `decode.rs` (85L), `decode/stream.rs` (133L) |
| **Wave 105** | `R2.245` | `crates/core/src/actions/editor/mod.rs` | `editor/mod.rs` (112L), `editor/ops.rs` (81L) |
| **Wave 106** | `R2.246` | `crates/core/tests/session_properties.rs` | `session_properties.rs` (39L), `session_properties/{bit_depth,holds_audio,name_and_tempo,sample_rate,time_signature}.rs` (max 99L) |
| **Wave 106** | `R2.247` | `crates/core/src/transport/tests.rs` | `tests.rs` (18L), `tests/{play_order,request_and_view,seek_and_plan,shuttle_and_scrub}.rs` (max 136L) |
| **Wave 106** | `R2.248` | `crates/core/src/stats/types.rs` | `types.rs` (143L), `types/rms.rs` (49L) |
| **Wave 106** | `R2.249` | `crates/core/src/transcript/align/warp.rs` | `warp.rs` (126L), `warp/dtw.rs` (56L) |
| **Wave 107** | `R2.250` | `crates/core/tests/track_info.rs` | `track_info.rs` (34L), `track_info/{notes_text,palette_and_hex,track_color,track_notes}.rs` (max 113L) |
| **Wave 107** | `R2.251` | `crates/core/tests/chunks.rs` | `chunks.rs` (10L), `chunks/{bext_and_edit,helpers,ixml_and_info,save_roundtrip}.rs` (max 140L) |
| **Wave 107** | `R2.252` | `crates/core/src/batch_cli.rs` | `batch_cli.rs` (140L), `batch_cli/text.rs` (43L) |
| **Wave 107** | `R2.253` | `crates/core/src/snap.rs` | `snap.rs` (120L), `snap/ruler.rs` (63L) |
| **Wave 108** | `R2.254` | `crates/core/tests/transcript_state.rs` | `transcript_state.rs` (81L), `transcript_state/{edits_and_undo,preservation_and_errors,shifts,shifts_edge_cases}.rs` (max 108L) |
| **Wave 108** | `R2.255` | `crates/core/tests/timeline_view.rs` | `timeline_view.rs` (26L), `timeline_view/{fit_and_bounds,scroll_and_clamp,vertical_and_coords,zoom_horizontal}.rs` (max 129L) |
| **Wave 108** | `R2.256` | `crates/core/src/effects/normalize.rs` | `normalize.rs` (134L), `normalize/tests.rs` (50L) |
| **Wave 108** | `R2.257` | `crates/core/src/keyboard.rs` | `keyboard.rs` (62L), `keyboard/layout.rs` (122L) |
| **Wave 109** | `R2.258` | `crates/core/tests/multitrack_prefs.rs` | `multitrack_prefs.rs` (49L), `multitrack_prefs/{file_io,keys_and_bounds,parse_and_merge,validation_and_color}.rs` (max 113L) |
| **Wave 109** | `R2.259` | `crates/core/tests/effect_reverb_delay.rs` | `effect_reverb_delay.rs` (10L), `effect_reverb_delay/{delay_and_reverb,echo_and_modulation,helpers,streams_and_guitar}.rs` (max 137L) |
| **Wave 109** | `R2.260` | `crates/core/src/record/writer.rs` | `writer.rs` (127L), `writer/naming.rs` (63L) |
| **Wave 109** | `R2.261` | `crates/core/src/analysis/freq/scan.rs` | `scan.rs` (127L), `scan/fft.rs` (55L) |
| **Wave 110** | `R2.262` | `crates/core/tests/cd_fade.rs` | `cd_fade.rs` (71L), `cd_fade/{apply_fades,fade_params_and_fit,track_starts}.rs` (max 130L) |
| **Wave 110** | `R2.263` | `crates/core/tests/video_prefs.rs` | `video_prefs.rs` (36L), `video_prefs/{constants_and_corners,load_from,serialize_and_settings,validation}.rs` (max 102L) |
| **Wave 110** | `R2.264` | `crates/core/src/effects/factory_presets/filters/notch.rs` | `notch.rs` (40L), `notch/data.rs` (85L) |
| **Wave 110** | `R2.265` | `crates/core/src/multitrack/track_height.rs` | `track_height.rs` (57L), `track_height/tests.rs` (118L) |
| **Wave 111** | `R2.266` | `crates/core/src/document/tests.rs` | `tests.rs` (39L), `tests/{edits,open_props,peaks,zoom}.rs` (max 98L) |
| **Wave 111** | `R2.267` | `crates/core/tests/dynamics.rs` | `dynamics.rs` (95L), `dynamics/{chunking_and_edges,curve_and_gain,routing_and_limits}.rs` (max 137L) |
| **Wave 111** | `R2.268` | `crates/core/src/sesx/xml_read/session.rs` | `session.rs` (50L), `session/events.rs` (123L) |
| **Wave 111** | `R2.269` | `crates/core/src/settings/session_dir.rs` | `session_dir.rs` (110L), `session_dir/tests.rs` (66L) |
| **Wave 112** | `R2.270` | `crates/core/tests/rec_edit.rs` | `rec_edit.rs` (94L), `rec_edit/{history_and_errors,latency,modes}.rs` (max 107L) |
| **Wave 112** | `R2.271` | `crates/core/tests/incremental_overviews.rs` | `incremental_overviews.rs` (109L), `incremental_overviews/{bounded_reads,history_and_undo,suffix_and_spans}.rs` (max 119L) |
| **Wave 112** | `R2.272` | `crates/core/src/autosave/codec/decode.rs` | `decode.rs` (78L), `decode/records.rs` (115L) |
| **Wave 112** | `R2.273` | `crates/core/src/channels.rs` | `channels.rs` (123L), `channels/tests.rs` (52L) |
| **Wave 113** | `R2.274` | `crates/core/tests/save_mp3.rs` | `save_mp3.rs` (76L), `save_mp3/{encode_roundtrip,estimate,resample_and_mono}.rs` (max 122L) |
| **Wave 113** | `R2.275` | `crates/core/tests/batch_cli.rs` | `batch_cli.rs` (37L), `batch_cli/{errors,parsing,steps_and_jobs}.rs` (max 130L) |
| **Wave 113** | `R2.276` | `crates/core/src/strip_eq.rs` | `strip_eq.rs` (98L), `strip_eq/tests.rs` (76L) |
| **Wave 113** | `R2.277` | `crates/core/src/levels/rms.rs` | `rms.rs` (111L), `rms/levels.rs` (68L) |
| **Wave 114** | `R2.278` | `crates/core/tests/source_link.rs` | `source_link.rs` (41L), `source_link/{metadata_io,new_and_encode,parse}.rs` (max 109L) |
| **Wave 114** | `R2.279` | `crates/core/src/effects/factory_presets/dynamics/multiband.rs` | `multiband.rs` (22L), `multiband/table.rs` (152L) |
| **Wave 114** | `R2.280` | `crates/core/src/sesx/open/media.rs` | `media.rs` (129L), `media/locate.rs` (55L) |
| **Wave 114** | `R2.281` | `crates/core/src/document/peaks/build.rs` | `build.rs` (104L), `build/helpers.rs` (116L) |
| **Wave 115** | `R2.282` | `crates/core/src/settings/io/serialize.rs` | `serialize.rs` (89L), `serialize/sections.rs` (90L) |
| **Wave 115** | `R2.283` | `crates/core/src/panels/layout/mod.rs` | `layout/mod.rs` (140L), `layout/maximize.rs` (33L) |
| **Wave 115** | `R2.284` | `crates/core/src/multitrack/clip_ops/groups.rs` | `groups.rs` (118L), `groups/timing.rs` (61L) |
| **Wave 115** | `R2.285` | `crates/core/src/save/headers/plain.rs` | `plain.rs` (97L), `plain/tests.rs` (68L) |

4. **Next 20 Hotspots Queued for Waves 116–120**:
   - **Core Test Suites (20 modules, `259`–`317` lines; `0` non-test `crates/*/src/` files `> 160`L remain)**: `crates/core/tests/snap.rs` (317L), `crates/core/tests/declick.rs` (316L), `crates/core/tests/f1_rack_stream.rs` (314L), `crates/core/tests/effects.rs` (311L), `crates/core/tests/split_to_mono.rs` (310L), `crates/core/src/mtrecord/tests.rs` (308L), `crates/core/tests/dither.rs` (307L), `crates/core/tests/filters.rs` (300L), `crates/core/tests/transcript_run.rs` (299L), `crates/core/tests/video_snap.rs` (293L), `crates/core/tests/convert.rs` (287L), `crates/core/tests/a4_dither.rs` (286L), `crates/core/src/smpte/tests.rs` (285L), `crates/core/tests/phase_scope.rs` (285L), `crates/core/src/io/tests.rs` (280L), `crates/core/src/freq_axis/tests.rs` (278L), `crates/core/src/record/tests.rs` (276L), `crates/core/src/view/viewport/tests.rs` (273L), `crates/core/tests/recent_sessions.rs` (261L), `crates/core/tests/session_notes.rs` (259L). *(Note: `crates/core/tests/noise.rs` 296L keeps its STFT test symbols in root per `tools/checks/971-stft-duplicate.sh`.)*
