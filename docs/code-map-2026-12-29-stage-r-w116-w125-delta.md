# `docs/code-map.md` & `ROADMAP.md` 2026-12-29 Stage R Waves 116–125 Audit Delta

This companion audit record captures the exact `docs/code-map.md` and Stage R roadmap updates across **Waves 116–125** (`#2182` and `#2183`: `R1.168`–`R1.174` across `apps/wavcraft/src/`, `R2.286`–`R2.295` across `crates/core/src/`, and `R2.296`–`R2.318` across `crates/core` unit and integration test suites), following the 2026-12-29 Audition 2025 effects parity stack (`#2172`–`#2176`, merged via `#2177`–`#2181` at `25981825`).

1. **Workspace & Codemap Totals (post-Wave 125)**:
   - Covers **`2,187 / 2,187`** `.rs` files in `crates/` and `apps/` (**`212,847`** lines across 6 workspace packages; **`2,106 / 2,187` = `96.30%`** at `<= 160` lines, **`81`** remaining `> 160` lines), `0` missing paths, `0` ghost rows, `0` file deletions.
   - Per-crate footprint:
     - `crates/core`: **`1,351`** `.rs` files / `125,197` lines / **`1,272` `<= 160L` = `94.15%`** (**`0` non-test production `src/` files `> 160`L remaining** — **100.00%** of non-test production `crates/*` `.rs` files are `<= 160` lines; `79` unit/integration test files `> 160`L remain, including `crates/core/tests/noise.rs` kept intact per `tools/checks/971-stft-duplicate.sh`).
     - `apps/wavcraft`: **`717`** `.rs` files / `76,739` lines / **`715` `<= 160L` = `99.72%`** (every `> 160`L file outside `app.rs` `18,119`L [`R1.1`–`R1.9`] and Windows-only `#![allow(unsafe_code)]` `win_acl.rs` `177`L is decomposed to `<= 160`L).
     - `crates/testkit`: **`47`** `.rs` files / `4,049` lines / **`47` `<= 160L` = `100.00%`**.
     - `crates/craft-log`: **`37`** `.rs` files / `3,466` lines / **`37` `<= 160L` = `100.00%`**.
     - `crates/automation`: **`33`** `.rs` files / `3,137` lines / **`33` `<= 160L` = `100.00%`**.
     - `crates/craft-stage`: **`2`** `.rs` files / `259` lines / **`2` `<= 160L` = `100.00%`**.

2. **Waves 116–125 Stacked Train Decompositions (`40` modules -> `101` `.rs` files, max `154` lines, all `<= 160` lines, Carbon verified `0` defects)**:

| Wave | Step | Module Root | Extracted Submodules (`<= 160` lines each) |
|---|---|---|---|
| **Wave 116** | `R1.168` | `apps/wavcraft/src/app/session_prompt/tests.rs` | `tests.rs` (131L), `tests/flow.rs` (96L) |
| **Wave 116** | `R1.169` | `apps/wavcraft/src/effect_bodies/distortion.rs` | `distortion.rs` (109L), `distortion/graph.rs` (107L) |
| **Wave 116** | `R2.286` | `crates/core/src/effects/studio_reverb/tank.rs` | `tank.rs` (98L), `tank/filters.rs` (111L), `tank/tail.rs` (90L) |
| **Wave 116** | `R2.287` | `crates/core/src/effects/dehummer.rs` | `dehummer.rs` (67L), `dehummer/biquad.rs` (86L), `dehummer/runner.rs` (137L) |
| **Wave 117** | `R1.170` | `apps/wavcraft/src/multitrack_ui/session/lifecycle.rs` | `lifecycle.rs` (97L), `lifecycle/session_ops.rs` (95L) |
| **Wave 117** | `R1.171` | `apps/wavcraft/src/effect_bodies/mastering.rs` | `mastering.rs` (98L), `mastering/eq_graph.rs` (95L) |
| **Wave 117** | `R2.288` | `crates/core/src/effects/eq/parametric/presets.rs` | `presets.rs` (83L), `presets/specs_a.rs` (73L), `presets/specs_b.rs` (79L) |
| **Wave 117** | `R2.289` | `crates/core/src/effects/factory_presets/mastering.rs` | `mastering.rs` (12L), `mastering/bank_a.rs` (128L), `mastering/bank_b.rs` (128L) |
| **Wave 118** | `R1.172` | `apps/wavcraft/src/check_panel/run/mod.rs` | `run/mod.rs` (138L), `run/poll.rs` (31L) |
| **Wave 118** | `R1.173` | `apps/wavcraft/src/effect_bodies/fft_filter.rs` | `fft_filter.rs` (53L), `fft_filter/graph.rs` (128L) |
| **Wave 118** | `R2.290` | `crates/core/src/effects/eq/parametric/coeffs.rs` | `coeffs.rs` (125L), `coeffs/design.rs` (108L) |
| **Wave 118** | `R2.291` | `crates/core/src/effects/mastering/eq.rs` | `eq.rs` (77L), `eq/biquad.rs` (68L), `eq/design.rs` (100L) |
| **Wave 119** | `R1.174` | `apps/wavcraft/src/effect_bodies.rs` | `effect_bodies.rs` (118L), `effect_bodies/titles.rs` (51L) |
| **Wave 119** | `R2.292` | `crates/core/src/effects/mastering/reverb.rs` | `reverb.rs` (126L), `reverb/dsp.rs` (113L) |
| **Wave 119** | `R2.293` | `crates/core/src/effects/center_channel/extractor.rs` | `extractor.rs` (154L), `extractor/rule.rs` (67L) |
| **Wave 119** | `R2.296` | `crates/core/tests/filters.rs` | `filters.rs` (94L), `filters/{behavior,peq_ext,response}.rs` (75L, 117L, 80L) |
| **Wave 120** | `R2.294` | `crates/core/src/effects/vocal_enhancer/chain.rs` | `chain.rs` (123L), `chain/modes.rs` (63L) |
| **Wave 120** | `R2.295` | `crates/core/src/check/summary.rs` | `summary.rs` (103L), `summary/tests.rs` (59L) |
| **Wave 120** | `R2.297` | `crates/core/tests/f1_rack_stream.rs` | `f1_rack_stream.rs` (131L), `f1_rack_stream/{filters_dynamics,slots}.rs` (111L, 92L) |
| **Wave 120** | `R2.298` | `crates/core/tests/snap.rs` | `snap.rs` (60L), `snap/{basic,markers,targets}.rs` (125L, 64L, 99L) |
| **Wave 121** | `R2.299` | `crates/core/tests/declick.rs` | `declick.rs` (131L), `declick/{bounds_and_pulses,scan_and_repair}.rs` (110L, 99L) |
| **Wave 121** | `R2.300` | `crates/core/tests/effects.rs` | `effects.rs` (73L), `effects/{first_frame,invert_and_selection}.rs` (146L, 112L) |
| **Wave 121** | `R2.301` | `crates/core/src/mtrecord/tests.rs` | `tests.rs` (125L), `tests/{punch,recorder_io}.rs` (104L, 104L) |
| **Wave 121** | `R2.302` | `crates/core/src/smpte/tests.rs` | `tests.rs` (146L), `tests/custom_cd.rs` (148L) |
| **Wave 122** | `R2.303` | `crates/core/tests/split_to_mono.rs` | `split_to_mono.rs` (72L), `split_to_mono/{playlists_and_errors,split_behavior}.rs` (125L, 132L) |
| **Wave 122** | `R2.304` | `crates/core/tests/dither.rs` | `dither.rs` (101L), `dither/{convert_and_save,dsp_and_shaping}.rs` (123L, 108L) |
| **Wave 122** | `R2.305` | `crates/core/src/io/tests.rs` | `tests.rs` (138L), `tests/wav16.rs` (150L) |
| **Wave 122** | `R2.306` | `crates/core/src/freq_axis/tests.rs` | `tests.rs` (138L), `tests/partial.rs` (150L) |
| **Wave 123** | `R2.307` | `crates/core/tests/transcript_run.rs` | `transcript_run.rs` (74L), `transcript_run/{basic_runs,pauses_and_seams}.rs` (102L, 140L) |
| **Wave 123** | `R2.308` | `crates/core/tests/batch.rs` | `batch.rs` (70L), `batch/{patterns_and_collisions,processing}.rs` (135L, 106L) |
| **Wave 123** | `R2.309` | `crates/core/src/record/tests.rs` | `tests.rs` (142L), `tests/fake_input.rs` (146L) |
| **Wave 123** | `R2.310` | `crates/core/src/view/viewport/tests.rs` | `tests.rs` (143L), `tests/navigator.rs` (138L) |
| **Wave 124** | `R2.311` | `crates/core/tests/video_snap.rs` | `video_snap.rs` (34L), `video_snap/{rates,snapping}.rs` (136L, 135L) |
| **Wave 124** | `R2.312` | `crates/core/tests/convert.rs` | `convert.rs` (81L), `convert/{depth_undo_and_presets,resampling_and_channels}.rs` (128L, 100L) |
| **Wave 124** | `R2.313` | `crates/core/src/markers/tests.rs` | `tests.rs` (137L), `tests/aiff_and_edits.rs` (143L) |
| **Wave 124** | `R2.314` | `crates/core/tests/flac_craft_audio.rs` | `flac_craft_audio.rs` (143L), `flac_craft_audio/md5.rs` (132L) |
| **Wave 125** | `R2.315` | `crates/core/tests/a4_dither.rs` | `a4_dither.rs` (107L), `a4_dither/{quantize_and_save,settings}.rs` (120L, 75L) |
| **Wave 125** | `R2.316` | `crates/core/tests/phase_scope.rs` | `phase_scope.rs` (25L), `phase_scope/{balance_and_mid_side,scope_points}.rs` (123L, 150L) |
| **Wave 125** | `R2.317` | `crates/core/tests/session_notes.rs` | `session_notes.rs` (137L), `session_notes/title_and_json.rs` (136L) |
| **Wave 125** | `R2.318` | `crates/core/tests/recent_sessions.rs` | `recent_sessions.rs` (134L), `recent_sessions/prune_and_json.rs` (137L) |

3. **Next 20 Hotspots Queued for Waves 126–130**:
   - **Core Test Suites (`20` modules, `227`–`254` lines; `0` non-test `crates/*/src/` files `> 160`L remain)**: `crates/core/tests/shortcuts.rs` (254L), `crates/core/tests/stretch_fit.rs` (252L), `crates/core/src/dsp/echo/tests.rs` (251L), `crates/core/tests/jobs.rs` (250L), `crates/core/tests/xmp.rs` (248L), `crates/core/tests/fade_curve.rs` (248L), `crates/core/tests/effect_plate.rs` (248L), `crates/core/tests/speech_leveler.rs` (247L), `crates/core/tests/record_count_in.rs` (245L), `crates/core/tests/pitch_presets.rs` (245L), `crates/core/tests/ab_compare.rs` (245L), `crates/core/tests/amplify.rs` (244L), `crates/core/tests/sweep.rs` (242L), `crates/core/tests/multichannel.rs` (242L), `crates/core/tests/e5_repeat_last.rs` (238L), `crates/core/tests/rms_reading.rs` (235L), `crates/core/tests/phase_correction.rs` (228L), `crates/core/tests/loudness.rs` (228L), `crates/core/tests/rms_settings.rs` (227L), `crates/core/tests/band_only.rs` (227L).
