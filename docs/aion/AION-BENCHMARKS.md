# EIDOLITH v0.6.0 — AION Benchmarks & Endurance Soaks

## Environment

- **Host**: Windows 11 Home (26H2) `x86_64` · Intel Core i9-14900HX (32 logical) · 31.8 GiB RAM · NVIDIA GeForce RTX 4070 Laptop GPU
- **Compiler**: `rustc 1.100.1` (`--release`), MSVC 2022 Community (`/O2 /W4 /WX`), Android NDK `27.2.12479018`
- **Baseline commit**: `8be5e885e94770352b965be508c9e097e6425de0` (`v0.5.0 — NOOSPHERE`)
- **Physical Pixel 10 Pro Fold**: **`UNMEASURED`** (no device attached; desktop metrics are NOT extrapolated to mobile FPS or battery claims)

## 1. 10-Minute NOOSPHERE Soak (`noosphere_grand_trials -- --soak-secs 600`)

`v0.6.0` adds `flush_subnormal(v: f32)` in `engine/eidolith/src/cortex.rs` (`apply_learning_budgeted` and `update_eligibility_traces`) to flush decaying eligibility traces and weights below `f32::MIN_POSITIVE` to `0.0`, eliminating x86 microcode subnormal traps.

| Metric | `v0.5.0` NOOSPHERE | `v0.6.0` AION | Delta |
| --- | ---: | ---: | --- |
| Elapsed | `600.00 s` | `600.00 s` | — |
| Total ticks | `567,625` | **`2,167,253`** | **`3.82×`** |
| Mean throughput | `946.0 ticks/s` | **`3,612.1 ticks/s`** | **`3.82×`** |
| Throughput @ 60 s | `~3,591 ticks/s` | `3,560.2 ticks/s` | Stable |
| Throughput @ 300 s | `~850 ticks/s` | `3,432.3 ticks/s` | **`4.0×`** |
| Throughput @ 600 s | `~494 ticks/s` | **`3,612.1 ticks/s`** | **`7.3×`** |
| Tracked memory (`start → end`) | `447,772 → 447,772 B` | `447,772 → 447,772 B` | `0 B` growth |
| `water_drift` / `queue` / `ck_checks` | `0 / 0 / 3` | `0 / 0 / 3` | Identical |
| `max_dL1` | `23.638` | `23.638` | Identical |

## 2. 30-Minute AION Mixed-Workload Soak (`aion_system_wide_proof -- --soak-secs 1800 --cold-restores 20 --inject-faults`)

Exercises all 8 systems (`NEXUS`, `CHRONOS`, `ATLAS`, `AEGIS`, `LUMEN II`, `GENESIS`, `ENTROPY`, `ORACLE`) simultaneously under a moving observer with negative coordinates, rapid direction reversals, `StorageFull`, truncated-read two-generation rollback, worker fallback, AEGIS thermal ramp/clamp/recovery, LUMEN II resource loss recovery, and 20 full `CHR1`+`ENT1`+`GNS2` cold checkpoint restores.

| Window | Elapsed | Cumulative Ticks | Window Throughput | Tracked Memory | Restores |
| --- | ---: | ---: | ---: | ---: | ---: |
| Start | `180 s` | `803,969` | `4,466.4 ticks/s` | `31,980 B` | `2/20` |
| Early | `360 s` | `1,577,078` | `4,295.1 ticks/s` | `31,980 B` | `4/20` |
| Mid | `900 s` | `3,512,134` | `3,443.1 ticks/s` | `31,980 B` | `10/20` |
| Late | `1,440 s` | `5,549,443` | `3,615.0 ticks/s` | `31,980 B` | `16/20` |
| End | `1,800 s` | `6,743,019` | `3,155.7 ticks/s` | `31,980 B` | `20/20` |

- **Summary**: `mean_tps = 3,746.1`, `warmup_mem (t=120s) = 31,980 B`, `end_mem = 31,980 B`, **`mem_growth = 0 B`**, `peak_mem = 32,220 B`, **`h2o_drift = 0`**, **`sed_drift = 0`**, **`named_intact = 7`**, `dropped = 0`, `backlog_max = 0`, `saturated = false`.
- **ORACLE sampled tick latency** (`1,024` ring samples): `p50 = 289 µs`, `p95 = 457 µs`, `p99 = 602 µs`, `max = 1,779 µs`.
- **Upfront assertions**: `A08_ORACLE_PARITY=PASS` (`5765ce2ef47bac07`), `WORKER_PARITY_1_2_4_8=PASS`, `FAULT_INJECTION_SWEEP=PASS`.
- **Note on `pop=0` checkpoints**: GENESIS founders naturally reached extinction between refuge re-seeds on seed `20260600`; the soak harness re-seeded refuges deterministically to keep endurance testing continuous (see `aion_genesis_trials` below for honest multi-seed extinction rates).

## 3. `v0.5.0` vs `v0.6.0` Regression Comparison

| Benchmark | `v0.5.0` Baseline | `v0.6.0` AION | Delta | Notes |
| --- | ---: | ---: | ---: | --- |
| `N01_32n_20000` (ff / rec p50) | `33,766 / 43,355 µs` | `33,120 / 41,409 µs` | `-1.9% / -4.5%` | Faster |
| `N01_32n_rec_learn_1000` (p50) | `8,034 µs` | `9,248 µs` | **`+15.1%`** | Intentional `flush_subnormal` cost (fixes `7.3×` 10m collapse) |
| `N01_128n_rec_learn_500` (p50) | `13,604 µs` | `14,935 µs` | `+9.8%` | Intentional `flush_subnormal` cost |
| `N01_256n_rec_frozen_1000` (p50) | `14,960 µs` | `14,432 µs` | `-3.5%` | Faster |
| `N01_512n_rec_frozen_250` (p50) | `7,593 µs` | `7,291 µs` | `-4.0%` | Faster |
| `N02_8t` persistent pool (16,384 items) | `383 µs` | `336 µs` | `-12.3%` | Exact hash `b5406d5f7dd723ee` |
| `N04_1000` MNEMOSYNE enc/dec | `863 / 1,781 µs` | `910 / 1,662 µs` | `+5.4% / -6.7%` | `20×` atomic reopen PASS |
| `N05` `256²..8192²` BIOSPHERE II | `drift=0`, `8,799 B` | `drift=0`, `8,799 B` | Identical | Exact |
| `N06` SYNAPSE overhead | `+8.4%` | `-2.1%` | Noise | Exact hash parity (one intermediate run saw `+27.3%` laptop P/E jitter) |
| `N07` 256-agent integrated | `293,831 dec/s` | `262,211 dec/s` | **`-10.7%`** | Intentional `flush_subnormal` cost during active learning |
| `eco_tiered_100` (p50) | `12.3 µs` | `9.8 µs` | `-20.3%` | Faster |
| `eco_tiered_1000` (p50) | `345.4 µs` | `297.5 µs` | `-13.9%` | Faster |
| `proj_storm_1000` (p50) | `150.6 µs` | `161.4 µs` | `+7.2%` | Within 10% |
| `living_terrain` (p50) | `199.1 µs` | `191.9 µs` | `-3.6%` | Faster |
| `lumen2_8192+rgb` (p50) | `141.4 µs` | `125.0 µs` | `-11.6%` | Faster |
| `parallel_determ` (`8t`) | `3.684 ms` | `2.394 ms` | `-35.0%` | `bit_exact=true` |
| `noosphere_civilization_scenario` | `c220589997c1c480` | `c220589997c1c480` | Exact | `5_adaptive_neural`: `-1516.9 / 319224.0 / dL1=5.844` |
| `noosphere_consumer_validation` | `3148d31584b53c73` / `97e409ce68ff0b7f` | Exact match | Exact | 4/4 PASS |

## 4. New AION Benchmarks (`aion_benchmark_suite`, 500 ticks)

| Workers | Wall Time | Throughput | p50 | p95 | p99 | max | Tracked Bytes | State Hash |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `1` | `61,016 µs` | **`8,194.6 ticks/s`** | `106 µs` | `192 µs` | `248 µs` | `439 µs` | `35,940 B` | `3a856a2516301d5c` |
| `2` | `102,881 µs` | `4,860.0 ticks/s` | `200 µs` | `286 µs` | `381 µs` | `603 µs` | `35,940 B` | `3a856a2516301d5c` |
| `4` | `102,036 µs` | `4,900.2 ticks/s` | `188 µs` | `301 µs` | `370 µs` | `436 µs` | `35,940 B` | `3a856a2516301d5c` |
| `8` | `128,757 µs` | `3,883.3 ticks/s` | `238 µs` | `409 µs` | `501 µs` | `708 µs` | `35,940 B` | `3a856a2516301d5c` |

- **ORACLE mixed-workload overhead (`stride=16`)**: `disabled = 56,775 µs`, `enabled = 56,991 µs`, **`delta = +0.38%`**, `parity = PASS`.
- (On the tiny `16×16` grid, thread-pool barrier cost outweighs `106 µs` of serial work; exact hash parity holds at `1/2/4/8` workers.)

## 5. Desktop Hardware Vulkan Probe (`native/aion-vk/lumen_aion_vk_probe.cpp`)

- **Device**: `NVIDIA GeForce RTX 4070 Laptop GPU` (Vulkan `1.4.351`, `hw_timestamps = 1`)
- **CPU packet generation** (`eidolith_aion_lumen_build_frame_v1`): `36 µs`
- **Shader & pipeline compile** (warm driver cache): `2,097 µs` (cold first run: `367,689 µs`; resource-loss recompile: `1,632 µs`)
- **Vulkan GPU execution** (hardware timestamp query, `320×240` offscreen): `12 µs`
- **FX & integrity checks**: `fx_on_quads = 25`, `fx_off_quads = 4`, `toggle_diff_px = 76,800`, **`seam_ok = 1`**, **`recovery_exact = 1`**, `upload_bytes = 16`

## 6. Honest Multi-Seed `GENESIS` ALife Trials (`aion_genesis_trials`, 8 seeds × 120 ticks)

| Cohort | Mean Pop | Extinct | Mean Forage Eff. | Mean `dL1` | Total Births | Total Migrations |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `frozen_locked` | `8.8` | `4/8` | `0.435` | `0.000` | `233` | `85` |
| `frozen_evolving` | `8.2` | `4/8` | `0.422` | `0.000` | `222` | `83` |
| `adaptive_locked` | `11.2` | `3/8` | `0.565` | `1.912` | `379` | `154` |
| `adaptive_evolving` | **`14.5`** | **`3/8`** | **`0.582`** | `1.993` | **`424`** | **`172`** |

All 8 seeds (including unfavorable `0`-population extinctions on seeds `101`/`303`/`606`/`707`/`808`) are preserved verbatim in the benchmark results archive.
