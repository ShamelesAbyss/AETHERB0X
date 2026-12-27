/* SPDX-License-Identifier: Apache-2.0 */
#include "eidolith_aion_v1.h"
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>

static uint64_t run_oracle_parity_probe(uint8_t enable_oracle) {
    EidolithAionConfigV1 cfg = {0};
    cfg.abi_version = EIDOLITH_AION_ABI_VERSION;
    cfg.struct_size = (uint32_t)sizeof(cfg);
    cfg.world_seed = 424242ULL;
    cfg.world_width = 16;
    cfg.world_height = 16;
    cfg.requested_capabilities = eidolith_aion_compiled_capabilities_v1();
    cfg.mode_flags = EIDOLITH_AION_MODE_ALLOW_AGGREGATION | (enable_oracle ? EIDOLITH_AION_MODE_DIAGNOSTICS_ENABLED : 0u);
    cfg.worker_count = 1;
    cfg.aegis_profile = 1;
    cfg.max_memory_bytes = 64ULL * 1024ULL * 1024ULL;
    cfg.max_agents = 32;
    cfg.max_resident_regions = 32;
    cfg.tick_hz = 60;

    EidolithAionHandle* h = eidolith_aion_create_v1(&cfg);
    assert(h != NULL);
    assert(eidolith_aion_oracle_set_enabled_v1(h, enable_oracle) == EIDOLITH_AION_OK);

    uint32_t compiled = eidolith_aion_compiled_capabilities_v1();
    if (compiled & EIDOLITH_AION_CAP_CHRONOS) {
        assert(eidolith_aion_chronos_set_observer_v1(h, 1, 0, 0, 2, 3, 5) == EIDOLITH_AION_OK);
        assert(eidolith_aion_chronos_spawn_entity_v1(h, 9001, 0, 0, 1, 250, 0xCAFE) == EIDOLITH_AION_OK);
    }
    if (compiled & EIDOLITH_AION_CAP_ATLAS) {
        assert(eidolith_aion_atlas_apply_edit_v1(h, -10, -5, 42) == EIDOLITH_AION_OK);
        assert(eidolith_aion_atlas_request_region_v1(h, -1, -1, 0) == EIDOLITH_AION_OK);
        uint32_t pub = 0;
        assert(eidolith_aion_atlas_poll_v1(h, 4, &pub) == EIDOLITH_AION_OK);
    }
    if (compiled & EIDOLITH_AION_CAP_ENTROPY) {
        assert(eidolith_aion_entropy_set_cell_v1(h, 2, 2, 10, 500, 300, 0, 1, 0) == EIDOLITH_AION_OK);
        assert(eidolith_aion_entropy_set_field_source_v1(h, 3, 3, 0, 400) == EIDOLITH_AION_OK);
    }
    if (compiled & EIDOLITH_AION_CAP_GENESIS) {
        uint64_t oid = 0;
        assert(eidolith_aion_genesis_spawn_founder_v1(h, 1, 0, 120, 1.0f, 20.0f, &oid) == EIDOLITH_AION_OK);
        assert(oid > 0);
    }
    for (int i = 0; i < 8; ++i) {
        assert(eidolith_aion_step_v1(h) == EIDOLITH_AION_OK);
    }

    EidolithAionStatsV1 st = {0};
    assert(eidolith_aion_snapshot_stats_v1(h, &st) == EIDOLITH_AION_OK);
    assert(st.tick == 8ULL);

    if (enable_oracle) {
        size_t jlen = 0, clen = 0;
        assert(eidolith_aion_oracle_export_json_v1(h, NULL, 0, &jlen) == EIDOLITH_AION_OK);
        assert(jlen > 20);
        uint8_t* jbuf = (uint8_t*)malloc(jlen);
        assert(jbuf != NULL);
        assert(eidolith_aion_oracle_export_json_v1(h, jbuf, 4, &jlen) == EIDOLITH_AION_ERR_BUFFER_TOO_SMALL);
        assert(eidolith_aion_oracle_export_json_v1(h, jbuf, jlen, &jlen) == EIDOLITH_AION_OK);
        free(jbuf);

        assert(eidolith_aion_oracle_export_csv_v1(h, NULL, 0, &clen) == EIDOLITH_AION_OK);
        assert(clen > 20);
        uint8_t* cbuf = (uint8_t*)malloc(clen);
        assert(cbuf != NULL);
        assert(eidolith_aion_oracle_export_csv_v1(h, cbuf, clen, &clen) == EIDOLITH_AION_OK);
        free(cbuf);
    }

    /* Checkpoint roundtrip + corruption guard */
    size_t ck_len = 0;
    assert(eidolith_aion_encode_checkpoint_v1(h, NULL, 0, &ck_len) == EIDOLITH_AION_OK);
    assert(ck_len >= 12);
    uint8_t* ck = (uint8_t*)malloc(ck_len);
    assert(ck != NULL);
    assert(eidolith_aion_encode_checkpoint_v1(h, ck, ck_len, &ck_len) == EIDOLITH_AION_OK);
    assert(eidolith_aion_restore_checkpoint_v1(h, ck, ck_len) == EIDOLITH_AION_OK);
    ck[0] ^= 0xFF;
    assert(eidolith_aion_restore_checkpoint_v1(h, ck, ck_len) == EIDOLITH_AION_ERR_CORRUPT);
    free(ck);

    assert(eidolith_aion_shutdown_v1(h) == EIDOLITH_AION_OK);
    assert(eidolith_aion_step_v1(h) == EIDOLITH_AION_ERR_STATE);
    eidolith_aion_destroy_v1(h);
    return st.state_hash;
}

int main(void) {
    assert(eidolith_aion_abi_version_v1() == 1u);
    uint32_t maj = 0, min = 0, pat = 0;
    assert(eidolith_aion_engine_version_v1(&maj, &min, &pat) == EIDOLITH_AION_OK);
    assert(maj == 0u && min == 6u && pat == 0u);

    /* Null / bad struct size / unsupported version / invalid combination checks */
    assert(eidolith_aion_create_v1(NULL) == NULL);
    assert(eidolith_aion_validate_config_v1(NULL) == EIDOLITH_AION_ERR_NULL);

    EidolithAionConfigV1 bad = {0};
    bad.abi_version = 99u;
    bad.struct_size = (uint32_t)sizeof(bad);
    assert(eidolith_aion_validate_config_v1(&bad) == EIDOLITH_AION_ERR_UNSUPPORTED_VER);

    bad.abi_version = EIDOLITH_AION_ABI_VERSION;
    bad.struct_size = 8u; /* truncated older/invalid struct */
    assert(eidolith_aion_validate_config_v1(&bad) == EIDOLITH_AION_ERR_BAD_STRUCT_SIZE);

    uint32_t compiled = eidolith_aion_compiled_capabilities_v1();
    if (compiled & EIDOLITH_AION_CAP_LUMEN_II) {
        bad.struct_size = (uint32_t)sizeof(bad);
        bad.world_width = 64; bad.world_height = 64;
        bad.worker_count = 1; bad.max_memory_bytes = 16ULL * 1024ULL * 1024ULL;
        bad.max_resident_regions = 16; bad.tick_hz = 60;
        bad.requested_capabilities = EIDOLITH_AION_CAP_NEXUS | EIDOLITH_AION_CAP_AEGIS | EIDOLITH_AION_CAP_LUMEN_II;
        bad.mode_flags = EIDOLITH_AION_MODE_HEADLESS_STRICT;
        assert(eidolith_aion_validate_config_v1(&bad) == EIDOLITH_AION_ERR_INVALID_COMBO);
    }

    /* Repeated init / shutdown cycles + ORACLE parity */
    uint64_t h_off = run_oracle_parity_probe(0);
    uint64_t h_on = run_oracle_parity_probe(1);
    assert(h_off == h_on);

    /* Unavailable capability request rejected cleanly */
    uint32_t missing_bit = 1u << 25;
    uint32_t full_caps = 0;
    assert(eidolith_aion_required_dependencies_v1(missing_bit, &full_caps) == EIDOLITH_AION_ERR_CAP_UNAVAILABLE);

    printf("AION_C_ABI_PASS compiled_caps=0x%x hash=%016llx\n",
           compiled, (unsigned long long)h_on);
    return 0;
}
