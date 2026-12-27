/* SPDX-License-Identifier: Apache-2.0 */
#include "eidolith_aion.hpp"
#include <cassert>
#include <cstdio>

int main() {
    EidolithAionConfigV1 cfg{};
    cfg.abi_version = EIDOLITH_AION_ABI_VERSION;
    cfg.struct_size = static_cast<uint32_t>(sizeof(cfg));
    cfg.world_seed = 777777ULL;
    cfg.world_width = 16;
    cfg.world_height = 16;
    cfg.requested_capabilities = eidolith::aion::compiled_capabilities();
    cfg.mode_flags = EIDOLITH_AION_MODE_ALLOW_AGGREGATION | EIDOLITH_AION_MODE_DIAGNOSTICS_ENABLED;
    cfg.worker_count = 1;
    cfg.aegis_profile = 1;
    cfg.max_memory_bytes = 64ULL * 1024ULL * 1024ULL;
    cfg.max_agents = 32;
    cfg.max_resident_regions = 16;
    cfg.tick_hz = 60;

    eidolith::aion::Engine eng(cfg);
    assert(eng.valid());
    assert(eng.step() == EIDOLITH_AION_OK);
    EidolithAionStatsV1 st{};
    assert(eng.stats(st));
    assert(st.tick == 1ULL);
    auto ck = eng.encode_checkpoint();
    assert(!ck.empty());
    assert(eng.restore_checkpoint(ck));
    auto json = eng.export_oracle_json();
    auto csv = eng.export_oracle_csv();
    assert(!json.empty() && !csv.empty());
    assert(eng.pause(true) == EIDOLITH_AION_OK);
    assert(eng.step() == EIDOLITH_AION_ERR_STATE);
    assert(eng.pause(false) == EIDOLITH_AION_OK);
    assert(eng.cancel() == EIDOLITH_AION_OK);
    assert(eng.shutdown() == EIDOLITH_AION_OK);
    std::printf("AION_CPP_ABI_PASS tick=%llu ck_bytes=%zu json_bytes=%zu\n",
                static_cast<unsigned long long>(st.tick), ck.size(), json.size());
    return 0;
}
