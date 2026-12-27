# EIDOLITH v0.6.0 — AION Acceptance Ledger

- **Branch**: `feat/v0.6.0-aion`
- **Verified `v0.5.0` Baseline Commit**: `8be5e885e94770352b965be508c9e097e6425de0` (`tag: v0.5.0`)
- **Host Environment**: Windows 11 Home (26H2) `x86_64` · Intel Core i9-14900HX (32 logical) · 31.8 GiB RAM · NVIDIA GeForce RTX 4070 Laptop GPU · `rustc 1.100.1 (20ddd0171 2026-11-25)` · MSVC 2022 Community · Android NDK `27.2.12479018`
- **Scope**: Engine-only (`ShamelesAbyss/EIDOLITH`). Zero consumer/game repositories accessed or modified.
- **Hard Invariants**: `#![forbid(unsafe_code)]`, zero external crates in `engine/eidolith` and `engine/eidolith-horizon`, Rust 2021, MSRV `1.70+`, deterministic CPU reference execution, 100% additive C11/C++17 ABI preservation.

## Pre-Tuning Qualification Thresholds

- `0` conservation mass/water/sediment drift across all closed-boundary tests
- `0 B` steady-state tracked memory leak between minute 2 and end of 10m and 30m soaks
- `0` lost named identities and `0` duplicate irreversible events across CHRONOS fold/unfold
- Exact deterministic state-hash parity across `1, 2, 4, 8` workers and with ORACLE `disabled == enabled`
- `< 8%` ORACLE sampled instrumentation overhead; no unintended `> 10%` regression on unchanged `v0.5.0` microbenchmarks (`N01–N07`, `leviathan_benchmark_suite`)

## Eight Required AION Systems

| System | Implementation Path | Callable API (Rust & C11/C++17) | Runnable Example / Test | Verified Failure & Edge Cases | Measured Cost | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **I. CHRONOS** (Multi-Resolution Simulation) | `engine/eidolith/src/chronos.rs` (extends `hyperion.rs`) | `ChronosWorld`, `InterestPoint`, `NamedIdentityVault`, `CHR1` codec; `eidolith_aion_chronos_*_v1` | `tests/aion_chronos.rs`, `examples/aion_system_wide_proof.rs` | Boundary hysteresis, long dormancy incremental catch-up, multi-observer, cross-region events, mid-transition save/cold restore, `1/2/4/8` workers | TBD | `PENDING` |
| **II. ATLAS** (World Streaming & Storage) | `engine/eidolith/src/atlas.rs` (+ `eidolith-horizon` interop) | `AtlasStreamer`, `AtlasStorageBackend`, `CameraOriginRebaser`, `ATLS` v1 codec; `eidolith_aion_atlas_*_v1` | `tests/aion_atlas.rs`, `examples/aion_system_wide_proof.rs` | Rapid reversals, teleports, duplicate coalescing, truncated/corrupt records, `StorageFull` edit preservation, worker panic/fallback, negative coords | TBD | `PENDING` |
| **III. AEGIS** (Adaptive Resource Management) | `engine/eidolith/src/aegis_governor.rs` (preserves `aegis.rs`!) | `AegisGovernor`, `AegisProfile`, `AegisOverrides`, `HostTelemetryInput`; `eidolith_aion_aegis_*_v1` | `tests/aion_aegis.rs`, `examples/aion_system_wide_proof.rs` | Thermal ramps, memory warnings, refresh changes, missing/stale telemetry fallback, pause/resume/resize, worker-pool startup failure, hysteresis | TBD | `PENDING` |
| **IV. LUMEN II** (Vulkan Rendering Upgrade) | `engine/eidolith/src/lumen_aion.rs`, `native/lumen/`, `native/aion-vk/` | `LumenAionPipeline`, `RegionalEnvironmentKernel`, `StreamedTextureCache`, `AnimationBlender`; `eidolith_aion_lumen_*_v1` | `tests/aion_lumen.rs`, `native/aion-vk/lumen_aion_vk_probe.cpp` | Effect toggles & fallbacks, occlusion & chunk seams, isolated sample blend resistance, interrupted blends/reversals, resize/orient/resource loss | TBD | `PENDING` |
| **V. GENESIS** (Multi-Generational ALife) | `engine/eidolith/src/genesis_alife.rs` (preserves `genesis.rs`!) | `GenesisRuntime`, `GenesisAdaptationMode`, `GNS2` v1 codec; `eidolith_aion_genesis_*_v1` | `tests/aion_genesis.rs`, `examples/aion_genesis_trials.rs` | Multi-seed inheritance vs locked control, learned vs frozen control, lineage integrity, privacy isolation, caps, extinction & recovery, checkpoint parity | TBD | `PENDING` |
| **VI. ENTROPY** (Coupled Environmental Sim) | `engine/eidolith/src/entropy.rs` (extends `biosphere_v2.rs`, `living_terrain.rs`) | `EntropyWorld`, `EntropyGeometry`, `FieldConfig`, `ENT1` v1 codec; `eidolith_aion_entropy_*_v1` | `tests/aion_entropy.rs`, `examples/aion_system_wide_proof.rs` | Closed basin, connected chambers, freeze-thaw, erosion/sediment, firebreaks, saturated ground, structural collapse cascades, opposing fields, `1/2/4/8t` | TBD | `PENDING` |
| **VII. NEXUS** (Modular Engine & SDK) | `engine/eidolith/src/nexus.rs`, `engine/eidolith-ffi/src/aion_v1.rs`, `eidolith_aion_v1.h`, `eidolith_aion.hpp` | `CapabilityRegistry`, `NexusEngine`, `NexusSettingsV1`; `eidolith_aion_*_v1`, `eidolith::aion::Engine` | `tests/aion_nexus.rs`, `engine/eidolith-ffi/tests/aion_c_abi.c`, `aion_cpp_abi.cpp` | Minimal/renderer/full builds, missing deps, invalid combos, thread affinity, repeated init/shutdown, bad struct sizes/lengths, legacy ABI compat | TBD | `PENDING` |
| **VIII. ORACLE** (Profiling & Diagnostics) | `engine/eidolith/src/oracle.rs` (extends `synapse.rs`, `sentinel.rs`) | `OracleProfiler`, `OracleFlightRecorder`, `MetricValue`, `compare_runs`; `eidolith_aion_oracle_*_v1` | `tests/aion_oracle.rs`, `examples/aion_oracle_compare.rs` | `disabled == enabled` hash parity, `< 8%` overhead, counter resets, `u64::MAX` saturation, missing hardware telemetry, wraparound, bounded export | TBD | `PENDING` |
