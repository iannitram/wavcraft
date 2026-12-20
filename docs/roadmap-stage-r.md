# WavCraft Stage R, Tracker Reconciliation & Post-1.0 Roadmap (2026-12-17 Audit)

Updated 2026-12-20 across Waves 1–75 (originally audited at `main` `75e5d6d`, 2026-12-17). Through `main` at `a49d8d64` (**54** merged green Stage-R PRs, including CI timeout `#1842`/`#1847`, hosted `macos-latest` `#2089`/`#2090`, `R0.2` UI slice/math guards `#2098`, `R2.84` `cut_edges` `#2097`, Waves 56–63 `#2091`–`#2095` & `#2099`–`#2101`, and 16 standalone splits `#2008`–`#2086`) plus the stacked **Waves 64–75** PR train (`#2102`–`#2103`, `#2105`–`#2114`: `R1.95`–`R1.118`, `R2.151`–`R2.174`), 109 UI module splits (`R1.10`–`R1.118`) and 174 Core/Workspace module splits (`R2.1`–`R2.174`) are decomposed into focused `<= 160`-line submodules (`1,529` `.rs` files / `186,764` lines across `crates/` and `apps/`, `82.0%` `<= 160` lines on `train/2026-12-20-w75`), with **Waves 76–80** (`R1.119`–`R1.128`, `R2.175`–`R2.184`) active next. This companion document holds the full Stage R and post-1.0 additions for `ROADMAP.md` alongside `docs/code-map-2026-12-19-delta.md` and `handoff.md`.

Inline edits also applied in the 2026-12-17 roadmap pass:
- Back-linked 9 newly filed `1.0` issues (`#1726`–`#1732`, `#1735`, `#1736`) onto their matching roadmap items.
- Updated `S5.2` / `craft-mp3` pin reference to `f7711be` and reconciled open issue counts (`461` open: `71` on `1.0`, `384` on `After 1.0`, `6` unmilestoned).

---

## Where v1 stands

**75 items** (v1.md's 74 plus L0, the speech-to-text choice)**:** complete 25 · built, check not recorded 25 · partial 25 · not started 0.

**125 steps remain for 1.0** (113 under the v1 items, plus Stage 5b's 3 ship-readiness steps and Stage 6's 9 design-pass steps)**:** 87 easy, 31 medium, 7 hard. 47 are proved by a script, 78 by hand (42 of those only by me). 28 steps were finished by the train 2026-12-09 (#1738) and train b, and 11 more merged later the same day (`main` at `112beaa`): `L1.17`, `L1.18`, `L1.20`, `L2.6`, `L4.4`, `M1.3`, `M2.7`, `K5.6`, `S5.1`, `S5.4` and `S5.8`; their rows are gone. Five more steps moved without finishing: `L1.19` (its core half), `M1.4` (code merged, its by-hand look left), `S5.6` (the worker count only), `A3.7` (headless dialog tests recorded) and `H2.8` (part A, the `MARKER type` control verb). Open issues on GitHub at `75e5d6d` (2026-12-17): **461 total** (**71** on milestone `1.0`, down from 113 on 2026-12-09; **384** on milestone `After 1.0`; **6** unmilestoned: `#1337`, `#1555`, `#1630`, `#1631`, `#1708`, `#1842`), with **1 open pull request** (`#1836` for `K4.5` / `#1668`). Stage R adds hardening, refactor, and annotation waves (`R0.1`–`R3.5`) from the 2026-12-17 codebase audit. Six Horizon feature groups (`P1` to `P6`, 13 steps) are organized under Stage 7 below pending owner ruling Q13, followed by Stages 8–9 for `After 1.0` Audition parity.

| Stage | Items | Complete | Steps left | Done when |
|---|---|---|---|---|
| Stage 0: merge plan | - | done 2026-10-27 | 0 | the old branches are merged into `main` and CI exists |
| Stage 1: Editor | 19 | 13 | 14 | a full rough-cut edit of an episode is saved, reopened and identical. |
| Stage 1b: Automation | 4 | 0 | 4 | an AI agent completes 10 real editing tasks through the MCP server with no window. |
| Stage 2: Recording | 7 | 0 | 14 | I record a real 10-minute take on each machine, kill the app once mid-take, and get everything back. |
| Stage 3: Repair | 14 | 7 | 14 | I clean a real episode end to end and prefer the result to my current tool's, by ear. |
| Stage 4: Feel | 12 | 2 | 15 | I work without hunting for things. |
| Stage 4b: Episode Check, transcript and faces | 16 | 2 | 44 | the Podcast face's user cleans a real episode in it without help. |
| Alongside: the MP3 encoder | 1 | 0 | 4 | a 1-hour episode exports to MP3 and passes A3's Done check. |
| Stage 5: Platform checks | 2 | 1 | 4 | the app is built, launched and checked by hand on Windows, Linux and the 8 GB Mac, and every hand step in the earlier stages that names a machine is recorded. |
| Stage 5b: Ship and release readiness | - | partial (S5.1, S5.3, S5.4, S5.5, S5.8 done; S5.2 merged on `main`, `--features whisper` build fix left) | 3 (S5.2 build fix, S5.6, S5.7) | release bundles build in CI on all three systems with `--features whisper`, `notices.py --check` and CLI/MCP smoke checks green, and the 3-hour soak passes. |
| Stage 6: Design pass | - | not started | 9 (S6.1 to S6.9), plus the `design-pass` issues the audits file | every panel, menu, dialog, face and state is audited for beauty and function, every `design-pass` issue is closed or moved after 1.0, and I sign off on S6.9 |
| Stage R: Codebase hardening, hotspot refactor & annotations | - | in progress (54 green PRs merged on `main` incl. `R0.2` `#2098`, `R0.3`, `R0.5`, Waves 1–63; Waves 64–75 pushed through `R1.118` & `R2.174`; Waves 76–80 active) | `R0.4`, `R0.6`–`R0.8`, `R1.1`–`R1.9` (`app.rs`), `R1.15` (`effect_bodies.rs`), `R1.119`–`R1.128`, `R2.175`–`R2.184`, `R3.1`–`R3.5` | zero CI timeout/whisper build gaps, zero RT/slice/NaN/I7 bugs, all >800L UI and >1,000L core hotspots decomposed, and instructional `///` annotations + `docs/code-map.md` current |

### Critical-path risks & blind spots (found 2026-11-26, status on 2026-12-09)

1. **`L1.9` unfiled external dependency (longest pole to 1.0):** `L1.9` (Whisper base on `candle`) blocks `L1.10`, `L1.13`–`L1.16`, `L2.8`–`L2.9`, `L5.7` and `M1.12`, and waits on *"a shared Whisper crate split out of FilmCraft's speech crate (no issue yet)"* (still no issue for `L1.9` or `L1.10` at `112beaa`). Around them, `L1.18` (#1655: the app forwards the `whisper` feature and CI builds, lints and tests it) and `L1.20` (#1657: pause-aligned windows, overlap dedupe, dead air skipped) are merged. Editing a file mid-transcription still discards the finished run: History steps now store their shifts, `History::shifts_since` and `transcript::fold_shifts` exist and the engine runs inside `catch_unwind` (`L1.19` core half, #1656, and #1752), but `WaveApp::poll_transcript` still drops the run when the document moved, and no weights are dropped (no real engine yet). #1656 is closed although that app half is not on `main`.

### Stage R: Codebase Hardening, Hotspot Refactor & Instructional Annotations

Added 2026-12-17 from the full codebase audit of `main` at `75e5d6d` (`561` `.rs` files / `176,953` lines). Every step below is scoped so a single agent can pick up one row, execute the exact instructions without touching unrelated files, and verify with standard workspace checks (`cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`).

**Done when** all `R0` bugs/CI/RT-safety/I7 hazards are resolved, all `R1` (>800L UI) and `R2` (>1,000L core) hotspot files are decomposed into clean submodules with unchanged public APIs, and `R3` brings instructional `///` doc coverage and `docs/code-map.md` up to date.

#### R0: Critical Bugs, RT Safety & Build/CI Fixes (`R0.1`–`R0.8`)

| Step | Size | Kind | Target Files & Line Ranges | Exact Instructions (Do This, Touch Nothing Else) | Verify |
|---|---|---|---|---|---|
| R0.1 | easy | wiring | `.github/workflows/check.yml`, `.github/workflows/release.yml` (L37, L61, L82), `Cargo.toml` (L18–21, L49, L52), `Cargo.lock`, `crates/craft-log/Cargo.toml` (L14), `crates/craft-stage/Cargo.toml` | 1. **[Merged `#1847` & `#2090`]** Raised `timeout-minutes` on `test` job in `check.yml` to `90` and restored hosted `macos-latest`. 2. Add `--features whisper` to the Linux (L37), macOS (`tools/macos/bundle.sh` / L61), and Windows (L82) build steps in `.github/workflows/release.yml` (closes remaining `S5.2`/`#1695` gap). 3. Align `craft-libs` rev in `Cargo.toml` (`craft-audio`, `craft-asr`) with `soundcraft`'s transitive `craft-media` rev so `Cargo.lock` has only one `craft-media` checkout. 4. Update the stale `Cargo.toml:18–21` comment from `e3c5c67` to `1435fd28`. 5. Inherit `version.workspace = true` and `publish.workspace = true` in `crates/craft-log/Cargo.toml` and `crates/craft-stage/Cargo.toml`, and move `craft-stage` into `[workspace.dependencies]`. | `cargo tree -d` shows zero duplicate `craft-media`; `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass; `release.yml` includes `--features whisper` on all 3 OSes. |
| R0.2 | easy | state | `apps/wavcraft/src/effect_bodies.rs`, `apps/wavcraft/src/multitrack_ui/clips/` | **[Merged on `main` in `#2098`]** Validated `values.len() >= required_len` across all 24 bespoke effect handlers with fallback to `generic`, guarded degenerate `response_graph` ranges/steps, and guarded empty `peaks` / non-finite `gain_db` in multitrack clip waveform drawing. | Unit tests merged and `17/17` CI green in `#2098`. |
| R0.3 | medium | state | `apps/wavcraft/src/player/` | **[Merged on `main`]** Fixed all 6 RT-safety / panic hazards in `player/` (`chunks_exact`, zero-channel and invalid `device_rate` guards, saturating index math, atomic error state). | Unit tests in `player/callback_tests/` pass across all 3 OSes. |
| R0.4 | easy | pure-fn | `crates/core/src/sesx/`, `convert/`, `view/`, `save/`, `crates/testkit/src/lib.rs`, `mtrecord/`, `peakcache/`, `shortcuts/`, `mtplay/` | Fix all 6 core numeric/safety bugs: 1. `sesx`: require `.is_finite()` on `frame_rate`, `cur_start`, and `cur_dur`. 2. `convert`: reject `!p.is_finite()` on `mix=...` percentages. 3. `view` (`hz_at_fraction`): guard non-positive or non-finite `lo`, `hi`, and non-finite `t`. 4. `save` & `testkit` (`quantize`): guard `!(1..=32).contains(&bits)` before bit-shifting. 5. `mtrecord`, `peakcache`, `shortcuts`: check `fs::metadata(path)?.len()` against explicit max-size caps before `fs::read`. 6. `mtplay` (`SilentPlayer::run`): move `MixEngine` and buffer allocation outside the loop and stop calling `mark_audio_thread()` on a thread that locks a `Mutex`. | Regression unit tests for `NaN`/`Inf`, `bits == 0`/`65`, and oversized-file rejection pass under `cargo test --workspace`. |
| R0.5 | easy | wiring | `apps/wavcraft/src/main.rs`, `effect_preview/`, `transcript_panel/`, `reveal.rs` | **[Merged on `main`]** Removed unused `reveal.rs` and stale `#[allow(dead_code)]` attributes, and updated `docs/code-map.md`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass. |
| R0.6 | medium | pure-fn | `crates/core/src/dsp/db.rs` (new), `crates/core/src/dsp/biquad.rs` (new), `crates/core/src/atomic.rs`, `crates/core/src/save/`, `apps/wavcraft/src/theme/` | Consolidate duplicated primitives without behavior change: shared `dsp::db`, shared `f64` `dsp::biquad`, unified `crate::atomic::write_atomic` across temp-file-rename sites, and shared `no_audio()` / `brighten` helpers. | Unit tests for `dsp::db` and `dsp::biquad` pass; `cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` pass. |
| R0.7 | easy | state | `apps/wavcraft/src/multitrack_ui/`, `apps/wavcraft/src/app.rs`, `crates/core/src/xmp/` | Eliminate hot-loop per-frame and per-element `.clone()` / `.to_vec()` allocations across `multitrack_ui`, `app.rs`, and `xmp`. | `cargo test --workspace` passes; flagged per-frame `.clone()`/`.to_vec()` sites removed. |
| R0.8 | hard | state | `crates/core/src/mtrecord/`, `crates/core/src/multitrack.rs`, `crates/core/src/multitrack/split/`, `crates/core/src/multitrack/clip_ops/`, `crates/core/src/doc/`, `crates/core/src/document/` | Fix AGENTS.md I7 whole-file-in-RAM violations: stream recorded takes, imported multitrack clips, clip-from-document, stereo-to-mono split, and clip bounce/ops through disk-backed `Store` / `SampleSource` handles; delete temporary `DocState::to_audio_buffer` and `Document::audio_buffer`. | `rg "to_audio_buffer" crates/` returns 0 hits; multitrack tests pass with bounded RAM. |

#### R1: UI & App Hotspot Decomposition (`R1.1`–`R1.15`, plus Wave Sub-Splits `R1.16`–`R1.128`)

| Step | Size | Kind | Target Files & Line Ranges | Exact Instructions (Do This, Touch Nothing Else) | Verify |
|---|---|---|---|---|---|
| R1.1 | medium | wiring | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/control_dispatch/` | Extract `control_request` and control helpers into `<= 160`-line submodules under `app/control_dispatch/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.2 | medium | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/editor_view/` | Extract `editor`, `navigator`, `pointer_gesture`, HUD, and ruler/marker drawing helpers into `<= 160`-line submodules under `app/editor_view/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.3 | easy | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/preferences_ui/` | Extract `PrefPage`, `preferences_dialog`, `preferences_page`, and widget helpers into `<= 160`-line submodules under `app/preferences_ui/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.4 | easy | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/menu_bar/` | Extract top menu bar, status bar, and shortcut help builders into `<= 160`-line submodules under `app/menu_bar/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.5 | medium | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/workbench/` | Extract workbench layout, dock zones, dividers, floating windows, and workspace menu into `<= 160`-line submodules under `app/workbench/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.6 | medium | state | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/doc_io/` | Extract open/insert/append/save/export state machines and prompts into `<= 160`-line submodules under `app/doc_io/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.7 | easy | wiring | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/actions/` | Extract action dispatch, modal dialogs, and keyboard command pass into `<= 160`-line submodules under `app/actions/`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.8 | easy | ui | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/{transcript_ui,recording_ui}/` | Extract mic-check, transcript UI handlers, and recording integration methods into `<= 160`-line submodules. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |
| R1.9 | easy | wiring | `apps/wavcraft/src/app.rs` → `apps/wavcraft/src/app/test_mods.rs` | Move `#[cfg(test)] mod *_tests;` declarations into `app/test_mods.rs` preserving exact test paths and counts. | `cargo test -p wavcraft` runs identical test count. |
| R1.10–R1.14 | easy/medium | ui/state | `multitrack_ui/`, `player/`, `multitrack_ui/menu/` | **[Merged on `main`]** Decomposed into `<= 160`-line submodule hierarchies across Waves 1–63. | Merged & `17/17` CI green. |
| R1.15 | easy | ui | `theme/` (**merged**), `recording/` (**merged**), `effect_bodies.rs` (1,285L remaining) | Split `apps/wavcraft/src/effect_bodies.rs` into `effect_bodies/` family submodules (`<= 160` lines each), preserving `R0.2` bounds guards from `#2098`. | `cargo clippy --workspace --all-targets -- -D warnings && cargo test -p wavcraft` pass. |

#### R2: Core Engine Hotspot Decomposition (`R2.1`–`R2.8`, plus Wave Sub-Splits `R2.9`–`R2.184`)

- **`R2.1`–`R2.5`, `R2.7`, `R2.8` (`view`, `sesx`, `settings`, `actions`, `save`, `io`, `factory_presets`, `panels`, `record`, `document`, `effects/compressors`, `store`, `multitrack/clip_ops`, `spectrogram`, `doc/edit`, `xmp`):** **Merged on `main`** (with leaf refinements through `R2.174` pushed in Waves 64–75 and `#2085` `hard_limiter` open in CI).
- **`R2.6` (`crates/core/src/multitrack.rs`, 1,251L remaining):** `multitrack/{media,automation,split,clip_ops,marker_export}` extracted and merged; remaining `multitrack.rs` session/track/bus/mix methods queued for `<= 160`-line submodule extraction.

#### R3: Instructional Code Annotation Sweep (`R3.1`–`R3.5`)

Goal: bring every production function to clear instructional `///` doc comments plus brief inline "why" comments on non-obvious DSP/UI math blocks, and keep `docs/code-map.md` + `docs/code-map-2026-12-19-delta.md` 100% current (`R3.1`–`R3.5`).

#### Stage R Wave Progress Ledger (Updated 2026-12-20)

| Wave Range | UI Steps (Neon) | Core / Workspace Steps (Helium) | Status |
|---|---|---|---|
| **Waves 1–63 + Standalone Splits** | `R0.2` (`#2098`), `R0.3`, `R0.5`, `R1.10`–`R1.94` (incl. `#2008`, `#2010`, `#2018`, `#2019`, `#2067`, `#2069`, `#2081`, `#2091`–`#2095`, `#2099`–`#2101`) | `R2.1`–`R2.150` (incl. `#2009`, `#2017`, `#2020`, `#2021`, `#2047`–`#2053`, `#2062`–`#2066`, `#2068`, `#2070`–`#2080`, `#2082`–`#2084`, `#2086`–`#2088`, `#2097`, `#2099`–`#2101`) | **Merged on `main` (`a49d8d64`, 54 green PRs merged)**; `#2085` (`R2.133` `hard_limiter`) synced with `main` & re-running CI |
| **Waves 64–70** | `R1.95`–`R1.108` (`control/`, `video/panel/`, `transcript_run/worker/`, `effect_dialog/state/`, `parametric_eq_ui/bands/`, `multitrack_ui/menu/undo/`, `multitrack_ui/lanes/`, `multitrack_ui/header/track/`, `mt_rack/insert_editor/`, `theme/tests/`, `k4_8_check_fix_tests/`, `l1_19_apply_tests/`, `l2_4_panel_tests/`, `m1_6_layout_tests/`) | `R2.151`–`R2.164` (`effects/eq/parametric/`, `xmp/xml/`, `sesx/xml_read/track/`, `multitrack/clip_ops/audio/`, `sesx/`, `testkit/generators/`, `automation/`, `declick/detect/`, `doc/history/`, `craft-stage/`, `settings/schema/keys/`, `meta/metadata/`, `xmp/`, `multitrack/clip_ops/edit/`) | Open in stacked PR train `#2102` → `#2103` → `#2105` → `#2106` → `#2107` → `#2108` → `#2109` (`#2102` retargeted to `main`; `control/mod.rs` protocol header fix pushed across `w64`–`w70`) |
| **Wave 71 (`#2110`)** | `R1.109` (`tests/companion_cli/`), `R1.110` (`tests/cli/`) | `R2.165` (`save/api/`), `R2.166` (`settings/schema/choices/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w71` (`#2110`) |
| **Wave 72 (`#2111`)** | `R1.111` (`player/render_tests/`), `R1.112` (`i3_shortcut_help_tests/`) | `R2.167` (`mtrecord/recorder/`), `R2.168` (`actions/catalog/types/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w72` (`#2111`) |
| **Wave 73 (`#2112`)** | `R1.113` (`player/callback_tests/`), `R1.114` (`check_panel/check_panel_tests/`) | `R2.169` (`xmp/edit/`), `R2.170` (`save/writer/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w73` (`#2112`) |
| **Wave 74 (`#2113`)** | `R1.115` (`player/transport_tests/`), `R1.116` (`m2_map_tests/`) | `R2.171` (`wavcraft-edit-bench/`), `R2.172` (`io/open/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w74` (`#2113`) |
| **Wave 75 (`#2114`)** | `R1.117` (`n4_run_script_tests/`), `R1.118` (`l5_5_find_tests/`) | `R2.173` (`sesx/convert/`), `R2.174` (`convert/engine/`) | Carbon-audited PASS & pushed in `train/2026-12-20-w75` (`#2114`) |
| **Active (`Waves 76–80`)** | `R1.119`–`R1.128` (`recording/tests`, `a3_mp3_tests`, `k3_7_pin_tests`, `l1_12_sidecar_tests`, `n3_mcp_window_tests`, `mixer/tests`, `pr4_parity_tests`, `e1_2_fade_handle_tests`, `h2_7_double_click_tests`, `c4_spectral_app_tests`) | `R2.175`–`R2.184` (`check/scan`, `shortcuts/chord`, `stats/channel_scan`, `testkit/nr`, `effects/modulation/chorus_effect`, `dither`, `timepitch/fit`, `dsp/phaser`, `multitrack/clip_ops/render_prep`, `settings/multitrack`) | Active 5-wave Neon + Helium + Carbon swarm |

## Stage 7: Horizon Features (`P1`–`P6`, pending Q13)

Added 2026-11-26: six standout capabilities built directly out of WavCraft's existing seams — the copy-on-write block `Store`, `DocState`, `Episode Map`, `Stft`, `Transcript`, `Episode Check`, `craft-mp3` and `wavcraft mcp`. Each turns WavCraft from a fast clone of a waveform editor plus bolted-on panels into a unified **sound-and-words instrument** where audio blocks, spectral energy, spoken words and loudness proofs know about each other natively.

Per [SPEC.md](SPEC.md) ("A changed Must or Won't sets the approval back to 'not yet'"), `P1` to `P6` are **proposed** here and excluded from the 1.0 step totals above until I rule on Q13 (pull selected items into 1.0, or schedule them as the 1.1 wave right after 1.0).

### P1: Block-Anchored Words (drift-proof, copy-pasteable transcript)

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P1.1 | Add optional `WordAnchor` (`BlockId` + frame offset) to `transcript::Word` (backwards-compatible with version 1 JSON sidecars) and resolve/re-anchor across `Channel` block slices in `doc/edit` (`copy`, `paste`, `crop`, `newdoc`). | Integration tests in `crates/core/tests/transcript_edit.rs`: copying a spoken sentence and pasting it at frame 0 or into `Copy to New` carries its words at their exact new frames; Undo/Redo and JSON sidecar round-trip preserve every word. | medium | data-shape | script | L3.3 |  |
| P1.2 | Anchor `TranscriptRun` worker output to block IDs so any cuts, pastes or trims made while Whisper is running resolve cleanly onto the current `DocState` when the worker finishes. | Test in `crates/core/tests/transcript_run.rs`: deleting 10 s and pasting 5 s mid-transcription lands every word within 1 frame of its spoken audio on the edited document. | medium | state | script | P1.1, L1.19 |  |

### P2: Ghost Cuts & Live Edit Audition (strike-through non-destructive rehearsal)

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P2.1 | Add `GhostSet` (sorted non-overlapping frame spans + originating word/filler tags) on `DocState`, moving with `Shift` and producing a zero-copy `DocState::without_ghosts(crossfades)` in under 2 ms on a 3-hour file. | Core test: 200 ghost cuts on a 3-hour stereo document build `without_ghosts` in `< 5 ms`, leave `D7` click-free joins on a 1 kHz sine, and survive Undo/Redo. | medium | state | script | L3.3, L4.3 |  |
| P2.2 | Stream `without_ghosts` in `Player` with gapless `G` toggle (`GHOST toggle\|commit\|clear` control verb) and strike-through rendering in the Transcript panel and waveform lane. | Headless + `tools/alpha` check: `GHOST add` strikes words without changing `frames=`, playback skips the ghosted span cleanly, `GHOST toggle` swaps uncut/cut mid-play with `underruns=0`, and `GHOST commit` pushes one History step. | medium | ui | script | P2.1, L2.4 |  |

### P3: Retake & Flub Finder + Mark While You Talk

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P3.1 | Add pure `transcript::retakes::find_retakes(&Transcript)` detecting fuzzy 3+ word restarts and self-interruptions within 25 s, returning `(flub_range, keeper_range)` pairs, surfaced alongside fillers in `L4.5` and `FILLERS retakes`. | Unit tests on 10 real-world restart patterns: 10/10 expected flub spans returned with zero false positives on clean prose. | medium | pure-fn | script | L3.1, L4.1 |  |
| P3.2 | Support live marker drops (`M` / `F8` and optional double-clap detector) during an active `Recording` (`J1`/`J3`), persisted to `<take>.recording.markers` every second and loaded into `Markers` on `finish_recording` (`J7`) and `recover_take` (`J3`). | Integration test killing a simulated recording after two live marker drops: `recover_take` restores both the audio and both markers at their exact sample frames. | medium | state | script | J1.5, J3.3, H1.3 |  |

### P4: Spectral "Find More Like This" (visual pattern spotter + batch repair)

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P4.1 | Add `spectrogram::find_similar(doc, selection, threshold)` using coarse normalized cross-correlation on the `Overview` followed by local STFT cosine refinement, plus batch `run_effect_in_bands` applying a feathered effect across N spectral boxes in one History step. | Synthetic 10-minute speech+noise file with 5 planted 2.4 kHz notification chimes: selecting chime 1 finds all 5 within 20 ms with 0 false positives in under 100 ms, and batch -30 dB attenuate removes all 5 as one Undo step. | medium | pure-fn | script | C4.3, B2.5 |  |
| P4.2 | Add `Find Similar Sounds…` to the spectral right-click menu, `SPECTRAL similar` control verb, and `find_similar_sounds` MCP tool (`crates/automation/src/mcp/`). | Headless window & MCP test: marquee around chime 1 -> `SPECTRAL similar` lists 5 matches, pins them on `EPISODEMAP`, and batch attenuate is reversible by one Undo. | medium | ui | script | P4.1, C4.4, N3.2 |  |

### P5: Comfort Room Tone, Dual-Mono Guard, Natural Pause Rhythm & Show Profiles

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P5.1 | Add `noise::synthesize_room_tone(print, frames, seed)` and an option on `Shorten Pauses` / `Silence` to fill with room tone instead of zeros. | Core test: 5 s synthesized room tone matches the captured room print's band energy within 1 dB, has zero frame-boundary clicks (`D7` step bound), and contains no repeating loop seam. | medium | pure-fn | script | G1.1, D7 |  |
| P5.2 | Add `OneSidedStereo` and `PhaseCancellation` detectors and one-click fixes to `Episode Check` (`crates/core/src/check/`). | Tests in `crates/core/tests/episode_check.rs` and `episode_check_fix.rs` pass. | easy | pure-fn | script | K4.4 |  |
| P5.3 | Add punctuation-aware `filler::natural_pause_cuts` and `.wcshow` Show Profiles bundling Noise Print + Rack + Loudness + MP3 options for UI and `wavcraft polish` CLI/MCP runs. | End-to-end test: saving a `.wcshow` profile and running `wavcraft polish` produces identical cleaned `-16 LUFS` MP3 output headlessly and in the window. | medium | wiring | script | F3.2, G3.1, A3.11, L4.4 |  |

### P6: Verified Publish Package (Podcasting 2.0 chapters, ID3v2.4 & Raw-to-Edited Producer Map)

| Step | What | Verify | Size | Kind | By | Blocked by | Issue |
|---|---|---|---|---|---|---|---|
| P6.1 | Write pure-Rust ID3v2.4 metadata (`TIT2`, `TPE1`, `TALB`, `APIC` cover image) and `CHAP`/`CTOC` chapter frames from `Markers` in `save_mp3`, plus Podcasting 2.0 `chapters.json` and `.vtt` subtitle export in `transcript::export`. | Tests in `crates/core/tests/save_mp3.rs` and `l5_3_srt.rs` pass. | medium | data-shape | script | A3.4, H4, L5.3 |  |
| P6.2 | Add `History::cut_map` (`raw_frame <-> edited_frame` piecewise-linear map across all edits) and `TRANSCRIPT export cutmap <path>` / CLI lookup. | Unit test across 20 cuts and inserts on a 1-hour file maps every surviving word's pre-edit frame to its exact post-edit `Transcript` frame. | easy | pure-fn | script | L3.3a |  |

## After 1.0 (Stages 8–9 & Community Triage)

Everything outside [docs/v1/v1.md](docs/v1/v1.md) sections A to N sits on the `After 1.0` milestone (**384** open issues as of 2026-12-17, 1:1 with the `after-1.0` label; **357** carry `audition-parity`). The full 685-row Audition parity catalogue lives in [docs/roadmap-audition-parity.md](docs/roadmap-audition-parity.md) (`T0`–`T9`).

- **Stage 8 (`T0`–`T7`):** `T0` disk-backed `SampleSource` (`C322`), `T1` core editing, `T2` UI shell & layout, `T3` playback, `T4` recording, `T5` effects rack & FX, `T6` metering & analysis, `T7` spectral tools & repair.
- **Stage 9 (`T8`–`T9` + `#1291`):** `T8` output/export/batch, `T9a` multitrack & mixer, `T9b` CLAP/VST3/AU plugins, `T9c` video & interchange, and `#1291` SoundCraft family bump.
- **Community Feature Requests Awaiting Triage:** `#1337` (mobile & remote control), `#1555` (ecosystem components), `#1630` (spectral editing tools), `#1631` (Matroska containers), `#1708` (OSC support).
