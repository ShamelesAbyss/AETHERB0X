# AETHERB0X changelog

## 0.8.0 · Dominion · Android build 9

- Independent founding populations, inherited lineage, optional mixed settlement and two ways to found a Rivetkin Goblin town.
- Read sovereign borders, contested ground and sea influence. Follow live formations, check their orders and see which court controls each district.
- New regional architecture, distinct colony names, four rotating crops, wildlife corridors and harvest celebrations in Everbloom.
- Preserve established world rules and rebuild outdated development caches from portable journals. [Full notes, play instructions and eight compatible saves](apps/aetherbox/RELEASE_NOTES_v0.8.0.md)

## 0.7.0 · Pandæmonium · Android build 8

- Follow a resident from an unanswered petition to a public hearing or a breach. Towns can answer with a truce, a relief ship or a paid fort.
- Inspect recent deeds, plant again after a creature falls and watch the returning courier who can persuade an army to turn around.
- Five guided camera routes, animated creatures, reflected sails and cultural equipment. [Features, demonstrations, compatibility and limitations](apps/aetherbox/RELEASE_NOTES_v0.7.0.md)

## 0.6.0 · Rise of Empires · Android build 7

- Growing settlements, thousands of workers, autonomous expansion, territorial conflict, moving formations and naval trade.
- Local checkpoints, private rolling worlds and the opt-in Pantheon. [Detailed notes](apps/aetherbox/RELEASE_NOTES_v0.6.0.md) · [Release](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.6.0)

## 0.5.0 · Living History · Android build 6

- Follow residents, review family history and reopen a favorite across sessions. [Detailed notes](apps/aetherbox/RELEASE_NOTES_v0.5.0.md) · [Release](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.5.0)

## 0.4.0 · First Light · Android build 5

- Watershed and a three-settlement start with autonomous farming, ecological placement, animated coastal water and a replay-derived Chronicle.
- Expanded camera range, specimen following, a per-slot favorite, fullscreen observation and safer backup imports.
- Deterministic ARM64 packaging, a separate emulator ABI, Java instrumentation, signed test upgrades and hosted capture. The EIDOLITH v0.8.0 pin remains intact.
- [Detailed release notes](apps/aetherbox/RELEASE_NOTES_v0.4.0.md) · [Chronicle](docs/first-light/CHRONICLE.md) · [Integration PR](https://github.com/ShamelesAbyss/AETHERB0X/pull/5)

## Earlier Android releases

- [0.3.0 · Living Worlds · build 4](apps/aetherbox/RELEASE_NOTES_v0.3.0.md)
- [0.2.1 · build 3](apps/aetherbox/RELEASE_NOTES_v0.2.1.md)
- [0.2.0 · build 2](apps/aetherbox/RELEASE_NOTES_v0.2.0.md)
- [0.1.0 · build 1](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.1.0)

# EIDOLITH engine changelog

## 0.8.0 — Ethelia (The Infinite Bestiary)

Official release promoting **Operation Ethelia** (`engine/eidolith-ethelia`, `#![forbid(unsafe_code)]`, zero external crates, zero third-party models/assets, 100% original procedural audio) with full Phase I Engineering Hardening and unified `0.8.0` crate promotion across `eidolith`, `eidolith-horizon`, `eidolith-ffi`, `eidolith-cosmogenesis-3d`, `eidolith-prometheus`, and `eidolith-ethelia`. Preserves all `v0.7.0`–`v0.2.0` C/C++ ABIs, save codecs, `nexus.rs` minor version `6`, and Android 2D isolation (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`, `HAS_ETHELIA_SYMBOLS=0`).

### Hardened & Qualified in Ascension (`v0.8.0`)
- **Ecological Integrity (`ecosystem_sim.rs`):** Removed all artificial positive population lower floors; consumers below `0.5` go genuinely extinct to exact `0.0` with zero spontaneous resurrection. Added depletable seed/spore banks, explicit `recolonize_from_neighbor`, `EcosystemRegime::{Normal, SevereDrought, CatastrophicCollapse}`, `oracle_enabled` read-only hash parity, and full `L0 <-> L1 <-> L2 <-> L3` LOD conservation (5,000-tick `Normal` + 1,300-tick collapse tests).
- **Genetic Integrity (`blueprint.rs`, `error.rs`):** Added typed `EtheliaError` and checked `try_from_u8` discriminants; upgraded `ETH1` to lossless **v2 (`228 B` exact, IEEE-754 `f32` genes + lineage + env + affliction + IEEE CRC-32)** with strict `from_compact_bytes` decoder; added `recombine_v2` calling `eidolith::hereditas::reproduce_sexual`; documented `to_hereditas_u16` accurately as a quantized `[0..=1000]` compatibility projection.
- **Honest IK Locomotion & SDF Attachment (`locomotion.rs`):** Fixed pre-IK contact bug so `LimbContact::world_pos` records actual IK-solved `solved_end` (`0.000000–0.000001 px` drift); fixed serpentine vertebra spacing before `solve_fabrik` (`0.000000` stretch ratio, strict `<= 0.05` bound for all 16 Bauplans); added `verify_skeleton_geometry_attachment` across all `16 × 7 = 112` Bauplan × life-stage combinations.
- **Independent Pure-Rust PNG Decoder & Package Validator (`png_fast.rs`, `foundry.rs`):** Added zero-dependency `decode_rgba_png` (`BTYPE = 00/01/10`, CRC-32, Adler-32, unfilters `0..=4`, `4096×4096` / `32 MiB` caps), `blueprint.eth1` + `files_sha256` inside `package_manifest.json`, and `validate_portable_package` (`14.91 ms` host).
- **Expanded Verification & Benchmarks:** `12/12` `ethelia_validation` tests (dbg/rel), `12/12` bit-exact SHA-256 reconstruction (`ethelia-0.8.0`), `7/7` bit-exact Prometheus reconstruction (`prometheus-0.8.0`), repeated Million-Seed (`481,723.8 org/s`, `228 B` lossless `ETH1` v2, `0/100,000` dupes), `demo_ascension_benchmarks` (`305.8×` template instancing speedup at `48×48`), `7/7` MSVC 2022 `/W4 /WX` C11/C++17 ABI tests, and Android `arm64-v8a` (`28,966,528 B`, `HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`, `HAS_ETHELIA_SYMBOLS=0`). Horizon Lab bumped to `versionCode = 11`, `versionName = "0.8.0-ethelia"`.

### Added
- **Opt-in `eidolith-ethelia` (`ethelia-0.8.0-rc1`):**
  - `taxonomy` & `blueprint`: 8 domain-separated 64-bit SplitMix64 streams (`Taxonomy`, `Morphology`, `Skeleton`, `MaterialChroma`, `BehaviorCortex`, `AudioSonora`, `Rarity`, `CosmeticDetail`), 11 fictional Kingdoms, 16 parametric Bauplans, phonotactic binomial nomenclature, 32-gene `eidolith::hereditas` v2 schema + lossless `u16` v1 recombination bridge, 7 developmental life stages, interchangeable `AfflictionProfile` presets, tunable `DiscoveryTuning` rarities, Froude biomechanical coherence solver, and compact `102 B` `ETH1` binary codec.
  - `anatomy`, `chroma_bio` & `png_fast`: Bounding-sphere-culled 3D SDF compiler for all 16 Bauplans (including Chladni standing-wave shells), per-species 28-swatch OKLCh/OKLab palettes, 8 biological surface marking functions, glow-on/glow-off aesthetic gate, and pure-Rust RFC 1951 Fixed-Huffman LZ77 PNG compressor.
  - `locomotion`, `foundry` & `bio_sonora`: Coupled CPG multi-leg gaits (`2/4/6/8` legs) with world-locked analytical 2-bone IK (`0.000000 px` stance foot-pin drift) + serpentine FABRIK, generic N-legged Atelier `contacts.json` export, portable `ethelia.creature_package.v1` exporter, `SharedSpeciesTemplate` OKLab runtime instancing (`590×` faster than 3D raymarching), and anatomy-coupled 48 kHz stereo vocalizations & choirs reusing `eidolith::resonance_acoustics`.
  - `behavior`, `ecosystem_sim`, `metrics` & `observatory`: 16-trait personality vectors, recurrent `eidolith::cortex::CortexRuntime` + bounded `eidolith::mnemosyne::MemoryStore` visitor trust arcs, Holling Type-II predator-prey ecology with exact `Level 0 ↔ 3` LOD count & named-identity conservation (`AEGIS`/`ORACLE` integrated), silhouette IoU & 64-bit `dHash` diversity metrics, illuminated natural-history specimen plates, and a self-contained offline HTML5/Canvas/WebAudio Discovery Observatory.
- **Nine reproducible flagship demonstrations** (`demo_a_first_hundred` .. `demo_h_extraordinary_unknown` + `demo_reconstruct_ethelia`), including the **Million-Seed Experiment** (`1,000,000` organisms evaluated in `1.377 s` = `726,289 org/s`, `100.000%` valid, `0/100,000` sampled hash duplicates), **Symphonic Morphogenesis** (Chladni Xenomorphs synchronizing via trust-weighted Kuramoto oscillators, `R: 0.297 → 0.997`), and **6/6 bit-exact SHA-256** clean-room reconstruction.
- **Documentation & CI:** Added complete archive in `docs/ethelia/` (`README.md`, `ARCHITECTURE_AND_ENGINE_AUDIT.md`, `MATHEMATICAL_SPECIFICATION.md`, `RESEARCH_ARCHIVE.md`, `DIVERSITY_AND_BENCHMARKS.md`, `VISUAL_GALLERY.md`, `DOWNSTREAM_INTEGRATION_GUIDE.md`) and `eidolith-ethelia` Clippy, release tests, and clean-room reconstruction checks in `.github/workflows/verify.yml`.

## 0.7.0 — Prometheus

Integrates **Operation Prometheus** as the opt-in standalone pure-Rust crate `engine/eidolith-prometheus` (`#![forbid(unsafe_code)]`, zero external crates, zero third-party models/assets, 100% original procedural audio) and fixes the Cosmogenesis `PassInspector::inspect_rect` debug multiplication overflow while preserving 100% of `v0.6.0 — AION` APIs, save codecs, C/C++ ABIs, binary sizes on minimal profiles, and Android 2D-only isolation (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`).

### Added
- **Opt-in `eidolith-prometheus` (`prometheus-0.7.0`):**
  - `morphos`: 3D SDF scene graph, smooth CSG, raymarcher, soft shadows, AO, surface-nets `.obj` extraction, `MorphosGenome::from_aion_hereditas_values`.
  - `chroma`: 11 seamless procedural PBR materials, deterministic 2D Gray-Scott reaction-diffusion, tangent-space normal/height/roughness/emission synthesis, `CosmoMatter`/`MaterialAppearance` bridges, 5-mode resonant acoustic properties.
  - `flora`: 4 parametric L-system + golden-angle phyllotaxis species coupled to `EcoPatch`.
  - `anima`: 15-bone `Mycelith` rig, analytical 2-bone IK, FABRIK, world-space foot pinning, 5 clips (34 frames), Atelier-compliant `contacts.json`.
  - `iconograph`: orthographic G-buffer renderer, OKLab palette quantization, material-aware Bayer 4×4 dithering, hue-shifted selective outlines, orphan cleanup, glow-off toggle, `2 px` extruded-gutter straight-alpha atlas packing.
  - `sonora`: 5-mode modal impact synthesis, `jsfxr`-style SFX synth, dual-formant vocal tract synthesizer, adaptive soundscape reusing `eidolith::resonance_acoustics`.
  - `argus` & `daedalus` & `png`: silhouette/temporal QA, walk pin drift verifier, `WorldPlan` & single-biome placement probes, SHA-256 `DAEDALUS` JSON specs, pure-Rust PNG encoder.
- **Five reproducible flagship demonstrations** (`demo_a_first_forest` .. `demo_e_reconstruction_test`) with curated galleries (`docs/prometheus/assets/`), portable relative paths, and **7/7 bit-exact SHA-256** clean-room reconstruction (`1,228.67 ms`).
- **Documentation & CI:** Added `docs/release-v0.7.0.md`, `docs/prometheus/BENCHMARKS_V070.md`, `docs/prometheus/DOWNSTREAM_ADOPTION_GUIDE.md`, and `eidolith-prometheus` verification steps in `.github/workflows/verify.yml` (`host` job only; `android` job unchanged).

### Fixed
- **Cosmogenesis `PassInspector::inspect_rect` debug overflow (`pipeline.rs:589`, PR #14):** Replaced unchecked `u64::from(spec.id) * 0x9E37_79B9_7F4A_7C15` with explicit `.wrapping_mul(...)` and added `pass_inspector_debug_release_parity_and_boundary_seeds` (`12/12` pass in debug and `--release`).

### Compatibility
- Zero growth in `renderer-only` (`12.88 MiB`) and `minimal-headless` (`14.05 MiB`) MSVC release libs; exact `v0.6.0`/`v0.5.0` deterministic hashes retained on `AION_MIXED` (`3a856a2516301d5c`) and `NOOSPHERE` consumer fixtures (`3148d31584b53c73`, `97e409ce68ff0b7f`).
- Horizon Lab Android bumped to `versionCode = 10`, `versionName = "0.7.0-prometheus"` (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`).

## 0.6.0 — Aion

Unifies EIDOLITH into a modular, endurance-proven eight-system engine (`#![forbid(unsafe_code)]`, zero external crates in `engine/eidolith` and `engine/eidolith-horizon`, MSRV `1.70+`, deterministic CPU reference execution) with explicit Cargo feature profiles (`minimal-headless`, `renderer-only`, `full-simulation`) and the additive versioned `eidolith_aion_v1` C11/C++17 SDK. Preserves 100% of `v0.5.0 — NOOSPHERE` and `v0.4.0 — LEVIATHAN` modules (`src/aegis.rs` and `src/genesis.rs` untouched), save codecs, and C ABIs.

### Added
- **CHRONOS (`eidolith::chronos`, `CHR1` v1):** Extends `hyperion.rs` with per-region clocks, bounded deferred events, multi-observer interest points, priority overrides, boundary hysteresis, `NamedIdentityVault`, idempotent `IrreversibleEventLog`, bounded dormancy catch-up, and `1/2/4/8`-worker parity.
- **ATLAS (`eidolith::atlas`, `ATLS` v1):** Bounded async streaming with prioritized queues, duplicate coalescing, epoch cancellation & stale-result rejection, negative coordinates, `CameraOriginRebaser`, serial worker-loss fallback, `StorageFull` dirty-edit preservation, and two-generation CRC-32 rollback recovery.
- **AEGIS Governor (`eidolith::aegis_governor`):** `Efficiency` / `Balanced` / `Performance` / `Overdrive` profiles, overrides bounded by OS limits, optional host telemetry, missing/stale fallbacks, hysteresis, pause/resume/resize, and worker-pool failure fallback.
- **LUMEN II (`eidolith::lumen_aion`, `native/lumen/`, `native/aion-vk/`):** Standalone capability-based 2D pipeline (`renderer-only` has zero sim deps), 68-byte `LumenQuadInstance`, regional environment blending, interrupted blend/animation continuity, culling/batching, fallbacks, upgraded SPIR-V shaders (`FX_SHADOW_OCCLUDED`..`FX_POST_TONEMAP`), and RTX 4070 / Lavapipe Vulkan verification probe (`seam_ok=1`, `recovery_exact=1`).
- **GENESIS ALife (`eidolith::genesis_alife`, `GNS2` v1):** Unites `CORTEX`, `HEREDITAS`, `MNEMOSYNE`, and habitats with life stages, trophic roles, sexual/asexual energy-conserving birth, `FrozenModelFallback` vs `BoundedAdaptation`, privacy isolation, caps, and full `GNS2` restoration of adaptation mode and `LineageRegistry`.
- **ENTROPY (`eidolith::entropy`, `ENT1` v1):** Coupled 8-stage fixed-point environmental physics (`TopDownPlanar` / `SideViewVertical`), connected pressurized chambers, freeze-thaw hysteresis, erosion/sediment conservation, firebreaks & saturated ground, bounded structural collapse, opposing influence fields, and `1/2/4/8`-worker parity.
- **NEXUS (`eidolith::nexus`, `eidolith-ffi::aion_v1`):** Modular Cargo features, `CapabilityRegistry` dependency validation, single-owner lifecycle & thread-affinity guards, transactional `AICK` v1 checkpoint envelope, and C11/C++17 SDK (`eidolith_aion_v1.h`, `eidolith_aion.hpp`).
- **ORACLE (`eidolith::oracle`):** Strictly read-only profiling (`+0.38%` overhead at `stride=16`, exact disabled==enabled parity), fixed-capacity flight recorder, `MetricValue::{Observed, Estimated, Unavailable}`, saturating counters, `compare_runs`, and bounded JSON/CSV exporters.

### Fixed & Verified
- **`CORTEX` subnormal decay guard (`src/cortex.rs`):** Added `flush_subnormal(v: f32)` in `apply_learning_budgeted` and `update_eligibility_traces`, eliminating the `v0.5.0` 10-minute x86 subnormal trap collapse (`494 → 3,612.1 ticks/s` sustained tail, `2,167,253` vs `567,625` total ticks, `0 B` growth, identical `max_dL1 = 23.638`). Disclosed trade-off: `N01_32n_rec_learn_1000` `+15.1%`, `N07` `-10.7%`.
- **Endurance proof:** 30-minute AION mixed-workload soak (`1,800.00 s`, `6,743,019` ticks, `20/20` cold restores, fault injection, `0 B` growth after `t=120s`, `h2o_drift=0`, `sed_drift=0`, `named_intact=7`).
- **Compatibility:** Exact `v0.5.0` deterministic hashes retained on `noosphere_civilization_scenario` (`c220589997c1c480`) and `noosphere_consumer_validation` (`3148d31584b53c73`, `97e409ce68ff0b7f`). Horizon Lab Android bumped to `versionCode = 9`, `versionName = "0.6.0-aion"`.

## 0.5.0 — Noosphere

Extends EIDOLITH `v0.4.0 — LEVIATHAN` with six coordinated, pure safe Rust (`#![forbid(unsafe_code)]`, zero external crates, MSRV `1.70+`) subsystems for evolving worlds and adaptive artificial minds, plus the additive `eidolith_noosphere_v1` C11/C++17 SDK. Preserves all prior LEVIATHAN modules, ABIs, and PR #10 Phase 1 primitives.

### Added
- **CORTEX (`eidolith::cortex`):** Shared immutable CSR network templates (`MAX_HIDDEN = 512`, `MAX_EDGES = 8,192`), contiguous per-agent state slabs (`632 B/agent` at `20,000` frozen `32n` recurrent agents), generation-checked handles (`world_id` tagged), `Dense`/`SparseCsr` bit-exact parity, deterministic `1/2/4/8`-thread batch inference, masked-softmax three-factor policy-gradient eligibility-trace learning (`executed_action`, EMA `reward_baseline`, local hidden credit), `infer_explored()`, and full learner-state snapshot/restore roundtrips.
- **HYPERION (`eidolith::hyperion`):** Persistent bounded `HyperionExecutor` worker pool (`4.4×` faster than per-call scoped threads at `8t` on `16,384` items with exact hash parity) with RAII `BatchChunkGuard` panic-unwind ordering and full-generation `recover_workers()`, plus an 8-phase deterministic `HyperionWorld` with stable 64-bit `EntityId`, move deduplication, atomic cross-chunk migrations, bounded spatial queries, fairness aging, residency-capped sorted cross-region mailboxes, `4096×4096` qualified / `8192×8192` stretch addressable worlds, and explicit `Full/Reduced/Dormant/RegionalAggregate` counts.
- **HEREDITAS (`eidolith::hereditas` v2 additive):** Versioned `GenomeSchema` (numeric + categorical + dominance rules), `NeuralGenomeDescriptor`, deterministic `express_phenotype`, asexual/sexual recombination, `LineageRegistry`, `DiversitySummary`, and `ResearchFitnessHarness`.
- **MNEMOSYNE (`eidolith::mnemosyne`):** Six bounded typed memory banks (working, spatial, associative, episodic, social, skill), strict privacy boundary, range-checked social transfer, `MNM1` v2 codec with legacy `v1 → v2` migration, backward-compatible `BRN1` learner-state persistence, `GEN1`/`ENCP` packaging, CRC-32 integrity validation, transactional restore, and thread/crash-safe atomic file commits (`AtomicU64` unique temp + `create_new` + `sync_all` + atomic rename).
- **BIOSPHERE II (`eidolith::biosphere_v2`):** Explicit `TopologyMode::{TopDownElevation, SideViewGravity}` (`SideViewBiosphereAdapter`), lazy `4096×4096` qualified / `8192×8192` experimental stretch sparse chunks, monotone slosh-free water equalization, exact integer water conservation ledger, double-buffered cross-chunk flux, fire/lava/ice/regrowth, protected structures, `harvest_vegetation()`, `sense_directional()`, `BSP2` sparse delta codec (`8,799 B` invariant across `256²..8192²`), and strictly read-only render snapshots.
- **SYNAPSE (`eidolith::synapse`):** Strictly read-only `NeuralSnapshot`, `SimulationTelemetrySnapshot` (`+4.7%` overhead with sampled full hash, exact disabled==enabled state hash parity), bounded `GraphPacket` + LUMEN II `OverlayQuad` projection, `HeatmapPacket`, fixed-capacity `FlightRecorder`, and JSON/CSV exporters.
- **Additive C11/C++17 SDK (`eidolith_noosphere_v1`):** `eidolith_noosphere_v1.h`, `eidolith_noosphere.hpp` (including `restore_checkpoint`), `src/noosphere_v1.rs` (including `eidolith_noosphere_restore_checkpoint_v1`), C11/C++17 conformance tests, Linux x64 CI (`-fsanitize=undefined`), and Android ARM64 `libeidolith_ffi.a` (`HAS_NOOSPHERE_SYMBOL=1 HAS_RESTORE_SYMBOL=1 HAS_LEVIATHAN_SYMBOL=1 HAS_3D_SYMBOLS=0`, 16 KiB `0x4000` ELF alignment).
- **Examples & Grand Trials:** `noosphere_quickstart_examples`, `noosphere_civilization_scenario` (8-seed 5-cohort learning study), `noosphere_consumer_validation` (4/4 fixtures: DEMIURGE/NOEMA/VESPERWAKE/Tactical), `noosphere_tactical_alife_scenario`, `noosphere_grand_trials` (N01–N08 with configurable `--soak-secs`, verified `600.00s` continuous soak), and `tests/noosphere_integrated.rs`.

## 0.4.0 — Leviathan

Expands EIDOLITH with eight pure safe Rust (`#![forbid(unsafe_code)]`, zero external crates, MSRV 1.70+) reusable simulation subsystems, deterministic `std::thread::scope` parallelism, upgraded LUMEN II Vulkan shaders (`kMaxOverlayQuads = 16,384`), and the additive `eidolith_leviathan_v1.h` C ABI.

### Added & Upgraded
- **KINETICS II (`eidolith::kinetics_v2` & `eidolith::kinetic`):** Fixed `SpatialGrid` O(1) bucket linking with stack-deduped culling (zero heap alloc); added `KineticsWorld2D` SoA physics with generational handles, `Aabb`/`Circle`/`CapsuleY`/`Obb` colliders, swept segment/circle-vs-AABB TOI & sub-stepped CCD (`max_step <= 0.20`), slopes (45°/26.5°), one-way drop-through, moving platforms with rider carry & crush guard, mass-weighted impulse + Coulomb friction, dedicated knockback channel, Archimedes buoyancy + quadratic fluid drag + currents, XPBD fracture ropes, tangential-conserving grappling pendulum, dynamic hitboxes, and `EK2V2` codec.
- **Projectile Supremacy (`eidolith::projectiles`):** Zero-allocation generational SoA `ProjectileWorld2D` (default `2,048`, max `8,192`) covering all 13 projectile archetypes concurrently, swept terrain/target CCD, piercing ring, ricochets, homing, directional shield block, melee deflection, precision parry reflection (`1.25×` speed, `1.5×` damage), terrain-occluded AoE blasts emitting `TerrainReactionRequest`, and 5 `ProjectileFormation` generators.
- **Physical Combat Engine (`eidolith::combat`):** 360° directional `WeaponClass`/`SwingTrajectory` swept melee arcs with wall LoS occlusion, multi-enemy deduplication, locomotion-orthogonal combat readiness (ground/jump/fall/swim/climb/flight/grapple/mount), guard/parry/counterattack, poise/stagger, armor + elemental resistances, fixed `[StatusSlot; 6]` DoTs, 4 elemental status synergies (`Conduct`, `Conflagrate`, `Shatter`, `ThermalShock`), and bounded `CombatEventBuffer`.
- **Intelligent Hostile Ecosystems (`eidolith::ecosystem`):** Zero-alloc SoA `EcosystemWorld2D` (1,000+ entities) with LoS-occluded vision cones, acoustic hearing impulses, threat tables, pack alerts/flanking, ambush/retreat/predator-prey ecology, 6 locomotion navigators (`Ground`/`Flight`/`Aquatic`/`Burrow`/`Climb`/`LargeBoss`), budgeted flat-buffer `PathRequestQueue` (`256` node expansions/tick), and 4-tier activation (`Near`/`Mid`/`Far`/`Background` 1 Hz ledger).
- **Boss Engine Expansion (`eidolith::boss_engine`):** Multi-stage phase transitions/enrage, ring-buffered arc-length connected `SegmentedChainRig`, destructible armor/appendages exposing weak points & disabling attacks, `FlightManeuver`/`GuardianStance`/`SubterraneanSpline` rigs, `AdaptiveDirector`, and guaranteed readable telegraph/opening windows.
- **WorldForge Living Terrain (`eidolith::living_terrain`):** Sparse `16×16` dirty-chunk overlay (`[u64; 4]` bitmask, `tzcnt`), integer conservation audit, falling sand/silt/ash + gravel arch jam, water `0..=1000` + hydrostatic column head + waterfalls, viscous lava + water-lava obsidian/stone quenching + steam, integer `temp_d10` heat propagation/ignition (checking combustion before diffusive cooling), ice freeze/melt hysteresis, waterfall erosion respecting `protected` player structures, vegetation/untouched crystal regen, and `ELT1` sparse codec.
- **LUMEN II (`eidolith::lumen_v2` & `native/lumen`):** Quality presets (`Low`/`Medium`/`High`/`Ultra`), incremental RGB `LumenLightGrid2D` with material transmittance/shadows/flicker, `8,192`-cap SoA `LumenParticleSystem2D`, single-pass pixel-art shader upgrades (`FX_EMISSIVE_GLOW`, `FX_WATER_REFRACT_REFLECT`, `FX_VOLUMETRIC_FOG`, `FX_WEAPON_TRAIL`, `FX_PARTICLE`) keeping 32-byte `PushConstants`, regenerated SPIR-V headers, and `kMaxOverlayQuads = 16,384`.
- **Deterministic Parallelism & C ABI (`eidolith::parallel`, `eidolith-ffi::leviathan_v1`):** `std::thread::scope` indexed deterministic pool (`1t` vs `8t` bit-exact) and additive `eidolith_leviathan_v1.h` ABI v1.

### Compatibility
- All prior `v0.1.0`–`v0.3.0` ABIs (`worldforge_v1`, `frame_v1`, `engine_v2`, `runtime_v2`, `horizon_v2`, `cosmogenesis_v4`) and `worldforge_pin.py` anchor lines remain preserved.
- Horizon Lab Android app bumped to `versionCode = 7`, `versionName = "0.4.0-leviathan"`.

## 0.3.0 — Infinitum

Delivers the **Operation Infinitum** subsystem expansion built on immutable `v0.2.0 | CONVERGENCE`: **Lumen** atmosphere & material shading, **Resonance** terrain acoustics & audio bus mixer, **Kinetics 2D** rigid-body spine with breakable links & `EK2D` persistence, a **coupled end-to-end expedition** on naturally generated `WorldPlan` terrain, **Creator Content Packs** (`ContentPackV1`), additive C ABI acoustics tracing, and **Universalis U1/U2/U3** multi-material 3D meshing, multi-LOD, swept 3D collision & cube-sphere planetary coordinates.

### Added & Upgraded
- **WorldForge — Seamless Deep Furnace (`pipeline.rs`):** Replaced the flat `y = 3/4 * height` transition with a seeded coordinate-continuous wave (`DOMAIN_THERMAL`) eliminating the horizontal furnace stripe across all seeds.
- **LUMEN 2D Atmosphere & Shading (`eidolith::lumen_atmosphere`):** Continuous 5-regime `BiomeAtmosphereWeights`, temporal hysteresis `AtmosphereBlender` (prevents single-tile sky snaps), `MaterialAppearance` for all 32 `CosmoMatter` IDs (albedo, roughness, reflectivity, emission, transmittance, water caustics), and `render_lit_cross_section_rgb()` driven by incremental `LightingField`.
- **RESONANCE Audio Runtime (`eidolith::resonance_acoustics`):** Bresenham terrain ray-cast occlusion through `CosmoMatter`, 8-ray cavern enclosure reverb, material-dependent impact synthesis, soft `tanh` headroom guard (`|s| <= 1.0`), 6-bus `BusMixer` (gain/mute/ramp), `AudioEventDeduplicator` (prevents reload duplicates), `synthesize_ambience_bed()`, and playable 48 kHz 16-bit stereo PCM `.wav` export (`resonance_lab_wav`).
- **KINETICS 2D Rigid-Body Spine (`eidolith::kinetic_bodies`):** Deterministic `Shape2D::Aabb`/`Circle`, sub-stepped swept CCD anti-tunneling through 1-tile barriers, restitution/friction, fluid buoyancy/drag, 4-pass vertical stacking, `BreakableLink` fracture events, `raycast_tiles()`, deduplicated `TriggerTracker`, `wake_bodies_near_edit()`, `EK2D` v1 mid-flight save/reopen codec, and direct `KineticContactEvent::to_impact_trigger()` feeding Resonance.
- **Coupled End-to-End Expedition (`eidolith::infinitum_expedition`):** Discovers a natural perched-reservoir `WorldPlan` site and couples Alchemy, incremental Lighting (bit-for-bit parity vs `rebuild_reference()`), Kinetics 2D breakable span collapse, Biosphere ecology, AI flee response, and Resonance stereo WAV mix vs an untouched sibling control (`infinitum_expedition_demo`).
- **Creator Content Packs (`eidolith::content_pack`):** Versioned `ContentPackV1` with strict validation, FNV-1a digest, and two distinct rulesets tested on the unchanged core.
- **Additive C ABI (`eidolith-ffi` `--features cosmogenesis-v4`):** Added `eidolith_cosmo_v4_trace_acoustics()` preserving full binary compatibility with `COSMO_V4_ABI_VERSION == 4`.
- **UNIVERSALIS U1/U2/U3 (`eidolith-cosmogenesis-3d` — `PROTOTYPE_ONLY`, excluded from 2D Android):** Complete 6-face neighbor-culled `BrickMesh` extraction with outward CCW winding & unit normals, naive-mesher seam negative control, `EU3D` v1 edit codec, multi-material `sample_voxel_material()`, multi-LOD `extract_brick_mesh_lod()`, `raycast_voxels_3d()`, swept `RigidBody3D`, `CubeFace` cube-sphere coordinates, `rebase_sector_offset()`, and `universalis_3d_lab` 3-panel triptych rasterizer (lit / normal / depth).

### Compatibility
- `v0.2.0` tag remains immutable; `WorldForgeV1`, `Horizon v2`/`EHS1`, `cosmogenesis-v4` ABI v4/`EHS2` v2, and `vesperwake-adapter` remain preserved and backwards-compatible.
- Horizon Lab Android app: `versionCode = 6`, `versionName = "0.3.0-infinitum"` (`HAS_3D_SYMBOLS=0`; QA APK signing remains `BLOCKED_EXTERNAL` pending host keystore password).

## 0.2.0 — Convergence

Consolidates **WorldForge VI (Cosmogenesis)** (PR #6) and **WorldForge VII (Overdrive)** (PR #7) onto the animated Eclipse `main` baseline into one coherent standalone engine release, resolving all eight Convergence audit findings (A–H).

### Added & Consolidated
- **WorldForge VI — Cosmogenesis (`eidolith::worldforge::cosmogenesis`):**
  - Canonical `ECDS` v1 `WorldDescriptor` supporting all 7 sizes (`Tiny` through `Titanic`), signed 64-bit seeds (including `-71432969`, `i64::MIN`, `i64::MAX`), canonical modifier bitfields, and twin world-ID isolation.
  - Bounded `WorldPlan` across 512+ seeds (`<= 12,752 B` on `Titanic`), asymmetric coasts, sky archipelago, deep furnace, 4 void mechanisms + solid-rock control, 5 subsurface habitats, multi-chunk structure reservations, and `32` `CosmoMatter` definitions.
  - 35-stage generation pipeline specification with transitive halo computation and genuinely progressive `execute_staged_rect()` / `PassInspector` stage digests and tile-diff tracking (Audit A).
  - Fixed-step `AlchemySolver` with exact integer conservation, 11 material interaction studies, cross-page exactly-once transfer protocol, bounded `SupportGraph`, anti-tunneling swept `RigidBody`, flora/fauna/hint-walker behaviors, and causal DAG attribution.
  - Opt-in **`EHS2`** atomic commit store (`eidolith-horizon::cosmo_store`) with crash recovery between staging and `CURRENT_EHS2`, CRC/truncation/version/magic fault guards, and explicit lossy-downgrade refusal.
  - Opt-in **`cosmogenesis-v4`** C ABI & C++17 RAII wrapper (`eidolith_cosmogenesis_v4.h`, `eidolith_cosmogenesis.hpp`) plus isolated `native/cosmogenesis-cpp` reference probe and second detached client.
  - Experimental **`OpenFrontier`** (±950M origin rebasing) and standalone **`eidolith-cosmogenesis-3d`** brick mesh/seam feasibility prototype (excluded from 2D Android builds).
- **WorldForge VII — Overdrive (`eidolith::worldforge::overdrive`):**
  - `RevisionedViewCache` (stationary no-op, 1-tile strip scroll, world-switch rebuild) and `FlightRecorder` (bounded pre-stall ring buffer), now actively wired into `EidolithCosmoSessionV4` (Audit G/H; cache cleared on `EHS2` load).
  - True incremental RGB `LightingField` (`apply_emitter_added`, `apply_emitter_removed`, `apply_tile_changed`) verified bit-for-bit against `rebuild_reference()` (Audit B).
  - `ActiveAlchemySolver` with incremental `tracked_mass`, reusable `batch_scratch`, stack-allocated neighbor targets, zero per-tick sleeping-rock scans, and independent `audit_mass_exact()` (Audit C).
  - Schedule-invariant `EcologySim` (`advance_to()` steps tick-by-tick without lossy `.min(16)` clamping; reload-idempotent) (Audit D).
  - `broken_ridge` natural site discovery paired with explicit `run_broken_ridge_synthetic_fixture()` and `run_broken_ridge_on_generated_world()` against real `WorldPlan` terrain (Audit E).
  - `overdrive_10k_survey` negative control replaced with genuine `side_balance_passes()` detector rejecting a forced `(1000, 0)` bias (Audit F).
  - Desktop Vulkan compute shader verification (`native/overdrive-vk/cosmo_vk_verify.cpp` dispatching `cosmo_render.comp.spv` with pixel readback) and `verify_10m_overdrive` 10-million-edit cold-process harness.
- **Horizon Lab (`versionCode = 5`, `versionName = "0.2.0-convergence"`):**
  - Preserves PR #5 quarter-turn rotation repair, adds 32-material `renderCosmoVulkanFrame` with persistent scratch buffers, `fence_in_flight` guard, `sem_done_per_image`, `handleLock`, monotonic rate guard (`warming up` until valid window), API 35 insets, and 8 connected destinations.
  - **Note:** QA APK signing (`eidolith-horizon-lab-qa.jks`) remains `BLOCKED_EXTERNAL` (password not configured on build host); unsigned APK verification passes 16 KiB ZIP/ELF alignment and JNI export checks.

### Compatibility
- `WorldForgeV1`, `Horizon v2`, `EHS1`, legacy `WorldSession` (`MAX_EDITS = 262,144`), and `vesperwake-adapter` remain unchanged and explicitly selectable.
- Engine semver is unified at `0.2.0`; `cosmo-v4` ABI version is `4`; `EHS2` store version is `2`; Horizon Lab `versionCode` remains monotonically non-decreasing (`5`).
- See [Convergence acceptance](docs/convergence-acceptance.md) and [v0.2.0 release notes](docs/release-v0.2.0.md) for exact verified commands, benchmarks, and remaining external gates.

## 0.1.0 — The Long Horizon

First official public release of the standalone EIDOLITH engine, consolidating WorldForge I–IV, the Vulkan Observatory, multi-platform developer SDKs, and the Android Horizon Lab app.

- **WorldForge I — Continental:** Continuous integer-lattice terrain (`Tiny` through `Titanic`), oceans, climate provinces, deep strata, caves, region-owned ecology, and `WorldForgeV1` C host bridge.
- **WorldForge II — Living Landscapes:** Bounded `[material, moisture, light, geology]` render snapshots, terrain character metrics, C++ reference shading, and Vulkan compute readback verification.
- **WorldForge III — The Discovery Gap:** Route oracle, step-verified traversal witnesses, Bresenham LOS blind walkers, and opt-in `V2Reachable` placement (`100.0%` supported across `3,584` regression worlds).
- **WorldForge IV — The Long Horizon:** Opt-in `eidolith-horizon` crate (`#![forbid(unsafe_code)]`, zero external dependencies, MSRV 1.70), `EHPG` v1 sparse/dense paged edit overlay with opaque provenance payloads, `EHS1` immutable generation-addressed multi-region store with atomic `CURRENT` commit marker, crash recovery & stale-lock recovery, read-only `RecoveryInspector`, `EWFG`/`EHSA` migration, 10-category RAII `BudgetLedger`, LRU/SLRU cache, bounded multi-worker pool with strict session receipts, and additive C ABI v2 (`--features horizon-v2`).
- **Desktop & Hardware Vulkan:** Staged C11 & C++17 consumers (`/W4 /WX`), Vulkan Observatory compute renderer & readback harness (`NVIDIA GeForce RTX 4070 Laptop GPU`), bit-exact cold reopen captures.
- **Android Horizon Lab (`v0.2.1`, `versionCode=3`):** Direct Vulkan `VK_KHR_android_surface` presenter with cardinal `preTransform` matching and `VK_SUBOPTIMAL_KHR` recreate-loop fix (resolving the `9,456/9,456` swapchain recreation defect observed on Pixel 10 Pro Fold PowerVR DXT), `WindowInsets` system-bar/gesture/cutout padding, pinned `JSON`/`TXT` exports, emergency `STOP`, thermal/storage guards, and 7 bounded stress presets.
- **Compatibility:** Existing `eidolith` defaults, `WorldSession` (`MAX_EDITS = 262,144`), `WorldForgeV1` ABI, `android/sample`, and Vesperwake extraction provenance (`7c798f1`) remain unchanged.

## 0.1.0 · First Light (Initial Extraction)

- Establish EIDOLITH as an independently versioned engine, extracted from the Fold-tested Vesperwake baseline (`7c798f1`).
- Preserve the Rust runtime, versioned C interfaces, LUMEN Vulkan renderer and shaders, native audio, and offline diagnostic contracts.
- Keep Vesperwake compatibility code named and isolated from the example client; preserve source provenance and omit game content and production release credentials.

See [verification scope](docs/verification.md) and [WorldForge IV evidence](docs/worldforge-iv-evidence.md) for what each milestone actually exercised.
