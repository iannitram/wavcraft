# `docs/code-map.md` & `ROADMAP.md` 2026-12-20 Wave 1–90 Audit Delta (`main` at `9131d8bc`)

This companion audit record captures the exact `docs/code-map.md` and `ROADMAP.md` updates for `main` at `9131d8bc62332135a4b882a6f7f563844cb61909` (after merging **80** green Stage-R PRs — **Waves 1–85** `#2091`–`#2096`, `#2099`–`#2127`, plus all 17 standalone splits `#2008`–`#2086` including `#2085`) plus the pushed **Waves 86–90** stacked module-decomposition train (`#2128`–`#2132`: `R1.139`–`R1.148` including `R1.15` `effect_bodies.rs`, `R2.195`–`R2.204`):

1. **Workspace & Codemap Totals (at tip of `main` + Wave 90, `train/2026-12-20-w90`)**:
   - `630` top-level codemap rows (`378` in `Files by area` + `252` in `Tests`), covering **`1,687 / 1,687`** `.rs` files in `crates/` and `apps/` (`187,806` lines across 6 workspace crates; **`1,487 / 1,687` = 88.1%** at `<= 160` lines, `200` remaining `> 160` lines), `0` missing paths, `0` ghost rows.
   - Per-crate footprint: `crates/core` (`1,027` `.rs` files / `113,631` lines / `848` `<= 160L` = `82.6%`), `apps/wavcraft` (`577` `.rs` files / `63,947` lines / `574` `<= 160L` = **`99.5%`**, leaving only `app.rs` `17,841`L, `main.rs` `405`L, and Windows-only `win_acl.rs` `177`L), `crates/testkit` (`31` `.rs` files / `3,730` lines / `22` `<= 160L`), `crates/craft-log` (`28` `.rs` files / `3,378` lines / `24` `<= 160L` = `85.7%`), `crates/automation` (`22` `.rs` files / `2,861` lines / `17` `<= 160L` = `77.3%`), `crates/craft-stage` (`2` `.rs` files / `259` lines / `2` `<= 160L` = **`100%`**).
   - File-table status counts: `225` `present, wired`, `118` `present, core only`, `30` `present, out of v1`, `0` `stub`, `0` `dead code` (`apps/wavcraft/src/reveal.rs` deleted in `R0.5`), and `5` `present`.

2. **80 Merged Green PRs Reflected on `main` (`9131d8bc`)**:
   - **Waves 81–85 Merged (`17/17` Green, Cycle 5)**: `#2122` (`Wave 81`), `#2123` (`Wave 82`), `#2124` (`Wave 83`), `#2125` (`Wave 84`), `#2126` (`Wave 85`), and `#2127` (Wave 85 codemap/roadmap refresh).
   - **19 Merged `17/17` Green PRs (2026-12-20 Cycle 4)**:
     - **Standalone Split**: `#2085` (`R2.133` `effects/compressors/hard_limiter/`).
     - **Waves 65–80 Stacked Train**: `#2103` (`Wave 65`), `#2105`–`#2114` (`Waves 66–75`), `#2116`–`#2120` (`Waves 76–80`).
     - **Docs & Theme Scanner Sync**: `#2115` (Wave 80 codemap/roadmap refresh) and `#2121` (`theme/tests.rs` `ui_sources` split-test directory skip).
   - **55 Previously Merged Green PRs (2026-12-19..20 Cycles 1–3)**:
     - `#2102` (`Wave 64`), `#2099`–`#2101` (`Waves 61–63`), `#2104` (Wave 70 docs), `#2090` (hosted `macos-latest`), `#2098` (`R0.2` UI slice/math guards), `#2097` (`R2.84` `cut_edges/`), `#2096` (Wave 60 docs), `#2091`–`#2095` (Waves 56–60), and 16 standalone splits (`#2008`–`#2010`, `#2017`–`#2021`, `#2047`–`#2050`, `#2051`–`#2053`, `#2062`–`#2079`, `#2080`–`#2084`, `#2086`–`#2088`).

3. **Waves 86–90 Stacked Train Decompositions (Pushed onto `main`: `#2128`–`#2132`, 20 modules → 59 files, max 136 lines, all `<= 160` lines)**:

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

4. **Active Waves 91–95 Swarm (`train/2026-12-20-w91` .. `train/2026-12-20-w95`, 20 modules completing 100% `<= 160`L across `craft-log` & `wavcraft-automation`)**:
   - **Wave 91**: `R1.149` (`crates/craft-log/src/report/mod.rs`), `R1.150` (`crates/craft-log/src/cli/tests.rs`), `R2.205` (`markers/mod.rs`), `R2.206` (`mtrecord/takes.rs`)
   - **Wave 92**: `R1.151` (`crates/craft-log/tests/process.rs`), `R1.152` (`crates/craft-log/src/report/tests.rs`), `R2.207` (`save/headers/wav.rs`), `R2.208` (`effects/oneshot.rs`)
   - **Wave 93**: `R1.153` (`crates/testkit/src/wav.rs`), `R1.154` (`crates/automation/tests/mcp.rs`), `R2.209` (`transcript/run.rs`), `R2.210` (`effects/factory_presets/eq/geq_30.rs`)
   - **Wave 94**: `R1.155` (`crates/automation/examples/headless_window_parity.rs`), `R1.156` (`crates/automation/tests/script.rs`), `R2.211` (`settings/video.rs`), `R2.212` (`doc/rec_edit.rs`)
   - **Wave 95**: `R1.157` (`crates/automation/examples/ten_tasks.rs`), `R1.158` (`crates/automation/tests/headless.rs`), `R2.213` (`freq_axis/axis.rs`), `R2.214` (`effects/amplify.rs`)
