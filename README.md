<p align="center"><img src="docs/brand/zenith.svg" width="100%" alt="EIDOLITH — From mathematics, worlds emerge."></p>

<p align="center">
  <b>EIDOLITH v0.6.0 | AION — Modular Procedural Simulation, Rendering &amp; ALife Engine</b><br>
  Independent procedural &amp; adaptive-simulation engine by Shameless Abyss<br>
  Pure Safe Rust (<code>#![forbid(unsafe_code)]</code> · Zero External Crates) · C11 / C++17 · Vulkan · Android ARM64<br><br>
  <a href="#downloads">Downloads</a> · <a href="#aion-architecture">Architecture</a> · <a href="#capabilities">Capabilities</a> · <a href="#getting-started">Quick start</a> · <a href="#visual-gallery">Gallery</a> · <a href="#performance--evidence">Evidence</a> · <a href="https://github.com/ShamelesAbyss/EIDOLITH/actions">CI</a> · <a href="LICENSE">Apache 2.0</a>
</p>

**From mathematics, worlds emerge. From worlds, intelligence evolves.**

**[EIDOLITH v0.6.0 · AION](docs/release-v0.6.0.md)** unifies EIDOLITH into eight modular, endurance-proven systems behind a single capability-negotiated C11/C++17 SDK ([`eidolith_aion_v1.h`](engine/eidolith-ffi/include/eidolith_aion_v1.h) · [`eidolith_aion.hpp`](engine/eidolith-ffi/include/eidolith_aion.hpp)) with explicit Cargo feature builds (`minimal-headless`, `renderer-only`, `full-simulation`) — while preserving 100% of **[v0.5.0 · NOOSPHERE](docs/release-v0.5.0.md)**, **[v0.4.0 · LEVIATHAN](docs/release-v0.4.0.md)**, **[v0.3.0 · INFINITUM](docs/release-v0.3.0.md)**, and **[v0.2.0 · CONVERGENCE](docs/release-v0.2.0.md)** APIs, save codecs, and C ABIs:

- **I. CHRONOS** — Multi-resolution region clocks, bounded deferred events, multi-observer hysteresis, `NamedIdentityVault`, idempotent `IrreversibleEventLog`, bounded catch-up, `CHR1` v1, and `1/2/4/8`-worker parity.
- **II. ATLAS** — Bounded async streaming, negative coordinates, `CameraOriginRebaser`, duplicate coalescing, stale-result rejection, serial worker fallback, `StorageFull` edit retention, and two-generation CRC-32 rollback (`ATLS` v1).
- **III. AEGIS Governor** — `Efficiency`/`Balanced`/`Performance`/`Overdrive` profiles, OS-clamped overrides, missing/stale telemetry fallbacks, hysteresis, pause/resume/resize, and worker-pool fallback (preserves `src/aegis.rs`).
- **IV. LUMEN II** — Standalone `renderer-only` pipeline (`-33.8%` `.lib`), 68-byte `LumenQuadInstance`, regional blending, culling/batching, upgraded SPIR-V shaders (`FX_SHADOW_OCCLUDED`..`FX_POST_TONEMAP`), and RTX 4070 / Lavapipe Vulkan probe (`seam_ok=1`, `recovery_exact=1`).
- **V. GENESIS ALife** — Multi-generational `CORTEX`+`HEREDITAS`+`MNEMOSYNE`+habitat runtime, life stages, trophic roles, zero learned-weight leakage, `FrozenModelFallback` vs `BoundedAdaptation`, and full `GNS2` lineage+adaptation persistence (preserves `src/genesis.rs`).
- **VI. ENTROPY** — 8-stage fixed-point environmental simulation (`TopDownPlanar` / `SideViewVertical`), connected pressurized chambers, freeze-thaw, erosion/sediment conservation, firebreaks, bounded collapses, opposing fields, `ENT1` v1, and `1/2/4/8t` parity.
- **VII. NEXUS** — Explicit Cargo features, `CapabilityRegistry`, single-owner lifecycle/thread-affinity guards, transactional `AICK` v1 checkpoint bundling, and versioned C11/C++17 SDK.
- **VIII. ORACLE** — Read-only profiling (`+0.38%` overhead on mixed workload, exact `disabled == enabled` parity), flight recorder, provenance-tagged `Observed`/`Estimated`/`Unavailable` metrics, and bounded JSON/CSV exports.

<p align="center"><img src="docs/brand/eclipse.jpg" width="100%" alt="Eclipse, EIDOLITH brand artwork of a crystal suspended over a lake between two auroras"><br><sub>ECLIPSE &nbsp; / &nbsp; Brand artwork (not real-time engine output) · <a href="#visual-gallery">See real engine output ↓</a></sub></p>

## Downloads

Official **`EIDOLITH v0.6.0 | AION`** packages ([Release page](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.6.0)):

| Package | Target / Purpose | Download |
| --- | --- | --- |
| **Windows x64 SDK** | MSVC 2022 (`eidolith_ffi.lib` + C11/C++17 headers + examples) | [`EIDOLITH-SDK-v0.6.0-Windows-x86_64.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.6.0/EIDOLITH-SDK-v0.6.0-Windows-x86_64.zip) |
| **Linux x64 SDK** | Ubuntu 24.04 CI (`libeidolith_ffi.a`, `-fsanitize=undefined` verified) | [`EIDOLITH-SDK-v0.6.0-Linux-x86_64.tar.gz`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.6.0/EIDOLITH-SDK-v0.6.0-Linux-x86_64.tar.gz) |
| **Android ARM64 SDK** | NDK `27.2.12479018` (`arm64-v8a`, 16 KiB aligned, zero 3D symbols) | [`EIDOLITH-SDK-v0.6.0-Android-arm64.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.6.0/EIDOLITH-SDK-v0.6.0-Android-arm64.zip) |
| **Engine Source** | Exact tagged `v0.6.0` repository archive | [`EIDOLITH-Engine-v0.6.0-Source.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.6.0/EIDOLITH-Engine-v0.6.0-Source.zip) |
| **Documentation** | Full AION docs, API reference, migration guide & release notes | [`EIDOLITH-Documentation-v0.6.0.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.6.0/EIDOLITH-Documentation-v0.6.0.zip) |
| **Benchmark Results** | Sanitized 10m + 30m soak logs, ORACLE JSON/CSV, VK probe & trials | [`EIDOLITH-Benchmark-Results-v0.6.0.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.6.0/EIDOLITH-Benchmark-Results-v0.6.0.zip) |
| **Release Manifest** | Machine-readable commit, toolchain, sizes & SHA-256 digests | [`RELEASE-MANIFEST-v0.6.0.json`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.6.0/RELEASE-MANIFEST-v0.6.0.json) |
| **Checksums** | Verified SHA-256 digests for all release assets | [`SHA256SUMS.txt`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.6.0/SHA256SUMS.txt) |

> **Horizon Lab signing & mobile status** · Horizon Lab `v0.6.0` (`versionCode = 9`, `versionName = "0.6.0-aion"`) builds cleanly in CI (`:sample:assembleDebug`) with 16 KiB ELF alignment and zero 3D symbols, but QA keystore signing remains **`BLOCKED_EXTERNAL`** (owner-controlled keystore password not configured on build host). Physical Pixel 10 Pro Fold presentation FPS and thermals remain **`UNMEASURED`**.

### Previous immutable releases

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
