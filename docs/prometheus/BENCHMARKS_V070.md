# EIDOLITH v0.7.0 — PROMETHEUS Benchmarks & Compatibility Report

**Toolchain:** `rustc 1.100.1`, `cargo 1.100.1`, `python 3.14.3`  
**Host Profile:** Windows 11 `x86_64`, Intel Core i9-14900HX, 32 GiB RAM, RTX 4070 Laptop GPU (8 GiB VRAM)

---

## 1. Library Size Comparison (`v0.6.0` vs `v0.7.0`, MSVC Release)

| Profile | `v0.6.0 — AION` | `v0.7.0 — PROMETHEUS` | Exact Bytes (`v0.7.0`) | Notes |
| --- | ---: | ---: | ---: | --- |
| `renderer-only` | `12.88 MiB` | **`12.88 MiB`** | `13,505,266` | Zero sim deps, zero Prometheus deps |
| `minimal-headless` | `14.05 MiB` | **`14.05 MiB`** | `14,735,858` | Zero rendering/Prometheus deps |
| `full-simulation,horizon-v2,cosmogenesis-v4` | `19.45 MiB` | **`19.42 MiB`** | `20,366,840` | All AION/NOOSPHERE/LEVIATHAN/WorldForge |

---

## 2. AION Feature Cost Probe (`500` ticks, `--release`)

| Feature | Tracked Bytes | µs / tick |
| --- | ---: | ---: |
| `NEXUS` | `128` | `0.094` |
| `AEGIS` | `168` | `0.114` |
| `CHRONOS` | `3,424` | `3.562` |
| `ATLAS` | `8,704` | `0.780` |
| `LUMEN_II_CPU` | `4,096` | `2.384` |
| `ENTROPY_16x16` | `14,336` | `60.756` |
| `GENESIS_ALIFE` | `14,044` | `8.142` |
| `ORACLE_SAMPLED16` | `71,680` | `0.032` |

---

## 3. AION Benchmark Suite (`500` ticks, `--release`)

| Workers | Wall (µs) | TPS | p50 (µs) | p95 (µs) | p99 (µs) | Max (µs) | Tracked Bytes | State Hash |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| 1 | `58,712` | `8,516.1` | `105` | `194` | `259` | `493` | `35,940` | `3a856a2516301d5c` |
| 2 | `134,270` | `3,723.8` | `259` | `416` | `630` | `958` | `35,940` | `3a856a2516301d5c` |
| 4 | `157,603` | `3,172.5` | `278` | `484` | `622` | `977` | `35,940` | `3a856a2516301d5c` |
| 8 | `166,843` | `2,996.8` | `265` | `728` | `854` | `1,613` | `35,940` | `3a856a2516301d5c` |

- **`ORACLE_OVERHEAD_STRIDE16`:** `disabled_us=57,188`, `enabled_us=58,781`, `delta=+2.79%`, **`parity=PASS`**.
- Exact state hash `3a856a2516301d5c` matches `v0.6.0 — AION` across `1/2/4/8` workers.

---

## 4. NOOSPHERE 4-Consumer Backward Compatibility

| Fixture | Exact Measured Result | Parity vs `v0.5.0`/`v0.6.0` |
| --- | --- | :---: |
| `CONSUMER_1_DEMIURGE` | `hash=3148d31584b53c73 water_conserved=500` | **EXACT** |
| `CONSUMER_2_NOEMA` | `mean_trait=0.491 lineages=112 max_gen=8` | **PASS** |
| `CONSUMER_3_VESPERWAKE` | `side_view_water=1000 elt1_bytes=4132` | **PASS** |
| `CONSUMER_4_TACTICAL` | `fallback_action=2 hash=97e409ce68ff0b7f` | **EXACT** |

---

## 5. PROMETHEUS (`prometheus-0.7.0`) Clean-Room Reconstruction (`--release`)

Total: **`7/7` bit-exact SHA-256 matches**, **`789,623 B`**, **`1,228.67 ms`**, `pin_drift_px=0.000000`, `world_probe=true`.

| Artifact | Bytes | Run A (ms) | SHA-256 | Exact Match |
| --- | ---: | ---: | --- | :---: |
| `abyssal_tree.png` | 16,516 | 664.77 | `f3d5c00f1e5947f45c2bfe26f21604f5aa5862b38e6c840e6a89332fa7b16488` | **TRUE** |
| `abyssal_tree.obj` | 189,736 | 35.02 | `45065b4df06526a00a62da5df9f4b3056447d8afd4a4b95b65473efcc8d731b1` | **TRUE** |
| `mycelith_walk_02.png` | 12,668 | 363.75 | `08a3fb1431a0ba59eae25f78c15aa39b7dc659d2dded8ae3e8a5389147aecd88` | **TRUE** |
| `mycelith_contacts.json` | 1,527 | 0.05 | `64f027a355957376ab4bc21fb531b11381cb6b678afdbb8fdc7f0157f7b8be7d` | **TRUE** |
| `chroma_corrupted_64.rgb` | 12,288 | 25.37 | `d727aab23132a485da6c50cc995c57979aa4e28dbab3d9c723f7268894d730f4` | **TRUE** |
| `crystal_impact.wav` | 172,844 | 36.15 | `97205f69c3ddd4b69a681c378dcd590727c46eecf7f6628c38de8b73061da789` | **TRUE** |
| `sanctuary_2s.wav` | 384,044 | 103.56 | `72accda731d6ba117fe77278d61e4203528457902ef49d95cb58e21286e95c13` | **TRUE** |

- **Chimera Foundry Atelier `check_locomotion.py --max-drift 1.5`:** `walk_l_cycle0`: `0.0 px` (pass), `walk_r_cycle0`: `0.0001 px` (pass).
- **Physical Pixel 10 Pro Fold (GrapheneOS):** **`UNMEASURED`**.
