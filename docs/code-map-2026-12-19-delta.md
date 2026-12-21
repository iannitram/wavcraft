# `docs/code-map.md` & `ROADMAP.md` 2026-12-20 Wave 1–95 Audit Delta (`main` at `9131d8bc`)

This companion audit record captures the exact `docs/code-map.md` and `ROADMAP.md` updates for `main` at `9131d8bc9f34acb264763ee80efb30574362648c` (after merging **80** green Stage-R PRs — **Waves 1–85** `#2091`–`#2096`, `#2099`–`#2127`, plus all 17 standalone splits `#2008`–`#2086` including `#2085`) plus the pushed **Waves 86–95** 10-wave stacked module-decomposition train (`#2128`–`#2132` & `#2134`–`#2138`: `R1.139`–`R1.158` including `R1.15` `effect_bodies.rs`, `R2.195`–`R2.214`):

1. **Workspace & Codemap Totals (at tip of `main` + Wave 95, `train/2026-12-20-w95`)**:
   - `630` top-level codemap rows (`378` in `Files by area` + `252` in `Tests`), covering **`1,719 / 1,719`** `.rs` files in `crates/` and `apps/` (`188,093` lines across 6 workspace crates; **`1,539 / 1,719` = 89.5%** at `<= 160` lines, `180` remaining `> 160` lines), `0` missing paths, `0` ghost rows.
   - Per-crate footprint: `crates/core` (`1,039` `.rs` files / `113,725` lines / `870` `<= 160L` = `83.7%`), `apps/wavcraft` (`577` `.rs` files / `63,947` lines / `574` `<= 160L` = **`99.5%`**, leaving only `app.rs` `17,841`L, `main.rs` `405`L, and Windows-only `win_acl.rs` `177`L), `crates/craft-log` (`37` `.rs` files / `3,453` lines / `37` `<= 160L` = **`100.0%`**), `crates/automation` (`32` `.rs` files / `2,953` lines / `32` `<= 160L` = **`100.0%`**), `crates/testkit` (`32` `.rs` files / `3,756` lines / `24` `<= 160L` = `75.0%`), `crates/craft-stage` (`2` `.rs` files / `259` lines / `2` `<= 160L` = **`100.0%`**).
   - File-table status counts: `225` `present, wired`, `118` `present, core only`, `30` `present, out of v1`, `0` `stub`, `0` `dead code` (`apps/wavcraft/src/reveal.rs` deleted in `R0.5`), and `5` `present`.

2. **80 Merged Green PRs Reflected on `main` (`9131d8bc`)**:
   - **Waves 81–85 Merged (`17/17` Green, Cycle 5)**: `#2122` (`Wave 81`), `#2123` (`Wave 82`), `#2124` (`Wave 83`), `#2125` (`Wave 84`), `#2126` (`Wave 85`), and `#2127` (Wave 85 codemap/roadmap refresh).
   - **19 Merged `17/17` Green PRs (2026-12-20 Cycle 4)**:
     - **Standalone Split**: `#2085` (`R2.133` `effects/compressors/hard_limiter/`).
     - **Waves 65–80 Stacked Train**: `#2103` (`Wave 65`), `#2105`–`#2114` (`Waves 66–75`), `#2116`–`#2120` (`Waves 76–80`).
     - **Docs & Theme Scanner Sync**: `#2115` (Wave 80 codemap/roadmap refresh) and `#2121` (`theme/tests.rs` `ui_sources` split-test directory skip).
   - **55 Previously Merged Green PRs (2026-12-19..20 Cycles 1–3)**:
     - `#2102` (`Wave 64`), `#2099`–`#2101` (`Waves 61–63`), `#2104` (Wave 70 docs), `#2090` (hosted `macos-latest`), `#2098` (`R0.2` UI slice/math guards), `#2097` (`R2.84` `cut_edges/`), `#2096` (Wave 60 docs), `#2091`–`#2095` (Waves 56–60), and 16 standalone splits (`#2008`–`#2010`, `#2017`–`#2021`, `#2047`–`#2050`, `#2051`–`#2053`, `#2062`–`#2079`, `#2080`–`#2084`, `#2086`–`#2088`).

3. **Waves 86–95 Stacked Train Decompositions (Pushed onto `main`: `#2128`–`#2132` & `#2134`–`#2138`, 40 modules → 111 files, max 155 lines, all `<= 160` lines)**:

| Wave / PR | Step | Module Root | Extracted Submodules (`<= 160` lines each) |
|---|---|---|---|
| **Wave 86 (`#2128`)** | `R1.139` (`R1.15`) | `apps/wavcraft/src/effect_bodies.rs` | `effect_bodies.rs` (136L), `effect_bodies/{amplify_norm,compressors,deesser_leveler,delay_echo,dynamics,dynamics_proc,eq_notch,generic,guitar_pitch,modulation,stereo_phase_sci,tests,widgets}.rs` (max 131L) |
| **Wave 86 (`#2128`)** | `R1.140` | `apps/wavcraft/src/c5_space_return_tests.rs` | `c5_space_return_tests.rs` (126L), `c5_space_return_tests/return_on_off.rs` (63L) |
| **Wave 86 (`#2128`)** | `R2.195` | `crates/core/src/effects/noise_reduction.rs` | `noise_reduction.rs` (100L), `noise_reduction/run.rs` (87L) |
| **Wave 86 (`#2128`)** | `R2.196` | `crates/core/src/effects/factory_presets/modulation.rs` | `modulation.rs` (98L), `modulation/suites.rs` (81L) |
| **Wave 87 (`#2129`)** | `R1.141` | `apps/wavcraft/src/n1_parity_tests.rs` | `n1_parity_tests.rs` (120L), `n1_parity_tests/parity.rs` (85L) |
| **Wave 87 (`#2129`)** | `R1.142` | `apps/wavcraft/src/e6_effect_preview_tests.rs` | `e6_effect_preview_tests.rs` (104L), `e6_effect_preview_tests/{lifecycle,switching}.rs` (71L, 60L) |
| **Wave 87 (`#2129`)** | `R2.197` | `crates/core/src/record/recorder.rs` | `recorder.rs` (125L), `recorder/writer_loop.rs` (57L) |
| **Wave 87 (`#2129`)** | `R2.198` | `crates/core/src/document/level.rs` | `level.rs` (84L), `level/builder.rs` (102L) |
| **Wave 88 (`#2130`)** | `R1.143` | `apps/wavcraft/src/issue366_tests.rs` | `issue366_tests.rs` (91L), `issue366_tests/{control_port,control_port_helpers}.rs` (66L, 110L) |
| **Wave 88 (`#2130`)** | `R1.144` | `apps/wavcraft/src/s5_4_wgpu_fallback_tests.rs` | `s5_4_wgpu_fallback_tests.rs` (56L), `s5_4_wgpu_fallback_tests/{selection,logging_and_wiring}.rs` (78L, 128L) |
| **Wave 88 (`#2130`)** | `R2.199` | `crates/core/src/effects/modulation/flanger_effect.rs` | `flanger_effect.rs` (64L), `flanger_effect/run.rs` (111L) |
| **Wave 88 (`#2130`)** | `R2.200` | `crates/core/src/io/wav/open.rs` | `open.rs` (99L), `open/chunks.rs` (87L) |
| **Wave 89 (`#2131`)** | `R1.145` | `apps/wavcraft/src/m1_face_tests.rs` | `m1_face_tests.rs` (94L), `m1_face_tests/{draw,step_bar,record_and_clean,check_and_publish}.rs` (100L, 117L, 111L, 69L) |
| **Wave 89 (`#2131`)** | `R1.146` | `crates/craft-log/src/line.rs` | `line.rs` (127L), `line/tests.rs` (45L) |
| **Wave 89 (`#2131`)** | `R2.201` | `crates/core/src/workspaces/store.rs` | `store.rs` (103L), `store/ops.rs` (78L) |
| **Wave 89 (`#2131`)** | `R2.202` | `crates/core/src/effects/speech_leveler.rs` | `speech_leveler.rs` (78L), `speech_leveler/run.rs` (113L) |
| **Wave 90 (`#2132`)** | `R1.147` | `crates/craft-log/src/report/helpers.rs` | `helpers.rs` (84L), `helpers/run.rs` (96L) |
| **Wave 90 (`#2132`)** | `R1.148` | `crates/automation/tests/mcp_tasks.rs` | `mcp_tasks.rs` (78L), `mcp_tasks/{tasks,checker}.rs` (129L, 25L) |
| **Wave 90 (`#2132`)** | `R2.203` | `crates/core/src/effects/modulation/phaser_effect.rs` | `phaser_effect.rs` (68L), `phaser_effect/run.rs` (111L) |
| **Wave 90 (`#2132`)** | `R2.204` | `crates/core/src/actions/catalog/table.rs` | `table.rs` (102L), `table/view_transport.rs` (100L) |
| **Wave 91 (`#2134`)** | `R1.149` | `crates/craft-log/src/report/mod.rs` | `report/mod.rs` (101L), `report/render.rs` (95L) |
| **Wave 91 (`#2134`)** | `R1.150` | `crates/craft-log/src/cli/tests.rs` | `cli/tests.rs` (29L), `cli/tests/{file_tests,secret_tests}.rs` (155L, 92L) |
| **Wave 91 (`#2134`)** | `R2.205` | `crates/core/src/markers/mod.rs` | `markers/mod.rs` (120L), `markers/{query,edit}.rs` (39L, 144L) |
| **Wave 91 (`#2134`)** | `R2.206` | `crates/core/src/mtrecord/takes.rs` | `takes.rs` (136L), `takes/place.rs` (141L) |
| **Wave 92 (`#2135`)** | `R1.151` | `crates/craft-log/tests/process.rs` | `process.rs` (140L), `process/{cases,secrets}.rs` (103L, 47L) |
| **Wave 92 (`#2135`)** | `R1.152` | `crates/craft-log/src/report/tests.rs` | `report/tests.rs` (7L), `report/tests/{line_cap,privacy_tests,system_tests,report_and_helpers}.rs` (90L, 84L, 59L, 154L) |
| **Wave 92 (`#2135`)** | `R2.207` | `crates/core/src/save/headers/wav.rs` | `wav.rs` (84L), `wav/tests.rs` (121L) |
| **Wave 92 (`#2135`)** | `R2.208` | `crates/core/src/effects/oneshot.rs` | `oneshot.rs` (50L), `oneshot/{fade,gain}.rs` (66L, 114L) |
| **Wave 93 (`#2136`)** | `R1.153` | `crates/testkit/src/wav.rs` | `wav.rs` (109L), `wav/helpers.rs` (97L) |
| **Wave 93 (`#2136`)** | `R1.154` | `crates/automation/tests/mcp.rs` | `mcp.rs` (74L), `mcp/calls.rs` (97L) |
| **Wave 93 (`#2136`)** | `R2.209` | `crates/core/src/transcript/run.rs` | `run.rs` (131L), `run/whisper.rs` (74L) |
| **Wave 93 (`#2136`)** | `R2.210` | `crates/core/src/effects/factory_presets/eq/geq_30.rs` | `geq_30.rs` (28L), `geq_30/bands.rs` (127L) |
| **Wave 94 (`#2137`)** | `R1.155` | `crates/automation/examples/headless_window_parity.rs` | `headless_window_parity.rs` (134L), `headless_window_parity/io.rs` (62L) |
| **Wave 94 (`#2137`)** | `R1.156` | `crates/automation/tests/script.rs` | `script.rs` (69L), `script/{parse,run}.rs` (50L, 138L) |
| **Wave 94 (`#2137`)** | `R2.211` | `crates/core/src/settings/video.rs` | `video.rs` (102L), `video/io.rs` (100L) |
| **Wave 94 (`#2137`)** | `R2.212` | `crates/core/src/doc/rec_edit.rs` | `rec_edit.rs` (143L), `rec_edit/apply.rs` (61L) |
| **Wave 95 (`#2138`)** | `R1.157` | `crates/automation/examples/ten_tasks.rs` | `ten_tasks.rs` (119L), `ten_tasks/{runner,checker}.rs` (121L, 74L) |
| **Wave 95 (`#2138`)** | `R1.158` | `crates/automation/tests/headless.rs` | `headless.rs` (94L), `headless/{core,effects,save_formats,save_options}.rs` (105L, 107L, 95L, 81L) |
| **Wave 95 (`#2138`)** | `R2.213` | `crates/core/src/freq_axis/axis.rs` | `axis.rs` (145L), `axis/nav.rs` (61L) |
| **Wave 95 (`#2138`)** | `R2.214` | `crates/core/src/effects/amplify.rs` | `amplify.rs` (132L), `amplify/tests.rs` (67L) |
