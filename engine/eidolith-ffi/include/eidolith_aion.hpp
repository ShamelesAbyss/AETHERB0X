/* SPDX-License-Identifier: Apache-2.0 */
#ifndef EIDOLITH_AION_HPP
#define EIDOLITH_AION_HPP

#include "eidolith_aion_v1.h"
#include <cstdint>
#include <string>
#include <vector>

namespace eidolith::aion {

inline uint32_t compiled_capabilities() noexcept {
    return eidolith_aion_compiled_capabilities_v1();
}

class Engine {
public:
    explicit Engine(const EidolithAionConfigV1& cfg) noexcept
        : handle_(eidolith_aion_create_v1(&cfg)) {}

    ~Engine() noexcept {
        if (handle_) {
            eidolith_aion_destroy_v1(handle_);
        }
    }

    Engine(const Engine&) = delete;
    Engine& operator=(const Engine&) = delete;

    Engine(Engine&& other) noexcept : handle_(other.handle_) {
        other.handle_ = nullptr;
    }

    Engine& operator=(Engine&& other) noexcept {
        if (this != &other) {
            if (handle_) eidolith_aion_destroy_v1(handle_);
            handle_ = other.handle_;
            other.handle_ = nullptr;
        }
        return *this;
    }

    bool valid() const noexcept { return handle_ != nullptr; }
    EidolithAionHandle* raw() noexcept { return handle_; }
    const EidolithAionHandle* raw() const noexcept { return handle_; }

    int32_t step() noexcept { return eidolith_aion_step_v1(handle_); }
    int32_t pause(bool paused) noexcept { return eidolith_aion_set_paused_v1(handle_, paused ? 1 : 0); }
    int32_t cancel() noexcept { return eidolith_aion_cancel_v1(handle_); }
    int32_t shutdown() noexcept { return eidolith_aion_shutdown_v1(handle_); }

    bool stats(EidolithAionStatsV1& out) const noexcept {
        out.abi_version = EIDOLITH_AION_ABI_VERSION;
        out.struct_size = sizeof(EidolithAionStatsV1);
        return eidolith_aion_snapshot_stats_v1(handle_, &out) == EIDOLITH_AION_OK;
    }

    std::vector<uint8_t> encode_checkpoint() const {
        size_t need = 0;
        if (eidolith_aion_encode_checkpoint_v1(handle_, nullptr, 0, &need) != EIDOLITH_AION_OK) {
            return {};
        }
        std::vector<uint8_t> buf(need);
        size_t written = 0;
        if (eidolith_aion_encode_checkpoint_v1(handle_, buf.data(), buf.size(), &written) != EIDOLITH_AION_OK) {
            return {};
        }
        buf.resize(written);
        return buf;
    }

    bool restore_checkpoint(const std::vector<uint8_t>& bytes) noexcept {
        return eidolith_aion_restore_checkpoint_v1(handle_, bytes.data(), bytes.size()) == EIDOLITH_AION_OK;
    }

    std::string export_oracle_json() {
        size_t need = 0;
        if (eidolith_aion_oracle_export_json_v1(handle_, nullptr, 0, &need) != EIDOLITH_AION_OK) {
            return {};
        }
        std::vector<uint8_t> buf(need);
        size_t written = 0;
        if (eidolith_aion_oracle_export_json_v1(handle_, buf.data(), buf.size(), &written) != EIDOLITH_AION_OK) {
            return {};
        }
        return std::string(reinterpret_cast<const char*>(buf.data()), written);
    }

    std::string export_oracle_csv() {
        size_t need = 0;
        if (eidolith_aion_oracle_export_csv_v1(handle_, nullptr, 0, &need) != EIDOLITH_AION_OK) {
            return {};
        }
        std::vector<uint8_t> buf(need);
        size_t written = 0;
        if (eidolith_aion_oracle_export_csv_v1(handle_, buf.data(), buf.size(), &written) != EIDOLITH_AION_OK) {
            return {};
        }
        return std::string(reinterpret_cast<const char*>(buf.data()), written);
    }

private:
    EidolithAionHandle* handle_ = nullptr;
};

} // namespace eidolith::aion

#endif /* EIDOLITH_AION_HPP */
