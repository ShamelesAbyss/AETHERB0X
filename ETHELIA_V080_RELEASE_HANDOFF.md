# EIDOLITH v0.8.0 — ETHELIA: Release & Integration Handoff

## Summary
- **Official Release:** `EIDOLITH v0.8.0 — ETHELIA: The Infinite Bestiary`
- **Previous Foundation:** `v0.7.0 — PROMETHEUS` (`6851ad796e3737eb67159230f6e91e65a071a9bf`)
- **Opt-In Crate:** `engine/eidolith-ethelia` (`0.8.0`, `#![forbid(unsafe_code)]`, 0 external Rust crates, MSRV `1.70+`, Apache-2.0)
- **Strict Isolation:** Zero downstream repositories modified (`Vesperwake`, `Chimera Foundry`, `Noema`, `Demiurge`, `The Last Expedition`). Android `arm64-v8a` `libeidolith_ffi.a` contains `HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`, `HAS_ETHELIA_SYMBOLS=0`.

## Subsystem Inventory
| Crate / Module | Version | Status | Notes |
| --- | --- | --- | --- |
| `engine/eidolith` | `0.8.0` | Stable | Preserves `v0.2.0`–`v0.7.0` APIs, codecs, and `nexus.rs` C ABI minor `6` |
| `engine/eidolith-horizon` | `0.8.0` | Stable | Streaming runtime & EHS1/EHS2 transactional persistence |
| `engine/eidolith-ffi` | `0.8.0` | Stable | C11/C++17 SDK (`7/7` MSVC `/W4 /WX`, Linux UBSan, Android `arm64-v8a`) |
| `engine/eidolith-cosmogenesis-3d` | `0.8.0` | Prototype | Excluded from Android 2D |
| `engine/eidolith-prometheus` | `0.8.0` | Stable (opt-in) | `7/7` bit-exact reconstruction (`prometheus-0.8.0`) |
| `engine/eidolith-ethelia` | `0.8.0` | Stable (opt-in) | 14 modules, 12/12 hardened validation tests, 12/12 bit-exact reconstruction |

## Hardened Public Entry Points (`eidolith-ethelia`)
- **Errors:** `EtheliaError` (`Display + std::error::Error`)
- **Lossless Blueprints:** `CreatureBlueprint::to_compact_bytes` / `from_compact_bytes` (`ETH1` v2, `228 B`, IEEE CRC-32), `CreatureBlueprint::recombine_v2` (calls `eidolith::hereditas::reproduce_sexual`), quantized `[0..=1000]` `to_hereditas_u16`
- **Ecosystem & LOD:** `EtheliaEcosystemWorld::with_config`, `EcosystemRegime`, `transition_lod`, `recolonize_from_neighbor`, `oracle_enabled` read-only hash parity
- **Locomotion & Anatomy QA:** `evaluate_creature_pose` (`solved_end` contacts), `validate_creature_locomotion`, `verify_skeleton_geometry_attachment`
- **PNG & Portable Packages:** `decode_rgba_png`, `read_png_verified`, `bake_portable_creature_package`, `validate_portable_package`, `SharedSpeciesTemplate`

## Honest Unmeasured / External Items
- Physical `Pixel 10 Pro Fold` (GrapheneOS) FPS/RAM/thermal telemetry: **`UNMEASURED`** (no device connected).
- Horizon Lab release APK QA signing (`versionCode = 11`, `"0.8.0-ethelia"`): **`BLOCKED_EXTERNAL`** (keystore credentials not hosted).

## Integration Quickstart
- Pin git tag `v0.8.0` and add `eidolith-ethelia` as an **optional** dependency for offline tools or desktop bestiary workflows.
- Pre-bake `ethelia.creature_package.v1` bundles offline, verify with `validate_portable_package`, and instantiate runtime recolor/glow variants with `SharedSpeciesTemplate::instantiate_variant`.
- Full API details: [docs/ethelia/DOWNSTREAM_INTEGRATION_GUIDE.md](docs/ethelia/DOWNSTREAM_INTEGRATION_GUIDE.md) and [docs/release-v0.8.0.md](docs/release-v0.8.0.md).
