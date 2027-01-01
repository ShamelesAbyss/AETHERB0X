# AETHERB0X · First Light

Explore the [playable Android milestone](apps/aetherbox/OMNIGENESIS.md) and [game controls](apps/aetherbox/README.md). The Omnigenesis development branch builds on Living Worlds v0.3.0. The engine documentation below describes the pinned EIDOLITH release.

<p align="center"><img src="docs/brand/zenith.svg" width="100%" alt="EIDOLITH — From mathematics, worlds emerge."></p>

<p align="center">
  <b>EIDOLITH v0.8.0 — ETHELIA | Modular Procedural Simulation, Computational Artistry, Biodiversity &amp; ALife Engine</b><br>
  Independent procedural &amp; adaptive-simulation engine by Shameless Abyss<br>
  Pure Safe Rust (<code>#![forbid(unsafe_code)]</code> · Zero External Crates) · C11 / C++17 · Vulkan · Android ARM64<br><br>
  <a href="#downloads">Downloads</a> · <a href="#operation-ethelia--the-infinite-bestiary">Ethelia</a> · <a href="#prometheus-computational-artistry">Prometheus</a> · <a href="ETHELIA_V080_RELEASE_HANDOFF.md">v0.8.0 Handoff</a> · <a href="#aion-architecture">Architecture</a> · <a href="#capabilities">Capabilities</a> · <a href="#getting-started">Quick start</a> · <a href="docs/ethelia/DOWNSTREAM_INTEGRATION_GUIDE.md">Adoption</a> · <a href="https://github.com/ShamelesAbyss/EIDOLITH/actions">CI</a> · <a href="LICENSE">Apache 2.0</a>
</p>

**From mathematics, worlds emerge. From worlds, life emerges.**

**[EIDOLITH v0.8.0 · ETHELIA](docs/release-v0.8.0.md)** (**The Infinite Bestiary**) promotes **[Operation Ethelia](docs/ethelia/README.md)** to official engine release status atop **[v0.7.0 · PROMETHEUS](docs/release-v0.7.0.md)** — adding the hardened opt-in standalone **[`eidolith-ethelia`](engine/eidolith-ethelia/)** crate (11 Kingdoms, 16 parametric SDF Bauplans, lossless `228 B` `ETH1` v2 codec with CRC-32, 32-gene `HEREDITAS` schema, actual IK-solved CPG/FABRIK gaits, `CORTEX` + `MNEMOSYNE` companion trust arcs, floor-free multi-LOD ecosystems with genuine extinction & recolonization, independent pure-Rust PNG decoder & package validator, 1,000,000-seed streaming benchmark, and offline HTML5/WebAudio Discovery Observatory) while preserving 100% of **[v0.7.0 · PROMETHEUS](docs/release-v0.7.0.md)**, **[v0.6.0 · AION](docs/release-v0.6.0.md)**, **[v0.5.0 · NOOSPHERE](docs/release-v0.5.0.md)**, **[v0.4.0 · LEVIATHAN](docs/release-v0.4.0.md)**, **[v0.3.0 · INFINITUM](docs/release-v0.3.0.md)**, and **[v0.2.0 · CONVERGENCE](docs/release-v0.2.0.md)** APIs, save codecs, C/C++ ABIs, minimal binary sizes, and Android 2D-only isolation (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`, `HAS_ETHELIA_SYMBOLS=0`).

## Operation Ethelia — The Infinite Bestiary

Opt-in pure-Rust procedural organism & ecosystem foundry (`0` external crates, `0` third-party models/artwork, `100%` original procedural audio):

- **11 Kingdoms & 16 Anatomical Bauplans** — Domain-separated 64-bit SplitMix64 streams (`Taxonomy`, `Morphology`, `Skeleton`, `MaterialChroma`, `BehaviorCortex`, `AudioSonora`, `Rarity`, `CosmeticDetail`), 32-gene `HEREDITAS` v2 schema + lossless **`228 B` `ETH1` v2** binary codec with CRC-32, 7 life stages (`Dormant` → `AncientExtraordinary`), interchangeable `AfflictionProfile` presets, tunable rarities, and **`481,724 org/s`** measured 1,000,000-seed throughput (`100.000%` valid, `0/100,000` sampled hash duplicates).
- **Coupled CPG / IK / FABRIK Locomotion & Independent PNG/Package Verifier** — Bounding-sphere-culled 3D SDF compiler, per-species 28-swatch OKLCh/OKLab palettes, 8 biological surface markings, **`0.000000–0.000001 px`** actual IK-solved stance drift across `2/4/6/8`-legged gaits (`0.000000` serpentine bone stretch, `16×7` SDF attachment verified), pure-Rust RFC 1951 PNG decoder (`BTYPE=00/01/10`, CRC-32, Adler-32), `validate_portable_package`, and **`305.8×` faster** `SharedSpeciesTemplate` OKLab runtime instancing (`48×48`).
- **`CORTEX` + `MNEMOSYNE` Companions, Floor-Free Multi-LOD Ecosystems & Symphonic Morphogenesis** — Recurrent neural controllers + bounded social memories driving divergent visitor trust arcs (*Shy/Hiding → Trusted Companion*), Holling Type-II ecology with **zero artificial positive floors** (genuine extinction to `0.0`, depletable seed/spore banks, explicit `recolonize_from_neighbor`), exact `Level 0 ↔ 1 ↔ 2 ↔ 3` LOD identity conservation, read-only `ORACLE` parity, trust-weighted Kuramoto Resonance Choir (`R: 0.297 → 0.997`), and **12/12 bit-exact SHA-256** clean-room reconstruction.

<p align="center"><img src="docs/ethelia/assets/demo_a_first_hundred_poster.png" width="100%" alt="Operation Ethelia — The First Hundred: 108 procedurally generated species across 11 Kingdoms and 16 Anatomical Bauplans"><br><sub>The First Hundred &nbsp; / &nbsp; Demo A master poster (108 species · 11 Kingdoms · 16 Bauplans · 108/108 QA pass) · <a href="docs/ethelia/VISUAL_GALLERY.md">Full Ethelia visual gallery (Demos A–H) →</a> · <a href="docs/ethelia/DIVERSITY_AND_BENCHMARKS.md">Million-Seed benchmarks →</a> · <a href="docs/ethelia/observatory/ethelia_discovery_observatory.html">Offline Discovery Observatory →</a></sub></p>

## Prometheus Computational Artistry

Opt-in pure-Rust offline & build-time creative ecosystem (`0` external crates, `0` third-party models/artwork, `100%` original procedural audio):

- **MORPHOS / FLORA / ANIMA** — 3D SDF CSG & surface-nets `.obj` export, 4 L-system + golden-angle species coupled to `EcoPatch`, 15-bone *Mycelith* rig with analytical 2-bone IK & world-space foot pinning (`0.0 px` / `0.0001 px` Atelier drift).
- **CHROMA / ICONOGRAPH** — 11 seamless procedural PBR materials with 2D Gray-Scott reaction-diffusion, orthographic G-buffer baking with OKLab palette quantization, material-aware Bayer 4×4 dithering, sel-out outlines, glow-off previews, and `2 px` extruded-gutter atlases.
- **SONORA / ARGUS / DAEDALUS** — 5-mode physical modal audio, dual-formant creature vocalizations, silhouette/temporal QA, single-biome placement verification, and SHA-256 bit-exact clean-room reconstruction (`7/7` artifacts in `1,228.67 ms`).

<p align="center"><img src="docs/prometheus/assets/demo_d_sanctuary_hero.png" width="100%" alt="Bioluminescent Fungal Sanctuary diorama generated purely from mathematics by EIDOLITH v0.7.0 PROMETHEUS"><br><sub>Bioluminescent Fungal Sanctuary &nbsp; / &nbsp; Demo D offline render (<code>320x180</code> native · 3x display) · <a href="PROMETHEUS_ASTRA_INTEGRATION_HANDOFF.md">Astra Integration Handoff →</a> · <a href="docs/prometheus/AION_QUALIFICATION.md">Full gallery &amp; before/after →</a></sub></p>

## Downloads

Latest published release: **[`EIDOLITH v0.8.0 | ETHELIA`](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.8.0)** (**The Infinite Bestiary**):

| Package | Target / Purpose | Download |
| --- | --- | --- |
| **Windows x64 SDK** | MSVC 2022 (`eidolith_ffi.lib` + C11/C++17 headers + examples) | [`EIDOLITH-SDK-v0.8.0-Windows-x86_64.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.8.0/EIDOLITH-SDK-v0.8.0-Windows-x86_64.zip) |
| **Linux x64 SDK** | Ubuntu 24.04 CI (`libeidolith_ffi.a`, `-fsanitize=undefined` verified) | [`EIDOLITH-SDK-v0.8.0-Linux-x86_64.tar.gz`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.8.0/EIDOLITH-SDK-v0.8.0-Linux-x86_64.tar.gz) |
| **Android ARM64 SDK** | NDK `27.2.12479018` (`arm64-v8a`, zero 3D/Prometheus/Ethelia symbols) | [`EIDOLITH-SDK-v0.8.0-Android-arm64.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.8.0/EIDOLITH-SDK-v0.8.0-Android-arm64.zip) |
| **Engine Source** | Exact tagged `v0.8.0` repository archive | [`EIDOLITH-Engine-v0.8.0-Source.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.8.0/EIDOLITH-Engine-v0.8.0-Source.zip) |
| **Documentation** | Full ETHELIA, PROMETHEUS & AION docs, galleries & handoff guides | [`EIDOLITH-Documentation-v0.8.0.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.8.0/EIDOLITH-Documentation-v0.8.0.zip) |
| **Benchmark Results** | Measured `v0.8.0` logs, JSON digests & reconstruction ledgers | [`EIDOLITH-Benchmark-Results-v0.8.0.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.8.0/EIDOLITH-Benchmark-Results-v0.8.0.zip) |
| **Release Manifest** | Machine-readable commit, toolchain, sizes & SHA-256 digests | [`RELEASE-MANIFEST-v0.8.0.json`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.8.0/RELEASE-MANIFEST-v0.8.0.json) |
| **Checksums** | Verified SHA-256 digests for all release assets | [`SHA256SUMS.txt`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.8.0/SHA256SUMS.txt) |

> **Horizon Lab signing & mobile status** · Horizon Lab `v0.8.0` (`versionCode = 11`, `versionName = "0.8.0-ethelia"`) builds cleanly in CI (`:sample:assembleDebug`) with zero 3D/Prometheus/Ethelia symbols, but QA keystore signing remains **`BLOCKED_EXTERNAL`** (owner-controlled keystore password not configured on build host). Physical Pixel 10 Pro Fold presentation FPS and thermals remain **`UNMEASURED`**.

### Previous immutable releases

- **[v0.7.0 · PROMETHEUS](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.7.0)** — `MORPHOS`, `CHROMA`, `FLORA`, `ANIMA`, `ICONOGRAPH`, `SONORA`, `ARGUS`, `DAEDALUS`, and `pipeline.rs:589` overflow fix.

- **[v0.6.0 · AION](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.6.0)** — CHRONOS, ATLAS, AEGIS, ENTROPY, NEXUS, ORACLE, LUMEN II, GENESIS ALife, and `eidolith_aion_v1` SDK.

- **[v0.5.0 · NOOSPHERE](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.5.0)** — CORTEX, HYPERION, HEREDITAS v2, MNEMOSYNE, BIOSPHERE II, SYNAPSE, and `eidolith_noosphere_v1` SDK.
- **[v0.4.0 · LEVIATHAN](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.4.0)** — swept multi-projectile collision, melee/parry combat, articulated bosses, tiered ecosystem AI, reactive terrain, LUMEN II.
- **[v0.3.0 · INFINITUM](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.3.0)** — Lumen atmosphere, Resonance acoustics & WAV lab, Kinetics 2D, Content Packs, Universalis 3D prototype.
- **[v0.2.0 · CONVERGENCE](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.2.0)** — WorldForge VI (Cosmogenesis) & VII (Overdrive) consolidation.

## AION Architecture

```text
                    HOST APPLICATION (C11 / C++17 / Rust / JNI)
                                       |
             NEXUS — capability registry, validation, lifecycle, C ABI
                  |                    |                    |
        AEGIS Governor              ORACLE             LUMEN II
   (profiles, hysteresis,     (read-only ring,     (68 B quads, SPIR-V,
    emergency OS clamps)       JSON/CSV export)     fallbacks, batching)
                  |                    |
    +-------------+--------------------+-------------+
    |             |                    |             |
 CHRONOS       ATLAS               ENTROPY       GENESIS ALife
(multi-res    (bounded async     (8-stage fixed   (CORTEX + HEREDITAS
 + named       streaming, neg     H2O/sediment/    + MNEMOSYNE +
  vault)       coords, ATLS)      fire/fields)     habitats, GNS2)
```

Deep dives: [Acceptance Ledger](docs/aion/AION-ACCEPTANCE-LEDGER.md) · [Architecture & Feature Matrix](docs/aion/AION-ARCHITECTURE-AND-FEATURE-MATRIX.md) · [API Reference](docs/aion/AION-API-REFERENCE.md) · [Benchmarks & Soaks](docs/aion/AION-BENCHMARKS.md) · [Migration & Compatibility](docs/aion/AION-MIGRATION-AND-COMPATIBILITY.md) · [Known Limitations](docs/aion/AION-KNOWN-LIMITATIONS.md) · [NOOSPHERE Docs](docs/noosphere/NOOSPHERE-ARCHITECTURE.md).

## Capabilities

| Subsystem | Status | Scope |
| --- | --- | --- |
| **CORTEX** (`eidolith::cortex`) | **Supported (CPU ref)** | CSR neural templates (`32n..512n`), contiguous slabs, `1/2/4/8t` parity, policy-gradient eligibility traces, `BRN1` persistence |
| **HYPERION** (`eidolith::hyperion`) | **Supported** | Persistent `HyperionExecutor` (panic-safe RAII recovery), 8-phase deterministic tick, atomic migrations, fairness aging |
| **HEREDITAS** (`eidolith::hereditas`) | **Supported** | v1 `recombine_v1` + v2 `GenomeSchema`, dominance, `NeuralGenomeDescriptor`, `LineageRegistry`, diversity, selection harness |
| **MNEMOSYNE** (`eidolith::mnemosyne`) | **Supported** | 6 bounded typed memory banks, privacy boundary, `MNM1` `v1→v2` migration, transactional restore, cross-platform atomic writes |
| **BIOSPHERE II** (`eidolith::biosphere_v2`) | **Supported (`4096²`) / Experimental (`8192²`)** | Sparse `TopDownElevation` hydrology/fire/lava/ice/regrowth, exact integer conservation, `BSP2` deltas, `SideViewBiosphereAdapter` |
| **SYNAPSE** (`eidolith::synapse`) | **Supported** | Read-only snapshots, `+4.7%` sampled telemetry, exact hash parity, LUMEN II overlays, `FlightRecorder`, JSON/CSV export |
| **NOOSPHERE C11/C++17 SDK** (`eidolith_noosphere_v1`) | **Supported (Win/Linux/Android)** | Opaque handles, two-call capacity queries, checkpoint restore, zero changes to `v0.4.0` ABIs |
| **LEVIATHAN Core** (`kinetics_v2`, `projectiles`, `combat`, `ecosystem`, `boss_engine`, `living_terrain`, `lumen_v2`) | **Supported (2D)** | Preserved & regression-tested (`eco_tiered_100` `12.1 µs`, `proj_storm_1000` `156.0 µs`, `living_terrain` `174.6 µs`) |
| **WorldForge I–VII, LUMEN, RESONANCE, Content Packs** | **Supported (2D)** | 35 staged passes, 32 `CosmoMatter`, `EHS1`/`EHS2`, ray-cast acoustics & WAV export, `ContentPackV1` |
| **Vulkan Compute & LUMEN II Shaders** | **Verified (RTX 4070 / lavapipe CI)** | Discrete GPU dispatch & software Vulkan sample |
| **UNIVERSALIS U1/U2/U3** (`eidolith-cosmogenesis-3d`) | **Prototype Only** | Excluded from default 2D Android runtime & SDK |
| **GPU Neural Inference** | **Not Implemented** | Deterministic CPU reference backend is authoritative |
| **Physical Pixel 10 Pro Fold** | **Unmeasured on v0.5.0** | Requires physical device attached for FPS & thermal profiling |

## Getting started

```sh
# Measure standalone per-feature memory and CPU costs
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_feature_cost_probe

# Run the AION 8-system benchmark suite (1/2/4/8 workers + ORACLE overhead)
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_benchmark_suite

# Run the 8-seed GENESIS ALife trial harness (reports unfavorable outcomes honestly)
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_genesis_trials

# Run the 30-minute AION system-wide soak with 20 cold restores and fault injection
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_system_wide_proof -- --soak-secs 1800 --cold-restores 20 --inject-faults

# Run the 10-minute NOOSPHERE soak (N01-N08) and 4-consumer compatibility check
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example noosphere_grand_trials -- --soak-secs 600
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example noosphere_consumer_validation
```

### Minimal C11 integration (`eidolith_aion_v1.h`)

```c
#include "eidolith_aion_v1.h"

EidolithAionConfigV1 cfg = {0};
cfg.abi_version = EIDOLITH_AION_ABI_VERSION;
cfg.struct_size = (uint32_t)sizeof(cfg);
cfg.world_seed = 20261226ULL;
cfg.world_width = 64;
cfg.world_height = 64;
cfg.requested_capabilities = eidolith_aion_compiled_capabilities_v1();
cfg.mode_flags = EIDOLITH_AION_MODE_ALLOW_AGGREGATION | EIDOLITH_AION_MODE_DIAGNOSTICS_ENABLED;
cfg.worker_count = 1;
cfg.aegis_profile = 1; /* Balanced */
cfg.max_memory_bytes = 64ULL * 1024ULL * 1024ULL;
cfg.max_agents = 32;
cfg.max_resident_regions = 16;
cfg.tick_hz = 60;

EidolithAionHandle* h = eidolith_aion_create_v1(&cfg);
eidolith_aion_step_v1(h);
eidolith_aion_shutdown_v1(h);
eidolith_aion_destroy_v1(h);
```

Windows MSVC linking requires `ws2_32.lib userenv.lib ntdll.lib bcrypt.lib synchronization.lib`; Linux uses `-ldl -lpthread -lm`; Android NDK uses `-ldl -lm` with `-Wl,-z,max-page-size=16384`. See [SDK quick start](docs/sdk-quickstart.md) · [AION Migration Guide](docs/aion/AION-MIGRATION-AND-COMPATIBILITY.md) · [Android host guide](android/README.md).

<img src="docs/brand/rift.svg" width="100%" alt="">

## Performance & evidence

All host measurements on **Windows 11 `x86_64`, Intel Core i9-14900HX (32 logical), 31.8 GiB RAM, NVIDIA RTX 4070 Laptop GPU** (`rustc 1.100.1 --release`):

### AION Endurance & Core Highlights

| Trial | Measurement | Result |
| --- | --- | ---: |
| **30m AION Soak** | `1,800.00 s` mixed 8-system loop, `20/20` cold restores, fault injection | `6,743,019` ticks · `3,746.1 ticks/s` mean · **`0 B` growth** (`31,980 B`) · **`0` H2O/sed drift** · **`7/7` named intact** |
| **10m NOOSPHERE Soak** | `600.00 s` (`cortex.rs` `flush_subnormal` fix vs `v0.5.0`) | **`2,167,253` ticks** (`3.82×`) · **`3,612.1` vs `494 ticks/s` tail (`7.3×`)** · **`0 B` growth** · `max_dL1=23.638` |
| **AION Mixed Suite** | `1/2/4/8` workers, exact hash `3a856a2516301d5c` | `8,194.6 ticks/s` (`1w`, `p50=106 µs`, `35,940 B`) |
| **ORACLE Overhead** | Mixed 8-system workload (`stride=16`) | **`+0.38%`**, exact `disabled == enabled` parity |
| **RTX 4070 VK Probe** | `native/aion-vk/lumen_aion_vk_probe.cpp` (`api=1.4.351`) | `36 µs` pkt / `2,097 µs` compile / `12 µs` GPU · `seam_ok=1` · `recovery_exact=1` |
| **Feature `.lib` Sizes** | `renderer-only` / `minimal-headless` / `full+horizon+cosmo` | `12.88 MiB` (`-33.8%`) / `14.05 MiB` (`-27.7%`) / `19.45 MiB` |
| **Disclosed Trade-Off** | `flush_subnormal` active-learning microbench (`N01_32n_rec_learn_1000` / `N07`) | `+15.1%` / `-10.7%` (intentional fix for `7.3×` 10m soak collapse) |

> Engine-tracked memory counters exclude driver, JNI, and OS RSS allocations. Physical Pixel 10 Pro Fold presentation FPS and thermals remain **`UNMEASURED`**. Full comparisons, raw tables, and honest 8-seed `GENESIS` trials: [AION-BENCHMARKS.md](docs/aion/AION-BENCHMARKS.md) · [Changelog](CHANGELOG.md).

<img src="docs/brand/rift.svg" width="100%" alt="">

## Visual gallery

### Coupled Infinitum expedition — before & after breach

Discovered on a real generated `WorldPlan` site (`seed=20261220`): untouched wet-clay bank (left) vs breached plug with live flowing channel, shimmering water caustics, incremental lighting parity (`parity=true`), fractured timber span (`fractured=true`), fleeing grazer, and synchronized stereo WAV output (`right`).

<img src="docs/assets/infinitum-expedition-before-after.png" width="100%" alt="Before and after frames of the coupled Infinitum expedition breaching a perched reservoir over a buried hall.">

### Seamless deep furnace — four Cosmogenesis worlds (`v0.3.0`)

The seeded `DOMAIN_THERMAL` wave eliminates the flat horizontal furnace boundary across all four sampled seeds (`-71432969`, `10007`, `10022`, `20261220`).

<img src="docs/assets/cosmogenesis-seed-gallery.png" width="100%" alt="2x2 grid of four Cosmogenesis worlds showing seamless undulating deep furnace boundaries, faults, strata, perched lakes, caves, oceans, and sky islands.">

### Lumen lit cross-section (`eidolith::lumen_atmosphere`)

<img src="docs/assets/infinitum-lumen-lit-world.png" width="100%" alt="Lit cross-section rendered with Lumen continuous atmosphere, material appearance, depth fog, crystal veins, and exposed-ledge highlights.">

### Universalis 3D lab triptych (`PROTOTYPE_ONLY`)

CPU software perspective render of a terraced two-brick volumetric canyon with an excavated cross-brick tunnel (`EU3D` v1 round-tripped): **Lit Shaded** (left), **World-Space Normals** (center), and **Depth Buffer** (right).

<img src="docs/assets/universalis-3d-lab-render.png" width="100%" alt="Three-panel triptych showing lit shaded 3D voxel canyon, world-space normal debug view, and depth buffer view.">

<details>
<summary><b>Earlier Horizon Observatory &amp; V2Reachable captures</b></summary>

<img src="docs/assets/horizon-contact-sheet.png" width="100%" alt="Six Vulkan captures showing a coast, a region boundary before and after excavation, residency, a reopened staircase and a pristine twin.">

<img src="docs/assets/worldforge-sections.svg" width="100%" alt="Two sampled Continental cross-sections showing the surface, cave networks and deep strata.">

</details>

<img src="docs/brand/rift.svg" width="100%" alt="">

## Vesperwake

EIDOLITH began in [Vesperwake at 7c798f1](https://github.com/ShamelesAbyss/Vesperwake/commit/7c798f131700371002f8e45970d7b1af45032b74). The optional `vesperwake-adapter` isolates legacy game compatibility while keeping new games decoupled.

[Origin and compatibility](docs/origin.md) · [Vesperwake](https://github.com/ShamelesAbyss/Vesperwake) · [EIDOLITH Diagnostics](https://github.com/ShamelesAbyss/EIDOLITH-Diagnostics) · [Brand artwork](docs/brand)

<img src="docs/brand/nadir.svg" width="100%" alt="Shameless Abyss">

<p align="center"><i>In loving memory of <a href="https://github.com/ShamelesAbyss/Ashlan-Eternal-Memory">Ashlan Haley Rapponotti</a></i><br>June 21, 2003 · November 13, 2026</p>

### In Loving Memory of Ashlan Haley Rapponotti

*June 21, 2003 – November 13, 2026*

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

**Forever loved. Forever missed. Forever remembered.** 💜
