# EIDOLITH v0.6.0 — Migration & Compatibility

## Zero Breaking Changes

`EIDOLITH v0.6.0 — AION` is 100% additive relative to `v0.5.0 — NOOSPHERE` and `v0.4.0 — LEVIATHAN`:

- All existing C ABIs remain intact and tested in CI/MSVC: `eidolith_noosphere_v1.h`, `eidolith_noosphere.hpp`, `eidolith_leviathan_v1.h`, `eidolith_runtime_v2.h`, `eidolith_worldforge_v1.h`, `eidolith_frame_v1.h`, `eidolith_engine_v2.h`, `eidolith_horizon_v2.h`, and `eidolith_cosmogenesis_v4.h`.
- Existing `src/aegis.rs` (runtime integrity) and `src/genesis.rs` (WorldForge I terrain) are untouched.
- Default Cargo feature (`full-simulation`) enables `legacy-subsystems`, so existing Rust callers compile without feature edits.
- Legacy codecs (`EWFG`, `EHS1`, `EHS2`, `ELT1`, `EK2D`, `EK2V2`, `BSP2`, `BRN1`, `MNM1` v1/v2, `GEN1`/`ENCP`, `EU3D`) remain unchanged.
- `noosphere_consumer_validation` deterministic hashes match `v0.5.0` exactly:
  - `CONSUMER_1_DEMIURGE_PASS`: `3148d31584b53c73`
  - `CONSUMER_4_TACTICAL_PASS`: `97e409ce68ff0b7f`
- `noosphere_civilization_scenario` hash matches `v0.5.0` exactly: `c220589997c1c480`.

## Opting Into Modular Builds

```toml
# Dedicated headless simulation server (drops LUMEN II, ENTROPY, GENESIS & legacy modules)
eidolith = { path = "../eidolith", default-features = false, features = ["minimal-headless"] }

# Thin client renderer (drops simulation & legacy modules)
eidolith = { path = "../eidolith", default-features = false, features = ["renderer-only"] }

# Full engine (default)
eidolith = { path = "../eidolith" }
```

## Subnormal Floating-Point Guard (`cortex.rs`)

`v0.6.0` adds `flush_subnormal(v: f32)` (flushing `|v| < f32::MIN_POSITIVE` to `0.0`) inside `CORTEX` `apply_learning_budgeted` and `update_eligibility_traces` to prevent x86 microcode subnormal traps during long-running eligibility-trace decay without perturbing normal-range `v0.5.0` hashes.

## Rollback

If a downstream integrator needs to revert to `v0.5.0`, pin back to tag `v0.5.0` (`8be5e885e94770352b965be508c9e097e6425de0`). `v0.6.0` introduces new opt-in `AICK`/`CHR1`/`ATLS`/`ENT1`/`GNS2` codecs and never mutates existing `v0.5.0` save files.
