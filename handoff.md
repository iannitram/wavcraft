# WavCraft Engineering Handoff

**Audited Commit:** `72ba8e58b62e4e14f59ccfc0e346da38300958d1` (`main` after 32 merged green PRs incl. Waves 56–60 `#2091`–`#2096`, `#2020`, `#2062`, `#2082`, `#2063`) + Waves 61–65 stacked train (`#2099`–`#2103`, `2026-12-20`; prior baseline `75e5d6d` on `2026-12-17`)  
**Companion Plan:** [ROADMAP.md](ROADMAP.md) · [docs/roadmap-stage-r.md](docs/roadmap-stage-r.md) · [docs/code-map.md](docs/code-map.md) · [AGENTS.md](AGENTS.md)

---

## 1. Audit Scorecard (2026-12-17 at `75e5d6d`)

### Codebase Footprint (Updated 2026-12-20 through Wave 65)
- **Total Workspace Rust Source (`crates/` + `apps/`):** **1,434** `.rs` files / **185,757** lines across 6 workspace packages (`1,122 / 1,434` files = **78.2%** at `<= 160` lines; only **9** production UI `.rs` files `> 160` lines remain across `apps/wavcraft/src/`, dropping to **4** after Waves 66–70, up from 561 files / 176,953 lines at `75e5d6d` across Waves 1–65):
  - `crates/core`: 923 files (112,845 lines)
  - `apps/wavcraft`: 443 files (62,822 lines)
  - `crates/testkit`: 24 files (3,635 lines)
  - `crates/craft-log`: 26 files (3,369 lines)
  - `crates/automation`: 17 files (2,828 lines)
  - `crates/craft-stage`: 1 file (258 lines)

### Safety, Invariants & Bugs Found
- **Production Panicking Macros (`.unwrap()`, `.expect(`, `panic!`, `todo!`, `unimplemented!`, `unreachable!`):** **0** across all production code (enforced by `#![deny(...)]` in `apps/wavcraft/src/main.rs` and clean across all core crates).
- **`unsafe` Blocks:**
  - Production core crates (`core`, `automation`, `craft-log`, `craft-stage`): **0** (`unsafe_code = "forbid"`).
  - `apps/wavcraft`: **16** occurrences, all confined to Windows-only `apps/wavcraft/src/win_acl.rs` (Win32 owner-only DACLs).
  - `crates/testkit`: **1** occurrence in Windows benchmark helper `crates/testkit/src/bin/wavcraft-bench/memory.rs:25`.
- **Concrete Production Bugs & Hazards Identified (all scheduled in Stage `R0`):**
  - **75 unchecked slice indexes** in `apps/wavcraft/src/effect_bodies.rs` (`body()` L46–74) + `response_graph` div-by-zero / infinite loop (L365–373) + `multitrack_ui.rs:195–197` div-by-zero / `NaN` clamp (`R0.2`).
  - **6 audio-thread RT/panic hazards** in `apps/wavcraft/src/player.rs`: `log::warn!` inside cpal error callback (L1284), `out.chunks` partial-frame panic (L1319–1321), unguarded `channels == 0` (L1374, L1512), unguarded `device_rate <= 0.0` & `u64` add overflow (L1468, L1525), and `try_lock` silence dropouts / replay stutters (L1466–1473, L1501, L1599) (`R0.3`).
  - **6 core numeric/safety bugs**: unchecked `NaN`/`Inf` in `sesx.rs:1057–1067`, `convert.rs:175`, `view.rs:1200–1203`; bit-shift underflow/overflow in `save.rs:1694` & `testkit/src/lib.rs:275`; missing pre-read file-size caps in `mtrecord.rs:280`, `peakcache.rs:170`, `shortcuts.rs:701`; audio-thread marker + mutex/alloc in `mtplay.rs:183–206` (`R0.4`).
  - **I7 whole-file-in-RAM violations**: `mtrecord.rs:280` (uncapped `fs::read`), `multitrack.rs:857` (`read_audio_file`), `multitrack/split.rs:80` (full channel clones), `multitrack/clip_ops.rs:648,834`, and temporary `DocState::to_audio_buffer` (`doc.rs:562`) (`R0.8`).
  - **Dead code & duplication**: unused `mod reveal` (`main.rs:52`) + 3 stale `#[allow(dead_code)]` (`R0.5`); 7 dB helpers + 48 inline sites, 2 identical `f64` `Biquad` structs, 13 hand-rolled temp-file renames + duplicate `save::write_file_atomic` (`R0.6`); per-frame UI `.clone()`/`.to_vec()` and per-XML-node `scope.clone()` in `xmp.rs:382` (`R0.7`).

### Hotspot Sizes
- **UI Hotspots (>800 lines — 7 files = 29,749 lines, 64.7% of production UI code):**
  - `apps/wavcraft/src/app.rs`: **17,841** lines (`impl WaveApp`: 14,482L / 366 methods; `control_request`: 2,013L; `editor`: 1,003L)
  - `apps/wavcraft/src/multitrack_ui.rs`: **3,811** lines (`MtView::ui`: 1,626L)
  - `apps/wavcraft/src/player.rs`: **2,664** lines (includes 921L inline tests)
  - `apps/wavcraft/src/multitrack_ui/menu.rs`: **1,584** lines
  - `apps/wavcraft/src/theme.rs`: **1,417** lines
  - `apps/wavcraft/src/effect_bodies.rs`: **1,285** lines
  - `apps/wavcraft/src/recording.rs`: **1,147** lines
- **Core Hotspots (>1,000 lines — 17 production files in `crates/core/src/`):**
  - Top 7: `view.rs` (2,112L), `sesx.rs` (2,091L), `settings.rs` (1,893L), `actions.rs` (1,808L), `save.rs` (1,795L), `multitrack.rs` (1,751L), `io.rs` (1,732L).
  - Secondary 10: `effects/factory_presets.rs` (1,477L), `panels.rs` (1,475L), `record.rs` (1,395L), `document.rs` (1,351L), `effects/compressors.rs` (1,290L), `store.rs` (1,227L), `multitrack/clip_ops.rs` (1,121L), `spectrogram.rs` (1,102L), `doc/edit.rs` (1,098L), `xmp.rs` (1,001L).

### Instructional Annotation (`///`) & Docs Drift
- **`apps/wavcraft/src/` (1,272 production fns):** **76.9%** overall (84.7% `pub`, 71.7% private). Worst: `parametric_eq_ui.rs` (27.8%), `freq_panel.rs` (33.3%), `multitrack_ui/menu.rs` (50.0%), `multitrack_ui.rs` (56.6%, 17 undoc `pub` fns).
- **`crates/` (3,270 production fns, excl. `testkit`):** **64.6%** overall (87.2% `pub`). Worst: `effects/chorus_flanger.rs` (0%), `stereo_expander.rs` (0%), `modulation.rs` (2.6%), `compressors.rs` (10.7%), `io.rs` (43.6%, 15 undoc `pub` fns).
- **`docs/code-map.md` Drift at `75e5d6d`:** 548 / 561 `.rs` files referenced (**13 missing** + 1 missing `Tests` table row), stale `app.rs` line count (14,638L vs 17,841L), stale `craft-mp3` pin (`456f049` vs `f7711be`), and stale CI table.

### CI, Dependencies & GitHub Issue Totals
- **CI/Build Issues (`R0.1`):** `#1842` (`test` job hits 60-min timeout on macOS & Windows runners); `.github/workflows/release.yml` omits `--features whisper` on all 3 OS legs; `Cargo.lock` has 2 checkouts of `craft-media` (`db19c37` vs `dc2aee1`); stale `Cargo.toml:18` comment; `craft-log`/`craft-stage` hardcode `version` and omit `publish.workspace = true`.
- **SoundCraft Pin & Licenses:** PASS — all `soundcraft-*` crates share `1435fd28`; `craft-mp3` pinned to `f7711be`; zero GPL/LGPL/AGPL dependencies.
- **GitHub Tracker (2026-12-17):** **461** open issues (**71** on `1.0`, **384** on `After 1.0`, **6** unmilestoned) and **1** open PR (`#1836`).

---

## 2. Staged Execution Plan (Cycles 0–6)

Execute cycles in order. Within each cycle, steps listed under **Parallelizable** touch disjoint files and can run concurrently on separate branches without merge conflicts.

| Cycle | Roadmap Scope | Steps | Parallelization Guidance | Exit Gate |
|---|---|---|---|---|
| **Cycle 0** | Critical Bugs, RT Safety & CI (`Stage R0`) | `R0.1`–`R0.8` | **Wave 0A (parallel):** `R0.1` (CI/Cargo), `R0.2` (`effect_bodies`/`multitrack_ui`), `R0.3` (`player.rs`), `R0.4` (core bugs), `R0.5` (dead code). **Wave 0B (after 0A):** `R0.6` (shared `dsp`/`atomic`), `R0.7` (hot-loop clones), `R0.8` (I7 disk-backed multitrack). | CI green with `--features whisper` in `release.yml`, `#1842` resolved, zero RT/slice/NaN/I7 bugs. |
| **Cycle 1** | UI Hotspot Decomposition (`Stage R1`) | `R1.1`–`R1.15` | **Run `R1.1`–`R1.9` sequentially** (all modify `apps/wavcraft/src/app.rs`). **Run in parallel with `R1.1`–`R1.9`:** `R1.10`→`R1.11`→`R1.12` (`multitrack_ui.rs`), `R1.13` (`player.rs`), `R1.14` (`multitrack_ui/menu.rs`), `R1.15` (`theme`/`effect_bodies`/`recording`). | No UI production file >800 lines (except coordinator `app.rs` <3,500L); identical test count & green CI. |
| **Cycle 2** | Core Engine Decomposition (`Stage R2`) | `R2.1`–`R2.8` | **Fully parallel:** `R2.1` (`view`), `R2.2` (`sesx`), `R2.3` (`settings`), `R2.4` (`actions`), `R2.5` (`save`), `R2.6` (`multitrack`), `R2.7` (`io`) touch completely disjoint files. Follow with `R2.8` (10 secondary files, 1–2 per PR in parallel). | Zero production core files >1,000 lines; all public re-exports preserved; `cargo test --workspace` green. |
| **Cycle 3** | Instructional Annotations & Code Map (`Stage R3`) | `R3.1`–`R3.5` | **Fully parallel:** `R3.1`, `R3.2`, `R3.3`, `R3.4` touch disjoint modules (comments only). Run `R3.5` last to finalize `multitrack_ui` docs and sync `docs/code-map.md` after Cycles 1–2 renames settle. | `cargo doc --no-deps --workspace` zero warnings; 100% of `.rs` files indexed in `docs/code-map.md`. |
| **Cycle 4** | Finish v1.0 & Design Pass (`Stages 1–6`) | Merge `#1836` (`K4.5`), finish remaining `1.0` items (`B2.9`/`#1590`, `L1.9`–`L1.19`, `K4.6`–`K5.4`, `M1.6`–`M4.6`, `S5.6`–`S5.7`), then `Stage 6` (`S6.1`–`S6.9`) | `K4`/`K5`, `L1`–`L5`, `M1`–`M4`, and `S5.6`/`S5.7` can advance in parallel once `L1.9` (shared Whisper crate) lands. `S6.1` → `S6.2` → parallel `S6.3`–`S6.8` (`#1726`–`#1731`) → owner sign-off `S6.9`. | All 75 v1 items complete, 3-hour soak passes (`< 1536 MB` RSS, `0` underruns), `S6.9` signed off → ship **1.0**. |
| **Cycle 5** | Horizon Wave (`Stage 7: P1–P6`) | `P1.1`–`P6.2` (13 steps, pending owner ruling Q13) | **Parallel after Q13:** `P1` (Block-Anchored Words), `P3` (Retake Finder + Live Take Markers), `P4` (Spectral Find Similar), `P5` (Room Tone / Dual-Mono / Show Profiles), `P6` (ID3v2.4 / Podcasting 2.0 / Cut Map). Run `P2` (Ghost Cuts) after `L3.3`/`L4.3`. | Approved Horizon features shipped (in 1.0 or 1.1 wave per Q13). |
| **Cycle 6** | Audition Parity (`Stages 8–9`) | `Stage 8` (`T0`–`T7`) & `Stage 9` (`T8`–`T9`, `#1291`, triaged community requests) | Prioritize `T0` (`C322` disk-backed `SampleSource`) and `#1291` (SoundCraft bump) first, then run feature tracks in parallel (`feature:editing`, `feature:shell`, `feature:effects`, `feature:repair`, `feature:export-batch`, `feature:multitrack`, `feature:plugins`, `feature:video`). | Post-1.0 releases tracked against the 384 `After 1.0` issues and `docs/roadmap-audition-parity.md`. |

---

## 3. Idiot-Proof Agent Pickup Protocol

Every LLM picking up a single step from [docs/roadmap-stage-r.md](docs/roadmap-stage-r.md) or [ROADMAP.md](ROADMAP.md) MUST follow these 6 steps in order:

1. **Claim the step & verify blockers:** Pick the lowest-numbered unblocked step from the active cycle. If it has a GitHub issue, confirm it is not already `in-progress` and add the `in-progress` label before coding (`AGENTS.md` rule 2).
2. **Read the exact target context first:** Inspect only the files and line ranges listed in the step row, plus their entries in `docs/code-map.md` and any referenced test files. Do not guess architecture or scan unrelated subsystems.
3. **Touch ONLY the listed files:** Execute the step's **Exact Instructions** verbatim. Do not refactor neighboring modules, rename unrelated APIs, or bundle extra features into the PR. Never introduce `.unwrap()`, `.expect(`, `panic!`, `todo!`, `unimplemented!`, `unsafe`, whole-file RAM reads (I7), or private details (`AGENTS.md` rule 8).
4. **Annotate every touched function:** Every new or modified function (public or private) MUST have a concise `///` doc comment stating its purpose, units/invariants, and edge-case behavior, plus brief inline "why" comments on non-obvious math or state logic.
5. **Run the full verification gate locally:**
   ```bash
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
   Also run any step-specific `Verify` command listed in the step row (e.g., `cargo doc --no-deps --workspace`, `cargo tree -d`, or a targeted test/script).
6. **Update `ROADMAP.md` & `docs/code-map.md` in the same PR:** Mark the completed step in `ROADMAP.md`, add/update any moved or newly created `.rs` files in `docs/code-map.md`, and open the PR with `Closes #N` (plus platform/model labels per `AGENTS.md` rule 5).

---

## 4. Immediate Tracker Clean-Up Checklist

Execute these tracker housekeeping actions immediately before starting Cycle 0:

### Close Immediately (3 issues)
- [ ] **`#38`** (`G3: Match Loudness (panel) to -16 LUFS / -1 dBTP`) — `G3` is `complete` (`0` steps left).
- [ ] **`#60`** (`Question: one-channel Paste near the end of a file, and with a range selected`) — resolved by `S5.8` (`#1700`, merged 2026-12-09).
- [ ] **`#1581`** (`Delete on a 3-hour file takes 4.4 s to redraw on an 8 GB M1 (500 ms line)`) — duplicate of `#1590` (`B2.9`).

### Review & Merge (1 open PR)
- [ ] **PR `#1836`** (`K4.5: Apply the hum fix through Noise Reduction`, branch `sat/1668-hum-fix`) — closes **`#1668`**.

### Check / Unblock Active & Stale `in-progress` Issues (5 issues)
- [ ] **`#1668`** (`K4.5`, active) — closes automatically when PR `#1836` merges.
- [ ] **`#1676`** (`M2.6`, active) — complete and record Episode Map 3-hour benchmark on Linux handheld.
- [ ] **`#1590`** (`B2.9`, stale 21 days, `bug`, `size:hard`) — shift/reuse clean spectrogram overview columns on edit; re-measure on 8 GB M1 Mac mini (`<= 500 ms` target).
- [ ] **`#1634`** (`N1.7`, stale 21 days) — code merged (`#1373`); record Linux handheld headless-window parity run or release `in-progress`.
- [ ] **`#1635`** (`N3.6`, stale 21 days) — record real AI agent MCP 10-task run on Linux or release `in-progress`.

### Triage Unmilestoned Issues (6 issues)
- [ ] **`#1842`** (`CI: the test job outgrows its 60-minute limit on the self-hosted Mac and Windows`) — assign milestone `1.0` and execute immediately in **`R0.1`**.
- [ ] **`#1337`** (mobile apps & remote control) — assign milestone `After 1.0` + `after-1.0` + `feature:platform`.
- [ ] **`#1555`** (suggested ecosystem components) — assign milestone `After 1.0` + `after-1.0` (note FaderFrame alignment already adopted).
- [ ] **`#1630`** (spectral editing tools) — assign milestone `After 1.0` + `after-1.0` + `feature:repair`.
- [ ] **`#1631`** (Matroska support) — assign milestone `After 1.0` + `after-1.0` + `feature:export-batch` or `feature:video`.
- [ ] **`#1708`** (Open Sound Control support) — assign milestone `After 1.0` + `after-1.0` + `feature:automation`.
