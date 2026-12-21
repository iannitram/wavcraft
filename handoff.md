# WavCraft Engineering Handoff

**Audited Commit:** `9131d8bc62332135a4b882a6f7f563844cb61909` (`main` after **80** merged green Stage-R PRs — Waves 1–85 `#2091`–`#2096` & `#2099`–`#2127`, `R0.2` `#2098`, `R2.84` `#2097`, and all 17 standalone splits `#2008`–`#2086` including `#2085`) + Waves 86–90 stacked train (`#2128`–`#2132` on `2026-12-20`; prior baseline `75e5d6d` on `2026-12-17`)  
**Companion Plan:** [ROADMAP.md](ROADMAP.md) · [docs/roadmap-stage-r.md](docs/roadmap-stage-r.md) · [docs/code-map.md](docs/code-map.md) · [docs/code-map-2026-12-19-delta.md](docs/code-map-2026-12-19-delta.md) · [AGENTS.md](AGENTS.md)

---

## 1. Audit Scorecard (2026-12-17 at `75e5d6d`, Updated 2026-12-20 through Wave 90)

### Codebase Footprint (Updated 2026-12-20 through `main` + Wave 90)
- **Total Workspace Rust Source (`crates/` + `apps/` on `train/2026-12-20-w90`):** **1,687** `.rs` files / **187,806** lines across 6 workspace packages (`1,487 / 1,687` files = **88.1%** at `<= 160` lines; **99.5%** of `apps/wavcraft` at `<= 160` lines, with `effect_bodies.rs` `R1.15` and all split UI test suites completed, and Waves 91–95 now driving `craft-log` and `wavcraft-automation` to `100%` `<= 160` lines):
  - `crates/core`: 1,027 files (113,631 lines, 848 `<= 160L` = `82.6%`)
  - `apps/wavcraft`: 577 files (63,947 lines, 574 `<= 160L` = `99.5%`)
  - `crates/testkit`: 31 files (3,730 lines, 22 `<= 160L` = `71.0%`)
  - `crates/craft-log`: 28 files (3,378 lines, 24 `<= 160L` = `85.7%`)
  - `crates/automation`: 22 files (2,861 lines, 17 `<= 160L` = `77.3%`)
  - `crates/craft-stage`: 2 files (259 lines, 2 `<= 160L` = `100.0%`)
- **Explicit Panic Surface (non-test production code):**
  - `.unwrap()` / `.expect(` / `panic!` / `todo!` / `unimplemented!`: **0** across all 6 crates (enforced via workspace Clippy `deny` lints).
- **`unsafe` Surface:**
  - Production core crates (`core`, `automation`, `craft-log`, `craft-stage`): **0** (`unsafe_code = "forbid"`).
  - `apps/wavcraft`: **16** occurrences, all confined to Windows-only `apps/wavcraft/src/win_acl.rs` (Win32 owner-only DACLs).
  - `crates/testkit`: **1** occurrence in Windows benchmark helper `crates/testkit/src/bin/wavcraft-bench/memory.rs:25`.
- **Concrete Production Bugs & Hazards Identified (scheduled/landed in Stage `R0`):**
  - **[MERGED in `#2098` (`R0.2`)]** **75 unchecked slice indexes** in `apps/wavcraft/src/effect_bodies/` (`body()`) + `response_graph` div-by-zero / infinite loop + `multitrack_ui` clip-waveform div-by-zero / `NaN` clamp.
  - **[MERGED (`R0.3`)]** **6 audio-thread RT/panic hazards** in `apps/wavcraft/src/player/`.
  - **6 core numeric/safety bugs**: unchecked `NaN`/`Inf` in `sesx`, `convert`, `view`; bit-shift underflow/overflow in `save` & `testkit`; missing pre-read file-size caps in `mtrecord`, `peakcache`, `shortcuts`; audio-thread marker + mutex/alloc in `mtplay` (`R0.4`).
  - **I7 whole-file-in-RAM violations**: `mtrecord` (uncapped `fs::read`), `multitrack` (`read_audio_file`), `multitrack/split` (full channel clones), `multitrack/clip_ops`, and temporary `DocState::to_audio_buffer` (`R0.8`).
  - **[`R0.5` MERGED]** Dead code & duplication: unused `mod reveal` deleted (`R0.5`); remaining shared dB/Biquad/atomic consolidation (`R0.6`) and hot-loop clone removal (`R0.7`).

### Remaining Hotspot Sizes (Post-Wave 90)
- **Remaining UI Files `> 160` Lines (`apps/wavcraft/src/`, 3 files total — 0 UI test files `> 160` lines remain):**
  - `apps/wavcraft/src/app.rs`: **17,841** lines (`R1.1`–`R1.9`)
  - `apps/wavcraft/src/main.rs`: **405** lines
  - `apps/wavcraft/src/win_acl.rs`: **177** lines (Windows-only `#![allow(unsafe_code)]`)
- **Remaining Core Monolith `> 1,000` Lines (`crates/core/src/`, 1 file):**
  - `crates/core/src/multitrack.rs`: **1,251** lines (all other 16 original `>1,000`-line core hotspots decomposed into `<= 160`-line module trees and merged on `main`).

### Instructional Annotation (`///`) & Docs Sync
- Every file touched across Waves 1–90 carries a `//!` module header and `///` doc comments on every non-test `fn`, with `cargo doc --no-deps --workspace` warning-free.
- `docs/code-map.md` and `docs/code-map-2026-12-19-delta.md` track 100% of decomposed module directories and leaf submodules through Wave 90, with Waves 91–95 (`R1.149`–`R1.158`, `R2.205`–`R2.214`) active next.

### CI, Dependencies & GitHub Issue Totals
- **CI/Build Status (`R0.1`):** `#1847` (90-min `test` timeout) and `#2090` (GitHub-hosted `macos-latest` runners across `check.yml` and `release.yml`) merged on `main` (`17/17` CI legs green across Linux, Windows, and macOS on all merged Waves 1–85 PRs). Remaining `R0.1` packaging items: `--features whisper` in `release.yml` and `craft-media` rev dedup.
- **SoundCraft Pin & Licenses:** PASS — all `soundcraft-*` crates share `1435fd28`; `craft-mp3` pinned to `f7711be`; zero GPL/LGPL/AGPL dependencies.
- **GitHub Tracker:** **461** open issues (**71** on `1.0`, **384** on `After 1.0`, **6** unmilestoned).

---

## 2. Execution Order & Parallelization Strategy (for LLM Sub-Agents)

Execute cycles in order. Within each cycle, steps listed under **Parallelizable** touch disjoint files and may be assigned to concurrent LLM agents; steps listed under **Sequential** share a file and must land in order.

| Cycle | Roadmap Scope | Steps | Parallelization Guidance | Exit Gate |
|---|---|---|---|---|
| **Cycle 0** | Critical Bugs, RT Safety & CI (`Stage R0`) | `R0.1`–`R0.8` (`R0.2`, `R0.3`, `R0.5` merged; `R0.1` CI timeout + hosted macOS merged) | **Parallel:** remaining `R0.1` (`release.yml` `--features whisper`), `R0.4` (core numeric caps), `R0.6` (shared `dsp`/`atomic`), `R0.7` (hot-loop clones), `R0.8` (I7 disk-backed multitrack). | CI green with `--features whisper` in `release.yml`, zero RT/slice/NaN/I7 bugs. |
| **Cycle 1** | UI & Tooling Hotspot Decomposition (`Stage R1`) | `R1.1`–`R1.158` (`R1.10`–`R1.138` merged on `main`; `R1.139`–`R1.148` incl. `R1.15` pushed; `R1.149`–`R1.158` active in Waves 91–95) | **Run `R1.1`–`R1.9` sequentially** (`app.rs`). Complete remaining `craft-log`, `wavcraft-automation`, and `testkit` decompositions (`R1.149`–`R1.158`) in Waves 91–95. | Every touched UI/tooling file `<= 160` lines post-`rustfmt`; identical test count & green CI. |
| **Cycle 2** | Core Engine Decomposition (`Stage R2`) | `R2.1`–`R2.214` (`R2.1`–`R2.194` merged on `main`; `R2.195`–`R2.204` pushed; `R2.205`–`R2.214` active in Waves 91–95) | **Fully parallel across waves:** 2 disjoint core/workspace modules per wave via Helium builders + Carbon adversarial verification. | Every touched core/workspace file `<= 160` lines; all public re-exports preserved; `cargo test --workspace` green. |
| **Cycle 3** | Instructional Annotations & Code Map (`Stage R3`) | `R3.1`–`R3.5` | **Fully parallel:** `R3.1`–`R3.4` touch disjoint modules (comments only). Run `R3.5` to finalize `docs/code-map.md` sync after wave trains merge. | `cargo doc --no-deps --workspace` zero warnings; 100% of `.rs` files indexed in `docs/code-map.md`. |
| **Cycle 4** | Finish v1.0 & Design Pass (`Stages 1–6`) | Finish remaining `1.0` items (`B2.9`/`#1590`, `L1.9`–`L1.19`, `K4.5`–`K5.4`, `M1.6`–`M4.6`, `S5.6`–`S5.7`), then `Stage 6` (`S6.1`–`S6.9`) | `K4`/`K5`, `L1`–`L5`, `M1`–`M4`, and `S5.6`/`S5.7` advance in parallel once `L1.9` lands. `S6.1` → `S6.2` → parallel `S6.3`–`S6.8` (`#1726`–`#1731`) → owner sign-off `S6.9`. | All 75 v1 items complete, 3-hour soak passes (`< 1536 MB` RSS, `0` underruns), `S6.9` signed off → ship **1.0**. |
| **Cycle 5** | Horizon Wave (`Stage 7: P1–P6`) | `P1.1`–`P6.2` (13 steps, pending owner ruling Q13) | **Parallel after Q13:** `P1`, `P3`, `P4`, `P5`, `P6`; run `P2` after `L3.3`/`L4.3`. | Approved Horizon features shipped (in 1.0 or 1.1 wave per Q13). |
| **Cycle 6** | Audition Parity (`Stages 8–9`) | `Stage 8` (`T0`–`T7`) & `Stage 9` (`T8`–`T9`, `#1291`, triaged community requests) | Prioritize `T0` (`C322` disk-backed `SampleSource`) and `#1291` (SoundCraft bump) first, then parallel feature tracks. | Post-1.0 releases tracked against the 384 `After 1.0` issues and `docs/roadmap-audition-parity.md`. |

---

## 3. Standard Sub-Agent Execution Protocol

Every LLM picking up a single step from [docs/roadmap-stage-r.md](docs/roadmap-stage-r.md) or [ROADMAP.md](ROADMAP.md) MUST follow these 6 steps in order:

1. **Claim the step & verify blockers:** Pick the lowest-numbered unblocked step from the active cycle. If it has a GitHub issue, confirm it is not already `in-progress` and add the `in-progress` label before coding (`AGENTS.md` rule 2).
2. **Read the exact target context first:** Inspect only the files and line ranges listed in the step row, plus their entries in `docs/code-map.md` and any referenced test files. Check `tools/checks/*.sh`, `include_str!` callers, and `apps/wavcraft/src/theme/tests.rs` (`ui_sources()`) before splitting any module.
3. **Touch ONLY the listed files:** Execute the step's **Exact Instructions** verbatim. Keep every touched or new `.rs` file at `<= 160` lines post-`rustfmt`, include a `//!` module header and `///` on every non-test `fn`, and never introduce `.unwrap()`, `.expect(`, `panic!`, `todo!`, `unimplemented!`, `unsafe`, whole-file RAM reads (I7), or private details (`AGENTS.md` rule 8).
4. **Preserve module mounting invariants:** Any file mounted via `#[path = "<name>.rs"]` (such as `app.rs` test modules) or integration/example roots (`tests/<name>.rs`, `examples/<name>.rs`) must declare child submodules with explicit `#[path = "<stem>/<child>.rs"] mod <child>;` and update any `Command::new(current_exe()) --exact` test filters.
5. **Run the full verification gate locally:**
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```
6. **Update `ROADMAP.md` & `docs/code-map.md`:** Record moved or newly created `.rs` files in `docs/code-map.md` / `docs/code-map-2026-12-19-delta.md` and `docs/roadmap-stage-r.md`.

---

## 4. Tracker Housekeeping Checklist

- [ ] Close `#38` (`G3` complete), `#60` (resolved by `S5.8` `#1700`), and `#1581` (duplicate of `#1590`).
- [ ] Review `#1836` (`K4.5` / `#1668`).
- [ ] Unblock / record hardware runs on `#1676` (`M2.6`), `#1590` (`B2.9`), `#1634` (`N1.7`), and `#1635` (`N3.6`).
- [ ] Triage unmilestoned community feature requests `#1337`, `#1555`, `#1630`, `#1631`, and `#1708` onto `After 1.0`.
