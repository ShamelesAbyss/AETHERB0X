# EIDOLITH v0.6.0 Developer SDK Quick Start

Build modular, deterministic procedural worlds with multi-resolution simulation (`CHRONOS`), negative-coordinate streaming (`ATLAS`), adaptive budgeting (`AEGIS`), Vulkan-ready 2D rendering (`LUMEN II`), multi-generational ALife (`GENESIS`), coupled environmental physics (`ENTROPY`), and read-only profiling (`ORACLE`) — with **zero dependency on the EIDOLITH repository source tree**.

## Included Packages

| Package | Target | Contents |
| --- | --- | --- |
| `EIDOLITH-SDK-v0.6.0-Windows-x86_64.zip` | Windows x86_64 (MSVC 2022) | `include/`, `lib/eidolith_ffi.lib` (`full-simulation`, `horizon-v2`, `cosmogenesis-v4`), C11 & C++17 examples, `docs/release-v0.6.0.md` |
| `EIDOLITH-SDK-v0.6.0-Linux-x86_64.tar.gz` | Linux x86_64 (Ubuntu 24.04 CI) | `include/`, `lib/libeidolith_ffi.a`, C11 & C++17 examples (`-fsanitize=undefined` verified) |
| `EIDOLITH-SDK-v0.6.0-Android-arm64.zip` | Android `arm64-v8a` (API 26+, NDK `27.2.12479018`) | `include/`, `lib/arm64-v8a/libeidolith_ffi.a` (`horizon-v2`, 16 KiB `0x4000` aligned, zero 3D symbols) |

## First AION Session in C11 (`eidolith_aion_v1.h`)

**Linux:**
```sh
cc -std=c11 -Wall -Wextra -Werror -O2 -Ieidolith-sdk/include \
  eidolith-sdk/examples/aion_c_abi.c \
  eidolith-sdk/lib/libeidolith_ffi.a -ldl -lpthread -lm -o aion_c_abi
./aion_c_abi
```

**Windows (MSVC):**
```bat
cl /std:c11 /W4 /WX /O2 /Ieidolith-sdk\include ^
  eidolith-sdk\examples\aion_c_abi.c ^
  eidolith-sdk\lib\eidolith_ffi.lib ^
  ws2_32.lib userenv.lib bcrypt.lib ntdll.lib synchronization.lib
aion_c_abi.exe
```

**C++17 RAII Wrapper (`eidolith_aion.hpp`):**
```cpp
#include "eidolith_aion.hpp"

EidolithAionConfigV1 cfg{};
cfg.abi_version = EIDOLITH_AION_ABI_VERSION;
cfg.struct_size = static_cast<uint32_t>(sizeof(cfg));
cfg.world_seed = 20261226ULL;
cfg.world_width = 64;
cfg.world_height = 64;
cfg.requested_capabilities = eidolith::aion::compiled_capabilities();
cfg.mode_flags = EIDOLITH_AION_MODE_ALLOW_AGGREGATION | EIDOLITH_AION_MODE_DIAGNOSTICS_ENABLED;
cfg.worker_count = 1;
cfg.aegis_profile = 1; // Balanced
cfg.max_memory_bytes = 64ULL * 1024ULL * 1024ULL;
cfg.max_agents = 32;
cfg.max_resident_regions = 16;
cfg.tick_hz = 60;

eidolith::aion::Engine eng(cfg);
eng.step();
auto ck = eng.encode_checkpoint();
auto json = eng.export_oracle_json();
```

## Public C & C++ Headers

| Header | Purpose | Stability |
| --- | --- | --- |
| `eidolith_aion_v1.h` / `eidolith_aion.hpp` | Unified v0.6.0 AION capability-negotiated C11/C++17 API (all 8 systems + `AICK` checkpoint + `ORACLE` export) | Stable v1 (`default`, `minimal-headless`, `renderer-only`) |
| `eidolith_noosphere_v1.h` / `eidolith_noosphere.hpp` | v0.5.0 NOOSPHERE API (`CORTEX`, `HYPERION`, `HEREDITAS`, `MNEMOSYNE`, `BIOSPHERE II`, `SYNAPSE`) | Preserved (`legacy-subsystems`) |
| `eidolith_leviathan_v1.h` | v0.4.0 LEVIATHAN API (physics, projectiles, combat, eco, bosses, living terrain, LUMEN II) | Preserved (`legacy-subsystems`) |
| `eidolith_cosmogenesis_v4.h` / `eidolith_cosmogenesis.hpp` | `WorldPlan`, 32-material sampling, `AlchemySolver`, `EHS2`, acoustics | Opt-in (`cosmogenesis-v4`) |
| `eidolith_horizon_v2.h` | Long-horizon streaming, paged edits, `EHS1` checkpoints | Opt-in (`horizon-v2`) |
| `eidolith_worldforge_v1.h`, `eidolith_frame_v1.h`, `eidolith_engine_v2.h`, `eidolith_runtime_v2.h` | Core v1/v2 WorldForge, frame packet & runtime bridge ABIs | Preserved (`legacy-subsystems`) |

## Cargo Feature Profiles (`engine/eidolith`)

- `default` / `full-simulation`: All 8 AION systems + `legacy-subsystems`
- `minimal-headless`: `nexus-core`, `aegis-resource`, `chronos`, `atlas` (no renderer, no legacy modules)
- `renderer-only`: `nexus-core`, `aegis-resource`, `lumen-render` (no sim, no legacy modules)
- `vesperwake-adapter`: Enables legacy `vesper_world` adapter

## See Also

- [AION Architecture & Feature Matrix](aion/AION-ARCHITECTURE-AND-FEATURE-MATRIX.md)
- [AION API Reference](aion/AION-API-REFERENCE.md)
- [AION Benchmarks](aion/AION-BENCHMARKS.md)
- [Migration & Compatibility](aion/AION-MIGRATION-AND-COMPATIBILITY.md)
- [Known Limitations](aion/AION-KNOWN-LIMITATIONS.md)
