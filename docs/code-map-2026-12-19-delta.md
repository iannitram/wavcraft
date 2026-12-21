# `docs/code-map.md` & `ROADMAP.md` 2026-12-20 Wave 1–85 Audit Delta (`main` at `bf6e3e65`)

This companion audit record captures the exact `docs/code-map.md` and `ROADMAP.md` updates for `main` at `bf6e3e656bc014a55399aa19995edc931b81772d` (after merging **74** green Stage-R PRs — **Waves 1–80** `#2091`–`#2096`, `#2099`–`#2121`, plus all 17 standalone splits `#2008`–`#2086` including `#2085`) plus the pushed **Waves 81–85** stacked module-decomposition train (`#2122`–`#2126`: `R1.129`–`R1.138`, `R2.185`–`R2.194`):

1. **Workspace & Codemap Totals (at tip of `main` + Wave 85, `train/2026-12-20-w85`)**:
   - `630` top-level codemap rows (`378` in `Files by area` + `252` in `Tests`), covering **`1,648 / 1,648`** `.rs` files in `crates/` and `apps/` (`187,457` lines across 6 workspace crates; **`1,428 / 1,648` = 86.7%** at `<= 160` lines, `220` remaining `> 160` lines), `0` missing paths, `0` ghost rows.
   - Per-crate footprint: `crates/core` (`1,017` `.rs` files / `113,434` lines / `828` `<= 160L`), `apps/wavcraft` (`552` `.rs` files / `63,819` lines / `542` `<= 160L` = **`98.2%`**), `crates/testkit` (`31` `.rs` files / `3,730` lines / `22` `<= 160L`), `crates/craft-log` (`26` `.rs` files / `3,369` lines / `20` `<= 160L`), `crates/automation` (`20` `.rs` files / `2,846` lines / `14` `<= 160L`), `crates/craft-stage` (`2` `.rs` files / `259` lines / `2` `<= 160L` = **`100%`**).
   - File-table status counts: `225` `present, wired`, `118` `present, core only`, `30` `present, out of v1`, `0` `stub`, `0` `dead code` (`apps/wavcraft/src/reveal.rs` deleted in `R0.5`), and `5` `present`.

2. **74 Merged Green PRs Reflected on `main` (`bf6e3e65`)**:
   - **19 Merged `17/17` Green PRs (2026-12-20 Cycle 4)**:
     - **Standalone Split**: `#2085` (`R2.133` `effects/compressors/hard_limiter/`).
     - **Waves 65–80 Stacked Train**: `#2103` (`Wave 65`), `#2105` (`Wave 66`), `#2106` (`Wave 67`), `#2107` (`Wave 68`), `#2108` (`Wave 69`), `#2109` (`Wave 70`), `#2110` (`Wave 71`), `#2111` (`Wave 72`), `#2112` (`Wave 73`), `#2113` (`Wave 74`), `#2114` (`Wave 75`), `#2116` (`Wave 76`), `#2117` (`Wave 77`), `#2118` (`Wave 78`), `#2119` (`Wave 79`), `#2120` (`Wave 80`).
     - **Docs & Theme Scanner Sync**: `#2115` (Wave 80 codemap/roadmap refresh) and `#2121` (`theme/tests.rs` `ui_sources` split-test directory skip).
   - **55 Previously Merged Green PRs (2026-12-19..20 Cycles 1–3)**:
     - `#2102` (`Wave 64`), `#2099`–`#2101` (`Waves 61–63`), `#2104` (Wave 70 docs), `#2090` (hosted `macos-latest`), `#2098` (`R0.2` UI slice/math guards), `#2097` (`R2.84` `cut_edges/`), `#2096` (Wave 60 docs), `#2091`–`#2095` (Waves 56–60), and 16 standalone splits (`#2008`–`#2010`, `#2017`–`#2021`, `#2047`–`#2050`, `#2071`, `#2073`, `#2080`, `#2083`, `#2086`, plus `#2051`–`#2053`, `#2062`–`#2070`, `#2072`, `#2074`–`#2079`, `#2081`–`#2082`, `#2084`, `#2087`, `#2088`).

3. **Waves 81–85 Stacked Train Decompositions (Pushed onto `main`: `#2122`–`#2126`, 20 modules → 45 files, max 144 lines, all `<= 160` lines)**:

| Wave / PR | Step | Module Root | Extracted Submodules (`<= 160` lines each) |
|---|---|---|---|
| **Wave 81 (`#2122`)** | `R1.129` | `apps/wavcraft/src/l4_4_fillers_tests.rs` | `l4_4_fillers_tests.rs` (91L), `l4_4_fillers_tests/{fixture,cases}.rs` (72L, 62L) |
| **Wave 81 (`#2122`)** | `R1.130` | `apps/wavcraft/src/transcript_panel/finder_tests.rs` | `finder_tests.rs` (123L), `finder_tests/cases.rs` (96L) |
| **Wave 81 (`#2122`)** | `R2.185` | `crates/core/src/check/list.rs` | `list.rs` (112L), `list/tests.rs` (92L) |
| **Wave 81 (`#2122`)** | `R2.186` | `crates/core/src/effects/delay.rs` | `delay.rs` (122L), `delay/stream.rs` (89L) |
| **Wave 82 (`#2123`)** | `R1.131` | `apps/wavcraft/src/k3_4_check_nav_tests.rs` | `k3_4_check_nav_tests.rs` (123L), `k3_4_check_nav_tests/cases.rs` (81L) |
| **Wave 82 (`#2123`)** | `R1.132` | `apps/wavcraft/src/files/tests.rs` | `tests.rs` (109L), `tests/expand.rs` (100L) |
| **Wave 82 (`#2123`)** | `R2.187` | `crates/core/src/mix/band_plan.rs` | `band_plan.rs` (86L), `band_plan/tests.rs` (132L) |
| **Wave 82 (`#2123`)** | `R2.188` | `crates/core/src/effects/eq/common.rs` | `common.rs` (70L), `common/{biquad64,parametric_run}.rs` (49L, 103L) |
| **Wave 83 (`#2124`)** | `R1.133` | `apps/wavcraft/src/l2_6_lane_tests.rs` | `l2_6_lane_tests.rs` (136L), `l2_6_lane_tests/cases.rs` (61L) |
| **Wave 83 (`#2124`)** | `R1.134` | `apps/wavcraft/src/issue1594_tests.rs` | `issue1594_tests.rs` (86L), `issue1594_tests/{dock_bounds,dock_variants}.rs` (53L, 62L) |
| **Wave 83 (`#2124`)** | `R2.189` | `crates/core/src/actions/editor_edit.rs` | `editor_edit.rs` (47L), `editor_edit/{insert,markers}.rs` (101L, 76L) |
| **Wave 83 (`#2124`)** | `R2.190` | `crates/core/src/convert/settings.rs` | `settings.rs` (103L), `settings/config.rs` (108L) |
| **Wave 84 (`#2125`)** | `R1.135` | `apps/wavcraft/src/h2_8_typed_cell_tests.rs` | `h2_8_typed_cell_tests.rs` (123L), `h2_8_typed_cell_tests/start_cell.rs` (78L) |
| **Wave 84 (`#2125`)** | `R1.136` | `apps/wavcraft/src/l4_4_fix_tests.rs` | `l4_4_fix_tests.rs` (97L), `l4_4_fix_tests/{fixture,cases}.rs` (61L, 31L) |
| **Wave 84 (`#2125`)** | `R2.191` | `crates/core/src/meters/phase.rs` | `phase.rs` (53L), `phase/tests.rs` (144L) |
| **Wave 84 (`#2125`)** | `R2.192` | `crates/core/src/save/mp3.rs` | `mp3.rs` (117L), `mp3/resample.rs` (89L) |
| **Wave 85 (`#2126`)** | `R1.137` | `apps/wavcraft/src/video/tests.rs` | `tests.rs` (92L), `tests/decode_tests.rs` (91L) |
| **Wave 85 (`#2126`)** | `R1.138` | `apps/wavcraft/src/markers_panel/tests.rs` | `tests.rs` (67L), `tests/interaction_tests.rs` (105L) |
| **Wave 85 (`#2126`)** | `R2.193` | `crates/core/src/effects/pitch_saturate.rs` | `pitch_saturate.rs` (98L), `pitch_saturate/saturator.rs` (103L) |
| **Wave 85 (`#2126`)** | `R2.194` | `crates/core/src/effects/phase_correction.rs` | `phase_correction.rs` (141L), `phase_correction/correlation.rs` (64L) |

4. **Active Waves 86–90 Swarm (`train/2026-12-20-w86` .. `train/2026-12-20-w90`, 20 modules incl. `R1.15` `effect_bodies.rs`)**:
   - **Wave 86**: `R1.139` (`R1.15` `apps/wavcraft/src/effect_bodies.rs`), `R1.140` (`c5_space_return_tests`), `R2.195` (`effects/noise_reduction`), `R2.196` (`effects/factory_presets/modulation`)
   - **Wave 87**: `R1.141` (`n1_parity_tests`), `R1.142` (`e6_effect_preview_tests`), `R2.197` (`record/recorder`), `R2.198` (`document/level`)
   - **Wave 88**: `R1.143` (`issue366_tests`), `R1.144` (`s5_4_wgpu_fallback_tests`), `R2.199` (`effects/modulation/flanger_effect`), `R2.200` (`io/wav/open`)
   - **Wave 89**: `R1.145` (`m1_face_tests`), `R1.146` (`crates/craft-log/src/line`), `R2.201` (`workspaces/store`), `R2.202` (`effects/speech_leveler`)
   - **Wave 90**: `R1.147` (`crates/craft-log/src/report/helpers`), `R1.148` (`crates/automation/tests/mcp_tasks`), `R2.203` (`effects/modulation/phaser_effect`), `R2.204` (`actions/catalog/table`)
