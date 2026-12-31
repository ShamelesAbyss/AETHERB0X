# Operation Ethelia — Architecture & 21-Subsystem Engine Audit

**Audited Baseline:** `EIDOLITH v0.7.0 — PROMETHEUS` (`6851ad796e3737eb67159230f6e91e65a071a9bf`) / `origin/main` (`5da27120a8d7e2ed52daa258dbac997a69aa4c5b`)  
**Isolation Guarantee:** `engine/eidolith-ethelia` sits as an **opt-in standalone sibling crate** beside `engine/eidolith-prometheus`. Zero lines of code were modified in `engine/eidolith`, `engine/eidolith-horizon`, `engine/eidolith-ffi`, `engine/eidolith-prometheus`, `android/`, `native/`, `tools/`, or `VERSION`.

---

## 1. Audit Across All 21 EIDOLITH Subsystems

| # | Subsystem | Location in `v0.7.0` | How `eidolith-ethelia` Integrates | Duplication? |
| --- | --- | --- | --- | --- |
| 01 | **GENESIS** | `eidolith::genesis`, `eidolith::genesis_alife` | Composed conceptually with `EtheliaEcosystemWorld`; preserves WorldForge I & ALife untouched | None |
| 02 | **HEREDITAS** | `eidolith::hereditas` | Uses `GenomeSchema`, `GeneSpec`, `Genome`, `HEREDITAS_V2_VERSION` (`32`-gene schema) AND `recombine_v1` in Demo E | **Directly reused** |
| 03 | **CORTEX** | `eidolith::cortex` | `CognitiveCompanionSim` creates real recurrent `CortexRuntime` agents (`12->16->8`), observes snapshots, infers actions, records outcomes & runs bounded Hebbian updates | **Directly reused** |
| 04 | **MNEMOSYNE** | `eidolith::mnemosyne` | Uses `MemoryStore` (`MemoryBudgetConfig::compact()`) with `record_social_interaction`, `record_episode`, and `record_spatial` | **Directly reused** |
| 05 | **ENTROPY** | `eidolith::entropy` | Preserved untouched; future habitat-perturbation bridge | None |
| 06 | **CHRONOS** | `eidolith::chronos` | Mirrors CHRONOS fold/unfold identity preservation pattern via `SimLodLevel` + `identity_vault` | Complementary |
| 07 | **ATLAS** | `eidolith::atlas` | Preserved untouched; `EtheliaSeedKey` keys by `(region_x, region_y)` compatible with ATLAS coordinates | Compatible |
| 08 | **AEGIS** | `eidolith::aegis_governor`, `eidolith::aegis` | `EtheliaEcosystemWorld` respects `AegisProfile::ceilings().max_particles` | **Directly reused** |
| 09 | **LUMEN** | `eidolith::lumen_aion`, `eidolith::lumen_atmosphere` | Preserved untouched; glow-on/glow-off baking keeps straight-alpha sprite compatibility with LUMEN 2D lighting | Compatible |
| 10 | **NEXUS** | `eidolith::nexus` | Preserved untouched; zero overhead when Ethelia is not depended on | Compatible |
| 11 | **ORACLE** | `eidolith::oracle` | `EtheliaEcosystemWorld` records `OracleTickRecord` snapshots into a bounded `OracleFlightRecorder(128)` ring buffer | **Directly reused** |
| 12 | **WORLDFORGE** | `eidolith::worldforge` | Preserved untouched; ready for habitat query coupling via `FloraEnv`/`WorldPlan` | Compatible |
| 13 | **COSMOGENESIS** | `eidolith::worldforge::cosmogenesis` | Preserved untouched (retains PR #14 debug overflow fix) | Compatible |
| 14 | **MORPHOS** | `eidolith_prometheus::morphos` | Directly uses `SdfScene`, `SdfHit`, exact analytical SDF primitives, `raymarch`, `soft_shadow`, `ambient_occlusion`, `sdf_normal`, `extract_isosurface`, `MorphosGenome` | **Directly reused** |
| 15 | **CHROMA** | `eidolith_prometheus::chroma` | Maps anatomical materials to `MaterialId` families and extends with biological patterns + dynamic 28-swatch OKLab palettes | Extended cleanly |
| 16 | **FLORA** | `eidolith_prometheus::flora` | Preserved untouched; `BotanicalAmbulatory` complements Prometheus flora | Complementary |
| 17 | **ANIMA** | `eidolith_prometheus::anima` | Directly reuses `solve_two_bone_ik` and `solve_fabrik`; generalizes contact pinning from biped to `2/4/6/8`-legged CPG rigs | **Directly reused** |
| 18 | **ICONOGRAPH** | `eidolith_prometheus::iconograph` | Directly reuses `BakeConfig`, `BakeOutput`, `AtlasFrame`, `pack_atlas`; adds per-species OKLab palette quantizer | Extended cleanly |
| 19 | **SONORA** | `eidolith_prometheus::sonora` + `eidolith::resonance_acoustics` | Reuses `ACOUSTIC_SAMPLE_RATE`, `AcousticPath`, `AudioBusId`, `BusMixer`, `synthesize_modal_impact`, `stamp_stereo`, `write_pcm16_wav` | **Directly reused** |
| 20 | **ARGUS** | `eidolith_prometheus::argus` | Complementary silhouette/contrast/pin-drift validators extended to all 16 Bauplans + glow-off gate | Extended cleanly |
| 21 | **DAEDALUS** | `eidolith_prometheus::daedalus` | JSON blueprint/package schemas (`ethelia.blueprint.v1`, `ethelia.creature_package.v1`) follow pure-Rust SHA-256 stamped design | Aligned |

Additional core reuse: `eidolith::parallel::{map_indexed_deterministic, ParallelConfig}` powers deterministic 4-thread batch rendering in Demo A and 1,000,000-seed streaming in Demo F.

---

## 2. Four-Level Simulation LOD Architecture

| Level | Representation | Typical Work | Continuity Contract |
| --- | --- | --- | --- |
| **Level 0 — Dormant** | Compact integer regional counts (`aggregate_counts`) | Zero per-individual updates | `identity_vault` retains all named/rare entities & `MNEMOSYNE` memories verbatim |
| **Level 1 — Regional Ecology** | Trophic biomass & population scalars | Holling II feedback + drought/migration | Exact integer individual count conservation across fold/unfold |
| **Level 2 — Active Individuals** | `ActiveEcoEntity` + `CortexRuntime` + `MemoryStore` | Local habitat steering, utility/neural decisions, visitor trust arcs | Bounded memory (`MemoryBudgetConfig::compact()`) |
| **Level 3 — Full Artistic** | Compiled `OrganismSdf`, CPG+IK/FABRIK skeleton, sprite frame & `SONORA` voice cues | Offline bake or shared-template OKLab runtime instancing | Resample phase from velocity; zero double-applied root displacement |

---

## 3. Honest Maturity Classification Matrix

| Capability | Status | Verification Evidence |
| --- | --- | --- |
| `eidolith-ethelia` core library (12 modules, 0 unsafe, 0 ext crates) | **Verified Implementation (Host)** | Clippy `-D warnings` clean; debug + release test suites pass |
| 16-Bauplan SDF anatomy + 28-swatch OKLab baking + glow-off QA | **Verified Implementation (Host, Offline)** | `108/108` Demo A pass; `16/16` unit test pass with `0` orphans |
| Multi-leg CPG + 2-bone IK + FABRIK (`2/4/6/8` legs + serpent) | **Verified Implementation (Host)** | `0.000000 px` foot-pin drift, `0.0000 m` ground penetration across Demo B & C |
| `CORTEX` + `MNEMOSYNE` companion trust arcs | **Verified Implementation (Host)** | Real `CortexRuntime` + `MemoryStore`; verified divergence (`1.000` vs `0.339`) |
| 1,000,000-seed batch evaluator & compact `ETH1` codec | **Verified Implementation (Host)** | `1.377 s`, `726,289 org/s`, `100.000%` valid, `0/100,000` sampled dupes |
| Clean-room bit-exact reconstruction (`demo_reconstruct_ethelia`) | **Verified Implementation (Host)** | `6/6` SHA-256 matches across isolated temp dirs |
| Compressed pure-Rust PNG encoder (`png_fast`) | **Verified Implementation (Host)** | `1.26 MB` total across all 15 showcase plates |
| Interactive HTML5/Canvas/WebAudio Discovery Observatory | **Demo-Only (Offline Browser App)** | Self-contained `16,981 B` HTML file; no server required |
| Portable `ethelia.creature_package.v1` exporter | **Verified Offline Exporter** | `atlas.png`, `glow_off_preview.png`, `geometry.obj`, `contacts.json`, `blueprint.json`, `package_manifest.json` |
| Consumer `RuntimePackageLoader` inside downstream games | **Not Yet Built (Out of Scope)** | Downstream integration strictly prohibited in Operation Ethelia |
| Physical `Pixel 10 Pro Fold` (GrapheneOS) FPS / RAM / thermals | **`UNMEASURED`** | No physical device attached; keep SDF baking offline until profiled |
| Real-time GPU/Vulkan SDF creature raymarching on mobile | **Experimental / Deferred** | Offline bake + `SharedSpeciesTemplate` OKLab instancing recommended today |
