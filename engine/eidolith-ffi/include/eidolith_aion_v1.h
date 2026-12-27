/* SPDX-License-Identifier: Apache-2.0 */
#ifndef EIDOLITH_AION_V1_H
#define EIDOLITH_AION_V1_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define EIDOLITH_AION_ABI_VERSION 1u

#define EIDOLITH_AION_CAP_CHRONOS  (1u << 0)
#define EIDOLITH_AION_CAP_ATLAS    (1u << 1)
#define EIDOLITH_AION_CAP_AEGIS    (1u << 2)
#define EIDOLITH_AION_CAP_LUMEN_II (1u << 3)
#define EIDOLITH_AION_CAP_GENESIS  (1u << 4)
#define EIDOLITH_AION_CAP_ENTROPY  (1u << 5)
#define EIDOLITH_AION_CAP_NEXUS    (1u << 6)
#define EIDOLITH_AION_CAP_ORACLE   (1u << 7)
#define EIDOLITH_AION_CAP_ALL      0xFFu

#define EIDOLITH_AION_MODE_HEADLESS_STRICT     (1u << 0)
#define EIDOLITH_AION_MODE_SERIAL_ONLY         (1u << 1)
#define EIDOLITH_AION_MODE_ALLOW_AGGREGATION   (1u << 2)
#define EIDOLITH_AION_MODE_DIAGNOSTICS_ENABLED (1u << 3)

#define EIDOLITH_AION_OK                      0
#define EIDOLITH_AION_ERR_NULL               -1
#define EIDOLITH_AION_ERR_BAD_ARG            -2
#define EIDOLITH_AION_ERR_BAD_STRUCT_SIZE    -3
#define EIDOLITH_AION_ERR_UNSUPPORTED_VER    -4
#define EIDOLITH_AION_ERR_MISSING_DEP        -5
#define EIDOLITH_AION_ERR_CAP_UNAVAILABLE    -6
#define EIDOLITH_AION_ERR_INVALID_COMBO      -7
#define EIDOLITH_AION_ERR_BUFFER_TOO_SMALL   -8
#define EIDOLITH_AION_ERR_FULL               -9
#define EIDOLITH_AION_ERR_CORRUPT            -10
#define EIDOLITH_AION_ERR_STATE              -11
#define EIDOLITH_AION_ERR_THREAD_AFFINITY    -12
#define EIDOLITH_AION_ERR_PANIC              -13

typedef struct EidolithAionHandle EidolithAionHandle;

typedef struct EidolithAionConfigV1 {
    uint32_t abi_version;
    uint32_t struct_size;
    uint64_t world_seed;
    int32_t world_width;
    int32_t world_height;
    uint32_t requested_capabilities;
    uint32_t mode_flags;
    uint32_t worker_count;
    uint32_t aegis_profile; /* 0=Efficiency, 1=Balanced, 2=Performance, 3=Overdrive */
    uint64_t max_memory_bytes;
    uint32_t max_agents;
    uint32_t max_resident_regions;
    uint32_t tick_hz;
    uint32_t _reserved;
} EidolithAionConfigV1;

typedef struct EidolithAionStatsV1 {
    uint32_t abi_version;
    uint32_t struct_size;
    uint64_t tick;
    uint64_t state_hash;
    uint32_t active_capabilities;
    uint32_t lifecycle_state;
    uint32_t allocated_workers;
    uint32_t aegis_pressure_level;
    uint32_t aegis_reason_code;
    uint32_t atlas_resident_regions;
    uint32_t atlas_dirty_regions;
    uint32_t genesis_live_pop;
    uint64_t chronos_named_intact;
    uint64_t chronos_backlog_ticks;
    uint64_t entropy_h2o_total;
    uint64_t entropy_sediment_total;
    uint64_t tracked_total_bytes;
} EidolithAionStatsV1;

/* Exact 68-byte layout matching native/lumen/shaders/lumen_quad.vert */
typedef struct EidolithAionQuadV1 {
    float x0, y0, x1, y1;
    float u0, v0, u1, v1;
    float tr, tg, tb, ta;
    float br, bg, bb, ba;
    uint32_t flags;
} EidolithAionQuadV1;

typedef struct EidolithAionBudgetV1 {
    uint32_t profile;
    uint32_t pressure_level;
    uint32_t reason_code;
    uint32_t worker_target;
    uint64_t cache_bytes_budget;
    uint32_t prefetch_rings;
    uint32_t max_particles;
    uint32_t lumen_tier;
    uint32_t allow_post_fx;
    uint32_t allow_reflections;
    uint32_t oracle_sample_stride;
    uint64_t frame_budget_us;
} EidolithAionBudgetV1;

/* Version & capability negotiation */
uint32_t eidolith_aion_abi_version_v1(void);
int32_t eidolith_aion_engine_version_v1(uint32_t* out_major, uint32_t* out_minor, uint32_t* out_patch);
uint32_t eidolith_aion_compiled_capabilities_v1(void);
int32_t eidolith_aion_required_dependencies_v1(uint32_t requested_caps, uint32_t* out_full_caps);
int32_t eidolith_aion_validate_config_v1(const EidolithAionConfigV1* config);

/* Lifecycle & authoritative single-owner execution */
EidolithAionHandle* eidolith_aion_create_v1(const EidolithAionConfigV1* config);
void eidolith_aion_destroy_v1(EidolithAionHandle* handle);
int32_t eidolith_aion_shutdown_v1(EidolithAionHandle* handle);
int32_t eidolith_aion_cancel_v1(EidolithAionHandle* handle);
int32_t eidolith_aion_set_paused_v1(EidolithAionHandle* handle, uint8_t paused);
int32_t eidolith_aion_step_v1(EidolithAionHandle* handle);

/* CHRONOS */
int32_t eidolith_aion_chronos_set_observer_v1(
    EidolithAionHandle* handle, uint64_t observer_id, int32_t x, int32_t y,
    int32_t full_r, int32_t red_r, int32_t agg_r);
int32_t eidolith_aion_chronos_spawn_entity_v1(
    EidolithAionHandle* handle, uint64_t entity_id, int32_t chunk_x, int32_t chunk_y,
    uint8_t is_named, int64_t energy, uint64_t payload_tag);
int32_t eidolith_aion_chronos_set_region_override_v1(
    EidolithAionHandle* handle, int32_t chunk_x, int32_t chunk_y, uint8_t has_override, uint8_t tier);
int32_t eidolith_aion_chronos_schedule_event_v1(
    EidolithAionHandle* handle, int32_t chunk_x, int32_t chunk_y,
    uint64_t due_tick, uint64_t entity_id, uint16_t kind, int64_t payload);

/* ATLAS */
int32_t eidolith_aion_atlas_request_region_v1(
    EidolithAionHandle* handle, int32_t rx, int32_t ry, uint8_t priority);
int32_t eidolith_aion_atlas_apply_edit_v1(
    EidolithAionHandle* handle, int64_t tx, int64_t ty, uint16_t material_id);
int32_t eidolith_aion_atlas_poll_v1(
    EidolithAionHandle* handle, size_t budget, uint32_t* out_published);
int32_t eidolith_aion_atlas_checkpoint_v1(
    EidolithAionHandle* handle, uint32_t* out_flushed);

/* AEGIS Governor */
int32_t eidolith_aion_aegis_set_profile_v1(EidolithAionHandle* handle, uint32_t profile);
int32_t eidolith_aion_aegis_report_telemetry_v1(
    EidolithAionHandle* handle, uint64_t now_us, uint8_t has_mem, uint16_t mem_permille,
    uint8_t has_thermal, uint8_t thermal_severity, uint8_t has_cpu, uint64_t cpu_us,
    uint32_t display_hz);
int32_t eidolith_aion_aegis_get_budget_v1(
    const EidolithAionHandle* handle, EidolithAionBudgetV1* out_budget);

/* LUMEN II */
int32_t eidolith_aion_lumen_configure_v1(
    EidolithAionHandle* handle, uint8_t quality_tier, uint8_t shadows,
    uint8_t fog_weather, uint8_t reflections, uint8_t parallax, uint8_t post_fx);
int32_t eidolith_aion_lumen_submit_light_v1(
    EidolithAionHandle* handle, float x, float y, float radius,
    float r, float g, float b, float intensity);
int32_t eidolith_aion_lumen_submit_sprite_v1(
    EidolithAionHandle* handle, uint32_t tex_id, uint8_t layer,
    float x, float y, float w, float h,
    float r, float g, float b, float a, uint32_t flags);
int32_t eidolith_aion_lumen_build_frame_v1(
    EidolithAionHandle* handle, float view_w, float view_h,
    float cam_x, float cam_y, float water_y,
    EidolithAionQuadV1* out_quads, size_t quad_cap, size_t* out_count);

/* GENESIS ALife */
int32_t eidolith_aion_genesis_spawn_founder_v1(
    EidolithAionHandle* handle, uint32_t habitat_id, uint8_t role,
    int64_t energy, float forage_eff, float thermal_opt_c, uint64_t* out_org_id);
int32_t eidolith_aion_genesis_set_adaptation_v1(
    EidolithAionHandle* handle, uint8_t enable_learning, uint32_t max_learners);
int32_t eidolith_aion_genesis_stats_v1(
    const EidolithAionHandle* handle, uint32_t* out_live_pop,
    uint32_t* out_max_gen, uint64_t* out_births, uint64_t* out_migrations);

/* ENTROPY */
int32_t eidolith_aion_entropy_set_cell_v1(
    EidolithAionHandle* handle, int32_t x, int32_t y,
    int32_t elevation_cm, uint32_t water_mu, uint16_t soil_moisture_mu,
    uint16_t fuel_mu, uint8_t material, uint8_t burning);
int32_t eidolith_aion_entropy_set_field_source_v1(
    EidolithAionHandle* handle, int32_t x, int32_t y, uint32_t channel, uint16_t value);
int32_t eidolith_aion_entropy_ledger_v1(
    const EidolithAionHandle* handle, uint64_t* out_h2o_total,
    uint64_t* out_sediment_total, uint64_t* out_field_neutralized, uint64_t* out_collapses);

/* NEXUS snapshots & transactional checkpoints */
int32_t eidolith_aion_snapshot_stats_v1(
    const EidolithAionHandle* handle, EidolithAionStatsV1* out_stats);
int32_t eidolith_aion_encode_checkpoint_v1(
    const EidolithAionHandle* handle, uint8_t* out_bytes, size_t byte_cap, size_t* out_len);
int32_t eidolith_aion_restore_checkpoint_v1(
    EidolithAionHandle* handle, const uint8_t* bytes, size_t byte_len);

/* ORACLE diagnostics */
int32_t eidolith_aion_oracle_set_enabled_v1(EidolithAionHandle* handle, uint8_t enabled);
int32_t eidolith_aion_oracle_reset_v1(EidolithAionHandle* handle);
int32_t eidolith_aion_oracle_export_json_v1(
    EidolithAionHandle* handle, uint8_t* out_utf8, size_t cap, size_t* out_len);
int32_t eidolith_aion_oracle_export_csv_v1(
    EidolithAionHandle* handle, uint8_t* out_utf8, size_t cap, size_t* out_len);

#ifdef __cplusplus
}
#endif

#endif /* EIDOLITH_AION_V1_H */
