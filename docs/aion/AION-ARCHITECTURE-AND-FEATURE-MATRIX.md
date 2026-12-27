# EIDOLITH v0.6.0 — AION Architecture & Feature Matrix

EIDOLITH `v0.6.0 — AION` unifies eight modular, pure safe Rust (`#![forbid(unsafe_code)]`, zero external crates, MSRV `1.70+`) subsystems behind one versioned C11/C++17 SDK (`eidolith_aion_v1.h`, `eidolith_aion.hpp`) while preserving 100% of `v0.5.0 NOOSPHERE` and `v0.4.0 LEVIATHAN` modules, save codecs, and C ABIs.

## System Topology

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

## Cargo Feature Matrix (`engine/eidolith` & `engine/eidolith-ffi`)

| Profile / Feature | Enabled AION Modules | Legacy `v0.5.0`/`v0.4.0` Modules | `eidolith_ffi.lib` Size (MSVC Release) | Typical Use |
| --- | --- | --- | ---: | --- |
| `minimal-headless` | `nexus`, `oracle`, `aegis_governor`, `chronos`, `atlas` | Excluded | `14,735,888 B` (`14.05 MiB`) | Dedicated headless servers, region simulation daemons |
| `renderer-only` | `nexus`, `oracle`, `aegis_governor`, `lumen_aion` (+ `frame`, `render_cache`) | Excluded | `13,505,380 B` (`12.88 MiB`) | Thin GPU clients, replay viewers |
| `default` / `full-simulation` | All 8 systems (`CAP_ALL_AION = 0xFF`) | Included (`legacy-subsystems`) | — | Full standalone engine integration |
| `horizon-v2,cosmogenesis-v4` | All 8 systems + `eidolith-horizon` | Included | `20,395,636 B` (`19.45 MiB`) | Desktop SDK (`Windows`/`Linux`) |
| `horizon-v2` (Android `arm64-v8a`) | All 8 systems + `EHS1` | Included (zero 3D symbols) | Measured in Stage 7 | Android 2D SDK (`HAS_3D_SYMBOLS=0`, 16 KiB aligned) |

## Measured Standalone Per-Feature Costs (`aion_feature_cost_probe`, 500 ticks, `--release`)

| System | Tracked State Memory | Mean CPU Time / Tick | Notes |
| --- | ---: | ---: | --- |
| **NEXUS** | `128 B` | `0.110 µs` | Single-owner metadata & state hashing |
| **AEGIS** | `168 B` | `0.118 µs` | Profile ceiling, hysteresis & shedding evaluation |
| **CHRONOS** | `3,424 B` | `3.496 µs` | 10 regions, 40 entities, named vault + observer tiers |
| **ATLAS** | `8,704 B` | `0.798 µs` | 16 regions, serial fallback polling |
| **LUMEN II (CPU)** | `4,096 B` | `2.350 µs` | 16 sprites, 2 lights, culling + batching + reflections |
| **ENTROPY (16×16)** | `14,336 B` | `58.050 µs` | 8-stage fixed-point hydrology, erosion, heat, fire, fields |
| **GENESIS ALife** | `14,044 B` | `8.540 µs` | 16 founders (cap 32), CORTEX + HEREDITAS + MNEMOSYNE |
| **ORACLE (stride=16)** | `71,680 B` | `0.028 µs` | 256-slot pre-allocated ring (`+0.38%` on mixed workload) |

## Subsystem Dependency Rules

`CapabilityRegistry::validate_selection()` enforces explicit transitive dependencies and rejects invalid combinations:

- `CAP_CHRONOS` (`1<<0`) requires `CAP_NEXUS | CAP_AEGIS`
- `CAP_ATLAS` (`1<<1`) requires `CAP_NEXUS | CAP_AEGIS`
- `CAP_LUMEN_II` (`1<<3`) requires `CAP_NEXUS | CAP_AEGIS` (and is forbidden with `NEXUS_MODE_HEADLESS_STRICT`)
- `CAP_ENTROPY` (`1<<5`) requires `CAP_NEXUS | CAP_AEGIS | CAP_CHRONOS | CAP_ATLAS`
- `CAP_GENESIS` (`1<<4`) requires `CAP_NEXUS | CAP_AEGIS | CAP_CHRONOS | CAP_ATLAS | CAP_ENTROPY`
- `NEXUS_MODE_SERIAL_ONLY` forbids `worker_count > 1`

## Name-Collision Preservation

- `eidolith::aegis` (`v0.4.0`/`v0.5.0` runtime integrity/anti-cheat) is preserved untouched; the new resource governor is `eidolith::aegis_governor`.
- `eidolith::genesis` (WorldForge I terrain generator) is preserved untouched; the new multi-generational ALife runtime is `eidolith::genesis_alife`.
