# EIDOLITH v0.6.0 — AION Release Notes

## Unified Modular Engine, Endurance-Proven Core & Cross-Platform C11/C++17 SDK

Operation AION advances EIDOLITH from `v0.5.0 — NOOSPHERE` (`8be5e88`) to `v0.6.0 — AION` while preserving `engine/eidolith`'s pure safe Rust (`#![forbid(unsafe_code)]`), zero external crates, MSRV `1.70+`, deterministic CPU reference execution, and 100% of existing `v0.5.0`/`v0.4.0` modules, save codecs, and C ABIs (`src/aegis.rs` and `src/genesis.rs` remain untouched).

## Eight Coordinated AION Systems

1. **I. CHRONOS** (`eidolith::chronos`, `CHR1` v1) — Extends `hyperion.rs` with per-region authoritative clocks, bounded deferred events, multiple interest points, priority overrides, boundary hysteresis, `NamedIdentityVault`, idempotent `IrreversibleEventLog`, bounded catch-up after long dormancy, and `1/2/4/8`-worker parity.
2. **II. ATLAS** (`eidolith::atlas`, `ATLS` v1) — Bounded asynchronous region streaming with prioritized queues, duplicate coalescing, epoch cancellation & stale-result rejection, negative coordinates, `CameraOriginRebaser`, serial worker-loss fallback, `StorageFull` dirty-edit retention, and two-generation CRC-32 rollback recovery.
3. **III. AEGIS Governor** (`eidolith::aegis_governor`) — `Efficiency` / `Balanced` / `Performance` / `Overdrive` profiles, explicit overrides bounded by OS limits, optional host telemetry (memory, CPU/GPU time, thermal, battery, display cadence), missing/stale telemetry fallbacks, hysteresis, pause/resume/resize, and worker-pool startup failure fallback.
4. **IV. LUMEN II** (`eidolith::lumen_aion`, `native/lumen/`, `native/aion-vk/`) — Standalone capability-based 2D rendering pipeline (`renderer-only` has zero sim/worldforge deps), 68-byte `LumenQuadInstance`, regional environment blending resistant to single-tile spikes, interrupted blend/animation continuity, culling/batching, shadows/reflections/parallax/fog/post-FX with automatic fallbacks, and upgraded SPIR-V shaders (`FX_SHADOW_OCCLUDED`..`FX_POST_TONEMAP`).
5. **V. GENESIS ALife** (`eidolith::genesis_alife`, `GNS2` v1) — Connects `CORTEX`, `HEREDITAS`, `MNEMOSYNE`, and habitats with life stages, trophic roles, sexual/asexual energy-conserving birth (zero learned-weight leakage), `FrozenModelFallback` vs `BoundedAdaptation`, privacy isolation, population caps, and full `GNS2` restoration of config/adaptation mode and `LineageRegistry`.
6. **VI. ENTROPY** (`eidolith::entropy`, `ENT1` v1) — Coupled 8-stage fixed-point environmental simulation (`TopDownPlanar` / `SideViewVertical`), connected pressurized chambers, freeze-thaw hysteresis, erosion/sediment conservation, firebreaks & saturated ground, bounded structural collapses, configurable opposing influence fields, and `1/2/4/8`-worker parity.
7. **VII. NEXUS** (`eidolith::nexus`, `eidolith-ffi::aion_v1`) — Explicit Cargo feature profiles (`minimal-headless`, `renderer-only`, `full-simulation`), `CapabilityRegistry` dependency validation, single-owner lifecycle/thread-affinity guards, transactional `AICK` v1 checkpoint bundling, and versioned C11/C++17 SDK (`eidolith_aion_v1.h`, `eidolith_aion.hpp`).
8. **VIII. ORACLE** (`eidolith::oracle`) — Strictly read-only profiling, fixed-capacity flight recorder ring buffer, provenance-tagged `MetricValue` (`Observed` / `Estimated` / `Unavailable`), saturating counters, `compare_runs`, and bounded JSON/CSV exporters.

## Highlights & Verified Evidence (`rustc 1.100.1`, `--release`, i9-14900HX / RTX 4070)

- **30-Minute AION Mixed-Workload Soak** (`1,800.00 s`, `6,743,019` ticks, `20/20` cold restores, fault injection): `mean_tps = 3,746.1` (`4,466.4` early → `3,155.7` final), `warmup_mem = 31,980 B → end_mem = 31,980 B` (**`0 B` growth**), `peak_mem = 32,220 B`, **`h2o_drift = 0`**, **`sed_drift = 0`**, **`named_intact = 7`**, `ORACLE p50 = 289 µs / p99 = 602 µs / max = 1,779 µs`.
- **10-Minute NOOSPHERE Soak (`cortex.rs` `flush_subnormal` fix)**: Eliminated the `v0.5.0` x86 subnormal microcode collapse — **`2,167,253` ticks** vs `567,625` (`3.82×`), sustained tail **`3,612.1` vs `494 ticks/s` (`7.3×` faster)**, `0 B` growth, `0` water drift, identical `max_dL1 = 23.638`. Disclosed trade-off: `N01_32n_rec_learn_1000` `+15.1%` (`8,034 → 9,248 µs`) and `N07` `-10.7%` (`293,831 → 262,211 dec/s`).
- **AION Benchmarks & ORACLE Overhead**: `AION_MIXED` `8,194.6 ticks/s` (`1w`, `p50 = 106 µs`, `35,940 B`), bit-exact `1/2/4/8` worker parity (`3a856a2516301d5c`), **`ORACLE` overhead `+0.38%`** (`stride=16`, `parity=PASS`).
- **RTX 4070 Hardware Vulkan Probe (`native/aion-vk`)**: `api = 1.4.351`, `hw_timestamps = 1`, `cpu_packet_gen_us = 36`, `shader_and_pipeline_compile_us = 2,097`, `vulkan_gpu_exec_us = 12`, `toggle_diff_px = 76,800`, `seam_ok = 1`, `recovery_exact = 1`.
- **Feature Library Sizes (MSVC Release)**: `renderer-only` `12.88 MiB` (`-33.8%`), `minimal-headless` `14.05 MiB` (`-27.7%`), `full+horizon+cosmo` `19.45 MiB`.
- **Honest 8-Seed `GENESIS` ALife Trials**: `adaptive_evolving` (`mean_pop = 14.5`, `3/8` extinct, `mean_fe = 0.582`, `424` births) vs `frozen_locked` (`mean_pop = 8.8`, `4/8` extinct, `mean_fe = 0.435`, `233` births).
- **Backward Compatibility**: Exact `v0.5.0` hashes preserved on `noosphere_civilization_scenario` (`c220589997c1c480`) and `noosphere_consumer_validation` (`3148d31584b53c73`, `97e409ce68ff0b7f`).

## Release Assets & Verification

- `EIDOLITH-SDK-v0.6.0-Windows-x86_64.zip` (MSVC 2022 `/W4 /WX` verified)
- `EIDOLITH-SDK-v0.6.0-Linux-x86_64.tar.gz` (Ubuntu 24.04 CI, `-fsanitize=undefined` verified)
- `EIDOLITH-SDK-v0.6.0-Android-arm64.zip` (NDK `27.2.12479018`, `arm64-v8a`, 16 KiB `0x4000` aligned, `HAS_3D_SYMBOLS=0`)
- `EIDOLITH-Engine-v0.6.0-Source.zip`, `EIDOLITH-Documentation-v0.6.0.zip`, `EIDOLITH-Benchmark-Results-v0.6.0.zip`, `RELEASE-MANIFEST-v0.6.0.json`, `SHA256SUMS.txt`

## Honest Limits & External Gates

- Physical Pixel 10 Pro Fold presentation FPS & thermals: **`UNMEASURED`** (no device attached).
- Signed Android Horizon Lab APK (`versionCode = 9`, `versionName = "0.6.0-aion"`): **`BLOCKED_EXTERNAL`** (owner keystore password not configured on build host).
- GPU neural inference: not implemented; deterministic CPU reference execution is authoritative.
- Full details: [AION-BENCHMARKS.md](aion/AION-BENCHMARKS.md) · [AION-ACCEPTANCE-LEDGER.md](aion/AION-ACCEPTANCE-LEDGER.md) · [AION-KNOWN-LIMITATIONS.md](aion/AION-KNOWN-LIMITATIONS.md).
