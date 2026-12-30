# `docs/code-map.md` & `ROADMAP.md` 2026-12-29 Stage R Waves 126–135 Audit Delta

This companion audit record captures the exact `docs/code-map.md` and Stage R roadmap updates across **Waves 126–135** (`#2184` and `#2185`: `R2.319`–`R2.358`, 40 `crates/core` unit and integration test suites), following merged Trains `#2182` (`7856b213`, Waves 116–120) and `#2183` (`9338214a`, Waves 121–125).

1. **Workspace & Codemap Totals (post-Wave 135)**:
   - Covers **`2,264 / 2,264`** `.rs` files in `crates/` and `apps/` (**`213,494`** lines across 6 workspace packages; **`2,223 / 2,264` = `98.19%`** at `<= 160` lines, **`41`** remaining `> 160` lines), `0` missing paths, `0` ghost rows, `0` file deletions.
   - Per-crate footprint:
     - `crates/core`: **`1,428`** `.rs` files / `125,844` lines / **`1,389` `<= 160L` = `97.27%`** (**`0` non-test production `src/` files `> 160`L remaining** — **100.00%** of non-test production `crates/*` `.rs` files are `<= 160` lines; `39` test files `> 160`L remain, including `crates/core/tests/noise.rs` 299L kept intact per `tools/checks/971-stft-duplicate.sh` and `38` eligible test suites).
     - `apps/wavcraft`: **`717`** `.rs` files / `76,739` lines / **`715` `<= 160L` = `99.72%`** (`app.rs` `18,119`L [`R1.1`–`R1.9`] and Windows-only `#![allow(unsafe_code)]` `win_acl.rs` `177`L remain).
     - `crates/testkit`: **`47`** `.rs` files / `4,049` lines / **`47` `<= 160L` = `100.00%`**.
     - `crates/craft-log`: **`37`** `.rs` files / `3,466` lines / **`37` `<= 160L` = `100.00%`**.
     - `crates/automation`: **`33`** `.rs` files / `3,137` lines / **`33` `<= 160L` = `100.00%`**.
     - `crates/craft-stage`: **`2`** `.rs` files / `259` lines / **`2` `<= 160L` = `100.00%`**.

2. **Waves 126–135 Stacked Train Decompositions (`40` modules -> `117` `.rs` files, max `142` lines, all `<= 160` lines, `535` `#[test]` declarations preserved, Carbon verified `0` defects)**:

| Wave | Step | Module Root | Extracted Submodules (`<= 142` lines each) |
|---|---|---|---|
| **Wave 126** | `R2.319` | `crates/core/tests/shortcuts.rs` | `shortcuts.rs` (123L), `shortcuts/table_checks.rs` (138L) |
| **Wave 126** | `R2.320` | `crates/core/tests/stretch_fit.rs` | `stretch_fit.rs` (57L), `stretch_fit/{duration_stretch,ratio_validation}.rs` (90L, 121L) |
| **Wave 126** | `R2.321` | `crates/core/src/dsp/echo/tests.rs` | `tests.rs` (109L), `tests/{tail_and_edges,timing_and_stereo}.rs` (82L, 74L) |
| **Wave 126** | `R2.322` | `crates/core/tests/jobs.rs` | `jobs.rs` (105L), `jobs/{headroom,runner}.rs` (72L, 92L) |
| **Wave 127** | `R2.323` | `crates/core/tests/xmp.rs` | `xmp.rs` (142L), `xmp/{creation_and_errors,roundtrip}.rs` (61L, 68L) |
| **Wave 127** | `R2.324` | `crates/core/tests/fade_curve.rs` | `fade_curve.rs` (90L), `fade_curve/{drag_pick,in_place}.rs` (74L, 97L) |
| **Wave 127** | `R2.325` | `crates/core/tests/effect_plate.rs` | `effect_plate.rs` (88L), `effect_plate/{response_and_parity,settings_and_mix}.rs` (114L, 65L) |
| **Wave 127** | `R2.326` | `crates/core/tests/speech_leveler.rs` | `speech_leveler.rs` (116L), `speech_leveler/{chunking_and_options,levels_and_limits}.rs` (83L, 67L) |
| **Wave 128** | `R2.327` | `crates/core/tests/record_count_in.rs` | `record_count_in.rs` (36L), `record_count_in/{planning,validation}.rs` (115L, 109L) |
| **Wave 128** | `R2.328` | `crates/core/tests/pitch_presets.rs` | `pitch_presets.rs` (100L), `pitch_presets/{table_and_lookup,validation_and_dsp}.rs` (81L, 78L) |
| **Wave 128** | `R2.329` | `crates/core/tests/ab_compare.rs` | `ab_compare.rs` (69L), `ab_compare/{apply,state}.rs` (65L, 129L) |
| **Wave 128** | `R2.330` | `crates/core/tests/amplify.rs` | `amplify.rs` (78L), `amplify/{headroom_and_routing,params_and_gain}.rs` (91L, 92L) |
| **Wave 129** | `R2.331` | `crates/core/tests/sweep.rs` | `sweep.rs` (63L), `sweep/{journal_and_root,stale_and_locks}.rs` (81L, 111L) |
| **Wave 129** | `R2.332` | `crates/core/tests/multichannel.rs` | `multichannel.rs` (84L), `multichannel/{edits_and_limits,round_trip}.rs` (106L, 70L) |
| **Wave 129** | `R2.333` | `crates/core/tests/e5_repeat_last.rs` | `e5_repeat_last.rs` (60L), `e5_repeat_last/{effects_and_dialog,shortcuts_and_basic}.rs` (97L, 96L) |
| **Wave 129** | `R2.334` | `crates/core/tests/rms_reading.rs` | `rms_reading.rs` (19L), `rms_reading/{levels,meter}.rs` (117L, 112L) |
| **Wave 130** | `R2.335` | `crates/core/tests/phase_correction.rs` | `phase_correction.rs` (103L), `phase_correction/{alignment,tracking_and_boundaries}.rs` (53L, 90L) |
| **Wave 130** | `R2.336` | `crates/core/tests/loudness.rs` | `loudness.rs` (59L), `loudness/{measurement,true_peak_and_range}.rs` (68L, 118L) |
| **Wave 130** | `R2.337` | `crates/core/tests/rms_settings.rs` | `rms_settings.rs` (38L), `rms_settings/{reference_and_dc,scan_with}.rs` (113L, 95L) |
| **Wave 130** | `R2.338` | `crates/core/tests/band_only.rs` | `band_only.rs` (39L), `band_only/{filtering,validation_and_toggle}.rs` (78L, 123L) |
| **Wave 131** | `R2.339` | `crates/core/tests/export_options.rs` | `export_options.rs` (76L), `export_options/{aiff_and_presets,estimates}.rs` (108L, 60L) |
| **Wave 131** | `R2.340` | `crates/core/tests/match_loudness.rs` | `match_loudness.rs` (84L), `match_loudness/{behavior_and_presets,levels_and_limiting}.rs` (88L, 71L) |
| **Wave 131** | `R2.341` | `crates/core/tests/graphic_eq.rs` | `graphic_eq.rs` (96L), `graphic_eq/{chunking_and_actions,frequency_response}.rs` (83L, 65L) |
| **Wave 131** | `R2.342` | `crates/core/tests/stats.rs` | `stats.rs` (70L), `stats/{document_scan,measurements}.rs` (66L, 103L) |
| **Wave 132** | `R2.343` | `crates/core/tests/declip.rs` | `declip.rs` (108L), `declip/{limits_and_actions,scan_and_repair}.rs` (60L, 72L) |
| **Wave 132** | `R2.344` | `crates/core/src/session_file/tests.rs` | `tests.rs` (50L), `tests/{offline_and_errors,round_trip}.rs` (100L, 88L) |
| **Wave 132** | `R2.345` | `crates/core/tests/delete_silence.rs` | `delete_silence.rs` (117L), `delete_silence/{scan_and_delete,undo_and_errors}.rs` (56L, 65L) |
| **Wave 132** | `R2.346` | `crates/core/src/multitrack/clip_ops/tests.rs` | `tests.rs` (34L), `tests/{editing,playback_and_processing}.rs` (97L, 104L) |
| **Wave 133** | `R2.347` | `crates/core/tests/normalize.rs` | `normalize.rs` (98L), `normalize/{options_and_ranges,targets}.rs` (73L, 67L) |
| **Wave 133** | `R2.348` | `crates/core/src/dsp/envelope/tests.rs` | `tests.rs` (6L), `tests/{gain_envelope,piecewise}.rs` (135L, 89L) |
| **Wave 133** | `R2.349` | `crates/core/tests/transcript.rs` | `transcript.rs` (45L), `transcript/{json_and_sidecar,shifts_and_view}.rs` (84L, 105L) |
| **Wave 133** | `R2.350` | `crates/core/tests/l4_3_delete_ranges.rs` | `l4_3_delete_ranges.rs` (102L), `l4_3_delete_ranges/{edge_cases,order_and_edits}.rs` (61L, 72L) |
| **Wave 134** | `R2.351` | `crates/core/tests/dereverb.rs` | `dereverb.rs` (141L), `dereverb/cases.rs` (86L) |
| **Wave 134** | `R2.352` | `crates/core/tests/oneshot_effects.rs` | `oneshot_effects.rs` (92L), `oneshot_effects/{fades_and_params,reverse_and_gain}.rs` (56L, 81L) |
| **Wave 134** | `R2.353` | `crates/core/src/dsp/chorus/chorus_tests.rs` | `chorus_tests.rs` (39L), `chorus_tests/{bounds_and_inputs,lfo_and_voices}.rs` (68L, 119L) |
| **Wave 134** | `R2.354` | `crates/core/tests/mix_paste.rs` | `mix_paste.rs` (76L), `mix_paste/{modes,options_and_blocks}.rs` (82L, 70L) |
| **Wave 135** | `R2.355` | `crates/core/tests/append.rs` | `append.rs` (90L), `append/cases.rs` (134L) |
| **Wave 135** | `R2.356` | `crates/core/src/bundle/tests.rs` | `tests.rs` (28L), `tests/{reset_and_keys,round_trip_and_validation}.rs` (111L, 86L) |
| **Wave 135** | `R2.357` | `crates/core/tests/punch_again.rs` | `punch_again.rs` (27L), `punch_again/{rearm_and_clear,record}.rs` (127L, 68L) |
| **Wave 135** | `R2.358` | `crates/core/src/tempo/tests.rs` | `tests.rs` (8L), `tests/{bpm_and_window,edge_cases}.rs` (102L, 109L) |

3. **Next 20 Hotspots Queued for Waves 136–140 (`R2.359`–`R2.378`, `185`–`206` lines)**:
   - `crates/core/src/peakcache/tests.rs` (206L), `crates/core/tests/automation_shape.rs` (205L), `crates/core/tests/master_mode.rs` (204L), `crates/core/tests/encodings.rs` (203L), `crates/core/src/effects/mastering/mastering_tests.rs` (202L), `crates/core/tests/track_reorder.rs` (201L), `crates/core/tests/dehummer.rs` (199L), `crates/core/tests/peak_modes.rs` (198L), `crates/core/src/view/time_format/tests.rs` (197L), `crates/core/tests/cd.rs` (197L), `crates/core/tests/k5_6_verify_export.rs` (197L), `crates/core/tests/freq_analysis.rs` (195L), `crates/core/tests/match_volume.rs` (195L), `crates/core/tests/history_squash.rs` (193L), `crates/core/tests/transcript_edit.rs` (193L), `crates/core/src/vst3/tests.rs` (191L), `crates/core/tests/effect_params.rs` (188L), `crates/core/tests/take_recovery.rs` (188L), `crates/core/tests/export.rs` (186L), `crates/core/tests/appearance.rs` (185L).

4. **Final 18 Eligible Hotspots Queued for Waves 141–145 (`R2.379`–`R2.396`, `161`–`183` lines)**:
   - `crates/core/tests/clip_guard.rs` (183L), `crates/core/tests/990_autosave_markers.rs` (182L), `crates/core/tests/sessions.rs` (181L), `crates/core/src/dsp/sci_filter/tests.rs` (178L), `crates/core/src/xmp/tests.rs` (178L), `crates/core/src/readout/readout_tests.rs` (177L), `crates/core/tests/eq_graph.rs` (175L), `crates/core/src/transcript/mel/tests.rs` (174L), `crates/core/tests/reverse.rs` (173L), `crates/core/src/record/ring/tests.rs` (172L), `crates/core/tests/clipboards.rs` (168L), `crates/core/tests/diagnostics_panel.rs` (167L), `crates/core/tests/shortcut_sets.rs` (167L), `crates/core/tests/f2_soundcraft_vectors.rs` (166L), `crates/core/src/view/selection/selection_tests.rs` (165L), `crates/core/tests/issue1009_open_into_rate.rs` (164L), `crates/core/tests/g2_noise_reduction.rs` (163L), `crates/core/tests/shortcut_overrides.rs` (161L).
