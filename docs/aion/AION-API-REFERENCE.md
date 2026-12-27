# EIDOLITH v0.6.0 — AION API Reference

## Public C11 ABI (`engine/eidolith-ffi/include/eidolith_aion_v1.h`)

- **ABI Version**: `EIDOLITH_AION_ABI_VERSION == 1u`
- **Engine Version Reported**: `0.6.0` (`eidolith_aion_engine_version_v1`)
- **Ownership**: Single-owner handle (`EidolithAionHandle*`). Wrong-thread mutation returns `EIDOLITH_AION_ERR_THREAD_AFFINITY` (`-12`). Panic containment converts Rust panics to `EIDOLITH_AION_ERR_PANIC` (`-13`).
- **Two-Call Capacity Pattern**: `eidolith_aion_lumen_build_frame_v1`, `eidolith_aion_encode_checkpoint_v1`, `eidolith_aion_oracle_export_json_v1`, and `eidolith_aion_oracle_export_csv_v1` accept a `NULL` output pointer to query exact required size, and return `EIDOLITH_AION_ERR_BUFFER_TOO_SMALL` (`-8`) when provided capacity is insufficient.

### Error Codes

| Constant | Value | Meaning |
| --- | ---: | --- |
| `EIDOLITH_AION_OK` | `0` | Success |
| `EIDOLITH_AION_ERR_NULL` | `-1` | Required pointer argument was null |
| `EIDOLITH_AION_ERR_BAD_ARG` | `-2` | Out-of-range coordinate, enum, or scalar |
| `EIDOLITH_AION_ERR_BAD_STRUCT_SIZE` | `-3` | `struct_size` smaller than compiled struct |
| `EIDOLITH_AION_ERR_UNSUPPORTED_VER` | `-4` | Unknown `abi_version` or codec version |
| `EIDOLITH_AION_ERR_MISSING_DEP` | `-5` | Requested capability missing transitive dependency |
| `EIDOLITH_AION_ERR_CAP_UNAVAILABLE` | `-6` | Requested capability unknown or not compiled in |
| `EIDOLITH_AION_ERR_INVALID_COMBO` | `-7` | Invalid mode/capability combination (e.g., strict headless + `LUMEN II`) |
| `EIDOLITH_AION_ERR_BUFFER_TOO_SMALL` | `-8` | Caller buffer smaller than required output |
| `EIDOLITH_AION_ERR_FULL` | `-9` | Cap/queue/export limit reached |
| `EIDOLITH_AION_ERR_CORRUPT` | `-10` | CRC-32, magic, length, or non-finite validation failure |
| `EIDOLITH_AION_ERR_STATE` | `-11` | Invalid lifecycle state (paused or shut down) |
| `EIDOLITH_AION_ERR_THREAD_AFFINITY` | `-12` | Mutation attempted off owning thread |
| `EIDOLITH_AION_ERR_PANIC` | `-13` | Internal panic safely contained |

### Function Groups

- **Version & Capability Negotiation**: `eidolith_aion_abi_version_v1`, `eidolith_aion_engine_version_v1`, `eidolith_aion_compiled_capabilities_v1`, `eidolith_aion_required_dependencies_v1`, `eidolith_aion_validate_config_v1`
- **Lifecycle**: `eidolith_aion_create_v1`, `eidolith_aion_destroy_v1`, `eidolith_aion_shutdown_v1`, `eidolith_aion_cancel_v1`, `eidolith_aion_set_paused_v1`, `eidolith_aion_step_v1`
- **CHRONOS**: `eidolith_aion_chronos_set_observer_v1`, `eidolith_aion_chronos_spawn_entity_v1`, `eidolith_aion_chronos_set_region_override_v1`, `eidolith_aion_chronos_schedule_event_v1`
- **ATLAS**: `eidolith_aion_atlas_request_region_v1`, `eidolith_aion_atlas_apply_edit_v1`, `eidolith_aion_atlas_poll_v1`, `eidolith_aion_atlas_checkpoint_v1`
- **AEGIS Governor**: `eidolith_aion_aegis_set_profile_v1`, `eidolith_aion_aegis_report_telemetry_v1`, `eidolith_aion_aegis_get_budget_v1`
- **LUMEN II**: `eidolith_aion_lumen_configure_v1`, `eidolith_aion_lumen_submit_light_v1`, `eidolith_aion_lumen_submit_sprite_v1`, `eidolith_aion_lumen_build_frame_v1` (emits 68-byte `EidolithAionQuadV1` matching `native/lumen/shaders/lumen_quad.vert`)
- **GENESIS ALife**: `eidolith_aion_genesis_spawn_founder_v1`, `eidolith_aion_genesis_set_adaptation_v1`, `eidolith_aion_genesis_stats_v1`
- **ENTROPY**: `eidolith_aion_entropy_set_cell_v1`, `eidolith_aion_entropy_set_field_source_v1`, `eidolith_aion_entropy_ledger_v1`
- **NEXUS & Checkpoints**: `eidolith_aion_snapshot_stats_v1`, `eidolith_aion_encode_checkpoint_v1`, `eidolith_aion_restore_checkpoint_v1` (transactional staging before atomic commit; `AICK` v1 bundle wrapping `CHR1`, `ENT1`, and `GNS2`)
- **ORACLE**: `eidolith_aion_oracle_set_enabled_v1`, `eidolith_aion_oracle_reset_v1`, `eidolith_aion_oracle_export_json_v1`, `eidolith_aion_oracle_export_csv_v1`

## C++17 RAII Wrapper (`engine/eidolith-ffi/include/eidolith_aion.hpp`)

`eidolith::aion::Engine` provides move-only RAII ownership over `EidolithAionHandle*`, plus `valid()`, `step()`, `pause(bool)`, `cancel()`, `shutdown()`, `stats()`, `encode_checkpoint()`, `restore_checkpoint()`, `export_oracle_json()`, `export_oracle_csv()`, and `eidolith::aion::compiled_capabilities()`.

## Binary Codecs Introduced in v0.6.0

| Magic | Version | Module | Integrity | Notes |
| --- | ---: | --- | --- | --- |
| `CHR1` | `1` | `eidolith::chronos` | IEEE CRC-32 | Regions, named identity vault, deferred events, irreversible log |
| `ATLS` | `1` | `eidolith::atlas` | IEEE CRC-32 | Authoritative per-region edit deltas independent of residency, two-generation rollback |
| `ENT1` | `1` | `eidolith::entropy` | IEEE CRC-32 | Fixed-point cell state, conservation ledgers, influence field configs |
| `GNS2` | `1` | `eidolith::genesis_alife` | IEEE CRC-32 | Config + `GenesisAdaptationMode`, full `LineageRegistry`, habitats, organisms, inherited genes |
| `AICK` | `1` | `eidolith-ffi::aion_v1` | IEEE CRC-32 | Multi-section checkpoint envelope bundling `CHR1`/`ENT1`/`GNS2` atomically |

## LUMEN II Shader FX Flags (`native/lumen/shaders/lumen_quad.frag`)

Legacy bits (`1<<8`..`1<<12`) remain unchanged; additive AION bits widened the mask from `0x1f00u` to `0x0001ff00u`:

- `1<<13`: `FX_SHADOW_OCCLUDED`
- `1<<14`: `FX_PLANAR_REFLECTION`
- `1<<15`: `FX_LAYERED_PARALLAX_FOG`
- `1<<16`: `FX_POST_TONEMAP`
