# EIDOLITH v0.7.0 — PROMETHEUS: Astra Integration Handoff

> **Audience:** Astra (Vesperwake / Operation Magnum Opus / Operation Eden integration engineer)  
> **Repository:** <https://github.com/ShamelesAbyss/EIDOLITH>  
> **Live Release:** [`v0.7.0`](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.7.0) (`EIDOLITH v0.7.0 — PROMETHEUS — The Architecture of Creation`)  
> **Immutable Release Tag Commit:** `6851ad796e3737eb67159230f6e91e65a071a9bf` (`refs/tags/v0.7.0`)  
> **Generator Version:** `prometheus-0.7.0`  
> **Boundary Statement:** Publishing `EIDOLITH v0.7.0` modifies **nothing** inside `Vesperwake` or `Chimera-Foundry`. All downstream adoption, engine dependency bumps, and runtime activation decisions belong exclusively to Astra / Aliyah in a separate downstream operation.

---

## 1. Release Identity, Immutable Commits & Official Locations

| Item | Value |
| --- | --- |
| **Qualified Engine Version** | `0.7.0` (`EIDOLITH v0.7.0 — PROMETHEUS`) |
| **Prometheus Generator Version** | `prometheus-0.7.0` (`eidolith_prometheus::PROMETHEUS_VERSION`) |
| **Live GitHub Release (Not Draft)** | <https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.7.0> |
| **Immutable Tag Commit (`refs/tags/v0.7.0`)** | `6851ad796e3737eb67159230f6e91e65a071a9bf` |
| **Main Push CI Verification Run** | <https://github.com/ShamelesAbyss/EIDOLITH/actions/runs/52720587658> (`host`: PASS 3m12s · `android`: PASS 1m44s) |
| **PR #13 — Prometheus AION Integration (Merged)** | <https://github.com/ShamelesAbyss/EIDOLITH/pull/13> (head `b0932e4`, merged `6851ad796e3737eb67159230f6e91e65a071a9bf`) |
| **PR #14 — Cosmogenesis Debug Overflow Fix (Merged)** | <https://github.com/ShamelesAbyss/EIDOLITH/pull/14> (commit `dbd50b1`, merged `74c0a9d8221d871addc1aaad34101db91990164c`) |
| **Preserved Original Research Branch** | [`feat/operation-prometheus`](https://github.com/ShamelesAbyss/EIDOLITH/tree/feat/operation-prometheus) (`6bb143878d7964031d664ee8ad0ccf6112171876`, untouched) |
| **Previous Stable Release (Rollback Target)** | [`v0.6.0`](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.6.0) (`2fd856309ec4ab59da8cbd4d62896404790d1c62`) |
| **Android Horizon Lab Metadata** | `versionCode = 10`, `versionName = "0.7.0-prometheus"` (`android/horizon-lab/build.gradle.kts`) |
| **License** | Apache-2.0 (`LICENSE`) |

Supporting documentation inside the repository:
- [docs/release-v0.7.0.md](docs/release-v0.7.0.md)
- [docs/prometheus/BENCHMARKS_V070.md](docs/prometheus/BENCHMARKS_V070.md)
- [docs/prometheus/AION_QUALIFICATION.md](docs/prometheus/AION_QUALIFICATION.md)
- [docs/prometheus/DOWNSTREAM_ADOPTION_GUIDE.md](docs/prometheus/DOWNSTREAM_ADOPTION_GUIDE.md)
- [docs/prometheus/EDEN_HANDOFF.md](docs/prometheus/EDEN_HANDOFF.md)
- [docs/prometheus/RESEARCH_ARCHIVE.md](docs/prometheus/RESEARCH_ARCHIVE.md)
- [docs/prometheus/ARCHITECTURE_AND_SIMULATION_AUDIT.md](docs/prometheus/ARCHITECTURE_AND_SIMULATION_AUDIT.md)
- [docs/aion/AION-API-REFERENCE.md](docs/aion/AION-API-REFERENCE.md) · [docs/aion/AION-MIGRATION-AND-COMPATIBILITY.md](docs/aion/AION-MIGRATION-AND-COMPATIBILITY.md) · [android/README.md](android/README.md)

---

## 2. Official Release Artifacts & Verified SHA-256 Checksums

All 8 assets are published and live at `https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/<file>`, built from exact commit `6851ad796e3737eb67159230f6e91e65a071a9bf` (`rustc 1.100.1 (20ddd0171 2026-11-25)`):

| Asset | Bytes | SHA-256 | Validation Performed |
| --- | ---: | --- | --- |
| [`EIDOLITH-SDK-v0.7.0-Windows-x86_64.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/EIDOLITH-SDK-v0.7.0-Windows-x86_64.zip) | `5,947,455` | `a750f0135cda01f709bcd4b9922eed39c71d7d4b38b572e661e26e3d2d8b2f77` | Standalone extract + MSVC 2022 `/W4 /WX` C11/C++17 ABI pass |
| [`EIDOLITH-SDK-v0.7.0-Linux-x86_64.tar.gz`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/EIDOLITH-SDK-v0.7.0-Linux-x86_64.tar.gz) | `7,874,122` | `5b8da97968e97f1dc3ac5fdb94a8f406cce454a79f11de59a3ee76c7e64c597e` | Ubuntu 24.04 CI run `52720587658` + WSL `gcc`/`g++ -fsanitize=undefined` pass |
| [`EIDOLITH-SDK-v0.7.0-Android-arm64.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/EIDOLITH-SDK-v0.7.0-Android-arm64.zip) | `7,674,087` | `7fccc5d6b0b8dd86d5e3d5ca93164db616adbbb7747b14125d01660e72cf4a3a` | NDK `27.2.12479018` `arm64-v8a`, `HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0` |
| [`EIDOLITH-Engine-v0.7.0-Source.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/EIDOLITH-Engine-v0.7.0-Source.zip) | `2,472,343` | `7f55e5283403154ad16660b03c604c97604096c1097d7837b41a9804f250b270` | Exact tagged source archive |
| [`EIDOLITH-Documentation-v0.7.0.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/EIDOLITH-Documentation-v0.7.0.zip) | `1,405,197` | `52d9bbd0739ce50cc710c4febff251c792612e172724da6cd936be2dda3ebce1` | Docs, galleries, specs, handoff & reports |
| [`EIDOLITH-Benchmark-Results-v0.7.0.zip`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/EIDOLITH-Benchmark-Results-v0.7.0.zip) | `5,824` | `83c32f846d89b7fc17f272b7eb8267d72a8a1a2ee18db1a75b98aa249c1af582` | Raw benchmark logs & JSON digests |
| [`RELEASE-MANIFEST-v0.7.0.json`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/RELEASE-MANIFEST-v0.7.0.json) | `2,310` | `943b8fb57a861a6f697770085e6559ba09ecfbb70855106a73ec0b946e6b720a` | Machine-readable manifest |
| [`SHA256SUMS.txt`](https://github.com/ShamelesAbyss/EIDOLITH/releases/download/v0.7.0/SHA256SUMS.txt) | `715` | `b9704ddfa50cca7fc0bcad53adf5b274fa5ac366442341f1adefb489a40dbf4d` | Canonical checksum ledger |

### Verify Downloaded Artifacts

**Linux / macOS / WSL:**
```sh
sha256sum -c SHA256SUMS.txt
```

**Windows PowerShell:**
```powershell
Get-Content .\SHA256SUMS.txt | ForEach-Object {
    $expected, $name = ($_ -split '\s+', 2)
    $actual = (Get-FileHash ".\$name" -Algorithm SHA256).Hash.ToLower()
    if ($actual -ne $expected) { throw "CHECKSUM MISMATCH: $name" }
    Write-Output "OK  $name"
}
```

---

## 3. Complete Inventory of Newly Implemented Technologies

All new computational artistry code lives inside the **opt-in standalone sibling crate** [`engine/eidolith-prometheus/`](engine/eidolith-prometheus/) (`#![forbid(unsafe_code)]`, `0` external crates, Rust 2021 edition, MSRV `1.70+`):

| Module | Path | Key Capabilities & Public API |
| --- | --- | --- |
| **`math`** | `src/math.rs` | `SeedRng`, `fnv1a_64`, `sha256_bytes`, `sha256_hex`, `Vec2`/`Vec3`/`Quat`/`Mat3`, `GOLDEN_ANGLE`, `smin_poly_blend`/`smax_poly`, tiled 2D/3D noise, `fbm2_tiled`, `ridged_fbm2_tiled`, `domain_warp2_tiled`, `worley2_tiled`, sRGB↔linear & OKLab conversions (`srgb_u8_to_oklab`, `oklab_dist_sq`). |
| **`png`** | `src/png.rs` | Straight-alpha `ImageRgba` (top-left origin), drawing primitives, `crc32`, `adler32`, `encode_rgba_png` (stored DEFLATE, zero deps), and built-in 5×7 bitmap label font for showcase sheets. |
| **`morphos`** | `src/morphos.rs` | `SdfScene` trait, `SdfHit`, exact analytical SDF primitives (`sd_sphere`, `sd_ellipsoid`, `sd_capsule`, `sd_round_cone`, `sd_torus`, `sd_round_box`, `sd_capped_cylinder`), `radial_rib_mod`, `twist_y`, smooth CSG, `raymarch`, `soft_shadow`, `ambient_occlusion`, surface-nets `extract_isosurface` → `TriMesh::to_obj`, and `MorphosGenome::from_aion_hereditas_values`. |
| **`chroma`** | `src/chroma.rs` | 11 seamless procedural PBR materials (`Wood`, `AncientStone`, `Bark`, `Moss`, `EnchantedMetal`, `Crystal`, `Fabric`, `Water`, `FungalTissue`, `Volcanic`, `CorruptedMatter`), deterministic 2D Gray-Scott reaction-diffusion solver, tangent-space normal/height/roughness/emission synthesis, `MaterialId::from_cosmo_matter` & `MaterialAppearance` bridges, and 5-mode resonant acoustic parameters. |
| **`flora`** | `src/flora.rs` | 4 L-system + golden-angle (`137.507764°`) species (`CanopyOak`, `AlpineSpire`, `RiparianWillow`, `AbyssalMycelium`), `FloraEnv::from_eco_patch` coupling moisture/light/nutrients/biomass/dormancy/wind, `generate_tree` → `TreeSpecimen` implementing `SdfScene`. |
| **`anima`** | `src/anima.rs` | Hierarchical `Skeleton`, analytical `solve_two_bone_ik`, iterative `solve_fabrik`, flagship 15-bone *Mycelith* creature (`MycelithSdf`, `MycelithClip::{Idle, Walk, Curious, ForageInteract, DefendSporeBurst}`, 34 frames), `project_socket_px`, world-space foot pinning, and `export_walk_contacts_json`. |
| **`iconograph`** | `src/iconograph.rs` | World-texel-snapped orthographic G-buffer baker (`bake_ortho`, `BakeConfig`, `BakeOutput`), majority-vote supersampling, `PaletteKind::{Forest, Sanctuary}`, OKLab perceptual quantization, material-aware Bayer 4×4 dithering, hue-shifted selective outlines ("sel-out"), orphan-pixel cleanup, `glow_enabled` toggle, and `pack_atlas` (`2 px` extruded gutters, straight alpha, top-left origin + JSON manifest). |
| **`sonora`** | `src/sonora.rs` | 5-mode physical modal impact synth (`synthesize_modal_impact`), `jsfxr`-inspired SFX synth (`synthesize_sfx`), dual-formant vocal tract (`synthesize_mycelith_voice`), `stamp_stereo`, and `synthesize_sanctuary_soundscape` — reusing `eidolith::resonance_acoustics` (`ACOUSTIC_SAMPLE_RATE = 48_000`, `AcousticPath`, `AudioBusId`, `BusMixer`). |
| **`argus`** | `src/argus.rs` | `measure_silhouette_quality`, `measure_temporal_stability`, walk foot-pin drift verification, `run_world_exploration_probe`, and `verify_single_biome_placement` (slope/sea-level/`EcoPatch` placement gate). |
| **`daedalus`** | `src/daedalus.rs` | Human- and agent-readable pure-Rust JSON specs (`ForestSpec`, `CreatureSpec`, `DioramaSpec`) stamped with `prometheus-0.7.0` and SHA-256 input fingerprints. |
| **Tests & Demos** | `tests/`, `examples/` | `tests/prometheus_core.rs` (10 tests) + `demo_a_first_forest`, `demo_b_first_creature`, `demo_c_material_library`, `demo_d_living_diorama`, `demo_e_reconstruction_test`. |

### Additional Capabilities Delivered Beyond the Original Directive

1. **Pure-Rust zero-dependency PNG encoder & 5×7 bitmap font** (`src/png.rs`): Stored DEFLATE + Adler-32 + IEEE CRC-32 so no `image`, `png`, or font crate is required.
2. **Pure-Rust SHA-256** (`src/math.rs`): Enables deterministic spec fingerprinting and clean-room reconstruction verification with zero crypto crates.
3. **Deterministic 2D Gray-Scott reaction-diffusion solver** (`src/chroma.rs`): Drives organic `CorruptedMatter` / biological pattern synthesis directly on CPU.
4. **OKLab perceptual quantization, material-aware Bayer 4×4 dithering, hue-shifted sel-out & glow-off preview toggle** (`src/iconograph.rs`): Delivers deliberate pixel-art clarity and Atelier readability gating without indiscriminate downscaling.
5. **Read-only AION `hereditas` bridge** (`MorphosGenome::from_aion_hereditas_values` in `src/morphos.rs`): Converts bounded integer `u16` trait loci from `eidolith::hereditas` into normalized `[0.0, 1.0]` morphological genomes with zero edits to core `hereditas`.
6. **Deterministic single-biome placement verifier** (`argus::verify_single_biome_placement` in `src/argus.rs`): Enforces elevation, slope, sea-level, and `EcoPatch` suitability rules so plant/creature placement follows real terrain & ecology rather than random recolors.
7. **Atelier-compliant `contacts.json` generator** (`anima::export_walk_contacts_json`): Independently verified against Chimera Foundry's `check_locomotion.py --max-drift 1.5` with **`0.0 px` / `0.0001 px`** measured world-space drift.

---

## 4. Maturity Classification Matrix

| Component / Capability | Classification | Evidence |
| --- | --- | --- |
| Core AION (`NEXUS`, `AEGIS`, `CHRONOS`, `ATLAS`, `ENTROPY`, `GENESIS`, `ORACLE`, `LUMEN II`) | **Production-Ready (Host)** | `249/249` release tests, `AION_MIXED` `3a856a2516301d5c` |
| `NOOSPHERE` (`CORTEX`, `HYPERION`, `HEREDITAS`, `MNEMOSYNE`, `BIOSPHERE II`, `SYNAPSE`) | **Production-Ready (Host)** | 4-consumer parity exact (`3148d31584b53c73` / `97e409ce68ff0b7f`) |
| `LEVIATHAN` 2D, `WorldForge I–VII`, `Cosmogenesis`, `Resonance` | **Production-Ready (Host)** | `overdrive_core` `12/12` debug & release (PR #14 fix) |
| Public C11 / C++17 SDKs (`eidolith-ffi`, Windows & Linux) | **Production-Ready** | MSVC `/W4 /WX` & WSL `-fsanitize=undefined` verified |
| Android `arm64-v8a` 2D `libeidolith_ffi.a` (`vesperwake-adapter` / `horizon-v2`) | **Cross-Compile Verified** | NDK `27.2.12479018`, `HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`, `0x4000` aligned |
| `eidolith-prometheus` library + Demo E reconstruction | **Verified on AION (Host, Offline)** | `10/10` dbg/rel tests, Clippy `-D warnings`, `7/7` bit-exact SHA-256 |
| Atelier `Mycelith` walk contact pins | **Plant-Tested (Host)** | `check_locomotion.py --max-drift 1.5`: `0.0 px` / `0.0001 px` |
| Demos A–D renders, `.obj` meshes, 48 kHz WAVs & diorama | **Demo-Only (Offline Host)** | Visual gallery in `docs/prometheus/assets/` |
| `ContentPackV1` runtime atlas importer & interactive GUI editor | **Experimental / Not Yet Built** | Future follow-up; offline export works today |
| Runtime SDF raymarching / Gray-Scott RD on mobile | **Experimental / Not Recommended** | Keep offline until mobile profiling exists |
| `UNIVERSALIS` 3D (`eidolith-cosmogenesis-3d`) | **Prototype Only** | Excluded from default 2D Android runtime & SDK |
| Physical Pixel 10 Pro Fold (GrapheneOS) FPS / RAM / thermals | **`UNMEASURED`** | No physical device attached during `v0.7.0` qualification |
| Android Horizon Lab QA APK signing (`versionCode = 10`) | **`BLOCKED_EXTERNAL`** | Owner-controlled keystore password not configured on build host |

---

## 5. Dependencies, Toolchains & Feature Flags

### External Dependencies
- **`eidolith`, `eidolith-horizon`, `eidolith-prometheus`:** **0 external Rust crates**, `#![forbid(unsafe_code)]`, Rust 2021 edition, MSRV `1.70+` (verified on `rustc 1.100.1`).
- **Assets & audio:** `0` third-party models/textures; `100%` original procedural audio.

### Feature Flags

**`engine/eidolith/Cargo.toml`:**
- `default = ["full-simulation"]`
- Granular: `nexus-core`, `aegis-resource`, `oracle-diagnostics`, `chronos`, `atlas`, `lumen-render`, `entropy`, `genesis-alife`
- Profiles:
  - `minimal-headless` (`nexus-core`, `aegis-resource`, `chronos`, `atlas`) — zero render/Prometheus deps (`14.05 MiB` MSVC `.lib`)
  - `renderer-only` (`nexus-core`, `aegis-resource`, `lumen-render`) — zero sim/Prometheus deps (`12.88 MiB` MSVC `.lib`)
  - `full-simulation` (all core + `legacy-subsystems`)
  - `legacy-subsystems`
  - `vesperwake-adapter` (enables `legacy-subsystems` + legacy JNI bridge exports)

**`engine/eidolith-ffi/Cargo.toml`:**
- `default = ["full-simulation"]`
- `minimal-headless`, `renderer-only`, `full-simulation`, `legacy-subsystems`, `vesperwake-adapter`, `horizon-v2` (adds `eidolith-horizon`), `cosmogenesis-v4` (adds `eidolith-horizon`).
- Note: `eidolith-prometheus` is **never** a dependency of `eidolith`, `eidolith-horizon`, or `eidolith-ffi`.

### Host & Android Toolchains
- **Rust:** `1.70+` (verified `1.100.1`)
- **Android:** JDK `21`, Gradle `8.11.1`, Android SDK Platform `35`, Build Tools `35.0.0`, NDK `27.2.12479018`, CMake `3.22.1`
- **Windows MSVC linking note (CRITICAL):** When linking `eidolith_ffi.lib` compiled with Rust `1.100+`, add **`synchronization.lib`** alongside `ws2_32.lib userenv.lib bcrypt.lib ntdll.lib advapi32.lib` to resolve Windows futex symbols (`WaitOnAddress` / `WakeByAddressSingle` / `WakeByAddressAll`).

---

## 6. Integration Instructions (Rust, C11, C++17, Kotlin, JNI & Vulkan)

### 6.1 Rust (Opt-In Offline / Tooling Crate)

Keep `eidolith-prometheus` off by default so runtime mobile builds never compile or link it:

```toml
[features]
default = []
prometheus-tools = ["dep:eidolith-prometheus"]

[dependencies]
eidolith = { git = "https://github.com/ShamelesAbyss/EIDOLITH.git", tag = "v0.7.0" }
eidolith-prometheus = { git = "https://github.com/ShamelesAbyss/EIDOLITH.git", tag = "v0.7.0", optional = true }
```

Minimal executable example (couples AION `EcoPatch` + `hereditas` loci → `FLORA` → `ICONOGRAPH` straight-alpha PNG):

```rust
use eidolith::worldforge::overdrive::EcoPatch;
use eidolith_prometheus::flora::{generate_tree, FloraEnv, TreeSpecies};
use eidolith_prometheus::iconograph::{bake_ortho, BakeConfig, PaletteKind};
use eidolith_prometheus::math::Vec3;
use eidolith_prometheus::morphos::MorphosGenome;

pub fn bake_biome_specimen(seed: u64, out_png: &std::path::Path) -> std::io::Result<()> {
    // 1. Optional read-only bridge from AION hereditas bounded integer traits
    let _genome = MorphosGenome::from_aion_hereditas_values("abyssal_mycelium", seed, &[620, 810, 440], 1000);

    // 2. Drive botanical silhouette directly from real EIDOLITH EcoPatch state
    let patch = EcoPatch {
        patch_id: 1,
        moisture: 860,
        light: 780,
        nutrients: 820,
        canopy: 600,
        biomass: 880,
        dormant: false,
        last_tick: 10,
    };
    let env = FloraEnv::from_eco_patch(&patch, 0.85, Vec3::new(0.05, 0.0, 0.0), Vec3::Y);
    let tree = generate_tree(TreeSpecies::AbyssalMycelium, seed, env);

    // 3. Bake orthographic straight-alpha pixel-art sprite (toggle glow_enabled = false for readability check)
    let out = bake_ortho(&tree, &BakeConfig {
        width: 64,
        height: 64,
        supersample: 2,
        eye: Vec3::new(1.8, 2.5, 6.4),
        target: Vec3::new(0.0, 1.75, 0.0),
        world_width: 4.5,
        world_height: 4.5,
        palette: PaletteKind::Sanctuary,
        glow_enabled: true,
        ..BakeConfig::default()
    });
    out.sprite.write_png(out_png)
}
```

### 6.2 C11 & C++17 (`engine/eidolith-ffi/include/`)

All 12 public headers ship unchanged inside the Windows, Linux, and Android SDK archives:
- `eidolith_aion_v1.h`, `eidolith_aion.hpp`
- `eidolith_noosphere_v1.h`, `eidolith_noosphere.hpp`
- `eidolith_cosmogenesis_v4.h`, `eidolith_cosmogenesis.hpp`
- `eidolith_leviathan_v1.h`, `eidolith_horizon_v2.h`
- `eidolith_engine_v2.h`, `eidolith_runtime_v2.h`, `eidolith_worldforge_v1.h`, `eidolith_frame_v1.h`

```c
#include "eidolith_aion_v1.h"

int main(void) {
    EidolithAionConfigV1 cfg = {0};
    cfg.abi_version = EIDOLITH_AION_ABI_VERSION;
    cfg.struct_size = (uint32_t)sizeof(cfg);
    cfg.world_seed = 20261226ULL;
    cfg.world_width = 64;
    cfg.world_height = 64;
    cfg.requested_capabilities = eidolith_aion_compiled_capabilities_v1();
    cfg.mode_flags = EIDOLITH_AION_MODE_ALLOW_AGGREGATION | EIDOLITH_AION_MODE_DIAGNOSTICS_ENABLED;
    cfg.worker_count = 1;
    cfg.aegis_profile = 1; /* Balanced */
    cfg.max_memory_bytes = 64ULL * 1024ULL * 1024ULL;
    cfg.max_agents = 32;
    cfg.max_resident_regions = 16;
    cfg.tick_hz = 60;

    EidolithAionHandle* h = eidolith_aion_create_v1(&cfg);
    if (!h) return 1;
    int rc = eidolith_aion_step_v1(h);
    eidolith_aion_shutdown_v1(h);
    eidolith_aion_destroy_v1(h);
    return rc == EIDOLITH_AION_OK ? 0 : 2;
}
```

**Windows MSVC 2022 (`/W4 /WX`):**
```bat
cl /nologo /std:c11 /W4 /WX /Iinclude app.c lib\eidolith_ffi.lib ^
   ws2_32.lib userenv.lib bcrypt.lib ntdll.lib advapi32.lib synchronization.lib
```

**Linux (`gcc` / `g++` with UBSan):**
```sh
gcc -std=c11 -Wall -Wextra -Werror -fsanitize=undefined -Iinclude app.c lib/libeidolith_ffi.a -ldl -lpthread -lm -o app
```

### 6.3 Kotlin & JNI (Android ARM64)

Build the isolated 2D static library (selects `vesperwake-adapter` for legacy JNI compatibility exports; **excludes** 3D and Prometheus):

```sh
bash android/tools/build-rust-ffi.sh arm64-v8a
gradle -p android --no-daemon :sample:assembleDebug
```

Key Kotlin entry points verified in `main`:
- **`com.shamelessabyss.eidolith.EidolithNativeRuntime`** (`android/sample/src/main/kotlin/com/shamelessabyss/eidolith/EidolithNativeRuntime.kt`):
  - `uploadTerrainAtlas(width, height, rgba)`
  - `uploadSurveyorAtlas(width, height, rgba)`
  - `uploadSceneAtlas(rgba)` (expects `512 * 512 * 4` bytes)
  - `uploadUiAtlas(width, height, rgba)` / `uploadNativeFontAtlas()`
  - `start(seed, worldPreset, displayHz, sampleRateHz)`
  - `attachSurface(surface, width, height)` / `resizeSurface(width, height)` / `detachSurface()`
  - `renderVulkanFrame(cols, rows, terrainIds, lightLevels, ...)`
- **`com.shamelessabyss.eidolith.horizonlab.HorizonLabNative`** (`android/horizon-lab/src/main/kotlin/com/shamelessabyss/eidolith/horizonlab/HorizonLabNative.kt`):
  - `openWorld(...)`, `applyEdit(...)`, `applyEditBatch(...)`, `sampleTile(...)`, `checkpoint(...)`
  - `cosmoOpenSession(...)`, `cosmoEditTile(...)`, `cosmoSaveEhs2(...)`, `cosmoLoadEhs2(...)`, `renderCosmoVulkanFrame(...)`
  - `cosmoInspectSummary(...)`, `cosmoExplainCell(...)`

### 6.4 Vulkan / LUMEN 2D Pipeline Contract

- **Descriptor bindings `0–3`:** Binding `0` = terrain atlas, `1` = actor sprites, `2` = procedural UI glyphs, `3` = optional scenery.
- **Retained terrain atlas contract:** 16 columns, `28 px` per cell with `2 px` padding, 240 tile IDs, compact per-cell light byte (see `android/README.md`).
- **Quad layout:** `EidolithAionQuadV1` is an exact 68-byte struct matching `native/lumen/shaders/lumen_quad.vert`.
- **SPIR-V regeneration (only if editing GLSL under `native/lumen/`):** `glslc -O --target-env=vulkan1.1`.
- **16 KiB ELF page alignment:** Link shared `.so` libraries with `-Wl,-z,max-page-size=16384` (`0x4000`).
- **Android symbol isolation check (must print `0` for both):**
  ```sh
  llvm-nm libeidolith_ffi.a | grep -cE 'cosmogenesis_3d|universalis' || true
  llvm-nm libeidolith_ffi.a | grep -c 'eidolith_prometheus' || true
  ```

---

## 7. Existing ABI, Save-Codec & Backward-Compatibility Contract

- **Zero breaking changes** from `v0.6.0 — AION` across all 12 C/C++ headers.
- **All 14 binary codecs preserved byte-for-byte:** `CHR1`, `ATLS`, `ENT1`, `GNS2`, `AICK`, `MNM1`, `BRN1`, `BSP2`, `EK2D`, `EK2V2`, `ELT1`, `EHS1`, `EHS2`, `ECDS`.
- **Verified deterministic hashes:**
  - `AION_MIXED` (500 ticks, `1/2/4/8` workers): **`3a856a2516301d5c`** (exact match with `v0.6.0`)
  - `NOOSPHERE` `CONSUMER_1_DEMIURGE`: **`3148d31584b53c73`** (`water_conserved=500`, exact match with `v0.5.0`/`v0.6.0`)
  - `NOOSPHERE` `CONSUMER_4_TACTICAL`: **`97e409ce68ff0b7f`** (`fallback_action=2`, exact match with `v0.5.0`/`v0.6.0`)
  - `CONSUMER_2_NOEMA`: `mean_trait=0.491 lineages=112 max_gen=8`
  - `CONSUMER_3_VESPERWAKE`: `side_view_water=1000 elt1_bytes=4132`

---

## 8. Corrected Engine Defects

### Cosmogenesis Debug Multiplication Overflow (PR #14 — Merged `74c0a9d8221d871addc1aaad34101db91990164c`)
- **Location:** `engine/eidolith/src/worldforge/cosmogenesis/pipeline.rs:589`
- **Root Cause:** `u64::from(spec.id) * 0x9E37_79B9_7F4A_7C15` panicked in debug builds (`attempt to multiply with overflow`), whereas release builds wrapped silently.
- **Fix:** Replaced with explicit `u64::from(spec.id).wrapping_mul(0x9E37_79B9_7F4A_7C15)`.
- **Codebase Audit:** Full scan of `engine/eidolith/src/` confirmed this was the **sole** non-wrapping 64-bit hash multiply in core `eidolith`.
- **Compatibility:** Release-mode world generation digests and deterministic seeds remain **100% bit-identical**; no global overflow suppression was used.
- **Regression Coverage:** Added `pass_inspector_debug_release_parity_and_boundary_seeds` in `engine/eidolith/tests/overdrive_core.rs` (`12/12` pass in both debug and `--release`).

---

## 9. Offline Procedural Generation Instructions (Immediate Use Without Runtime Upgrade)

Astra can use **all** of Prometheus **right now** as an offline build-time asset foundry **without** upgrading Vesperwake's runtime `eidolith` dependency or adding a single byte to mobile APKs:

```sh
# Demo A — 4 tree families, EcoPatch growth/drought adaptation, 5-stage bake + surface-nets .obj
cargo run --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release --example demo_a_first_forest -- out/demo_a

# Demo B — Mycelith 15-bone rig, 34-frame 480x300 atlas, glow-off previews, manifest & contacts.json
cargo run --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release --example demo_b_first_creature -- out/demo_b

# Demo C — 11 seamless procedural PBR tiles (72x72) + 11 modal impact 48 kHz WAVs
cargo run --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release --example demo_c_material_library -- out/demo_c

# Demo D — Bioluminescent Fungal Sanctuary diorama (320x180 native / 960x540 display + 6 s stereo WAV)
cargo run --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release --example demo_d_living_diorama -- out/demo_d
```

Exported assets are portable static files:
- Straight-alpha RGBA8 PNG atlases (`2 px` extruded gutters, top-left origin)
- JSON manifests with `rect`, `pivot_px`, `duration_ms`, `facing`, and logical anchors (`docs/prometheus/evidence/demo_b_mycelith_manifest.json`)
- Glow-off readability frames (`BakeConfig::glow_enabled = false`)
- Atelier-compliant `contacts.json` (`docs/prometheus/evidence/demo_b_mycelith_contacts.json`)
- Surface-nets `.obj` geometry reference meshes
- 48 kHz 16-bit stereo PCM `.wav` cues (100% original procedural math)

---

## 10. Runtime Module Activation & Exclusion Rules

- **Default (Excluded):** Do not add `eidolith-prometheus` to runtime `Cargo.toml` dependencies. Result: **0 extra bytes**, **0 extra symbols**, **0 initialization cost**, **0 allocations**, **0 background threads**.
- **Optional Tooling Activation:** Depend on `eidolith-prometheus` only in a host tool crate or behind an off-by-default feature flag (e.g., `prometheus-tools = ["dep:eidolith-prometheus"]`).
- **Consumer Asset Toggle:** Gate loading any baked Prometheus biome pack behind one off-by-default consumer flag (e.g., `prometheus_biome_pack = false`). Turning it off restores the previous atlas with zero save-format or runtime changes.

---

## 11. Mathematical Asset Reconstruction Workflows

Run **Demo E** to prove bit-exact clean-room reconstruction from source definitions in two isolated temporary directories:

```sh
cargo run --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release --example demo_e_reconstruction_test -- out/evidence
```

Verified `prometheus-0.7.0` results (`7/7` bit-exact SHA-256 matches, `789,623 B`, `1,228.67 ms`, `argus_world_probe_pass=true`, `argus_walk_pin_drift_px=0.000000`):

| Artifact | Bytes | Run A (ms) | Verified SHA-256 |
| --- | ---: | ---: | --- |
| `abyssal_tree.png` | `16,516` | `664.77` | `f3d5c00f1e5947f45c2bfe26f21604f5aa5862b38e6c840e6a89332fa7b16488` |
| `abyssal_tree.obj` | `189,736` | `35.02` | `45065b4df06526a00a62da5df9f4b3056447d8afd4a4b95b65473efcc8d731b1` |
| `mycelith_walk_02.png` | `12,668` | `363.75` | `08a3fb1431a0ba59eae25f78c15aa39b7dc659d2dded8ae3e8a5389147aecd88` |
| `mycelith_contacts.json` | `1,527` | `0.05` | `64f027a355957376ab4bc21fb531b11381cb6b678afdbb8fdc7f0157f7b8be7d` |
| `chroma_corrupted_64.rgb` | `12,288` | `25.37` | `d727aab23132a485da6c50cc995c57979aa4e28dbab3d9c723f7268894d730f4` |
| `crystal_impact.wav` | `172,844` | `36.15` | `97205f69c3ddd4b69a681c378dcd590727c46eecf7f6628c38de8b73061da789` |
| `sanctuary_2s.wav` | `384,044` | `103.56` | `72accda731d6ba117fe77278d61e4203528457902ef49d95cb58e21286e95c13` |

Canonical `DAEDALUS` specs live in `docs/prometheus/evidence/` (`demo_a_spec.json`, `demo_b_spec.json`, `demo_d_spec.json`, `reconstruction_report.json`).

---

## 12. 3D-to-2D Baking Instructions (`ICONOGRAPH`)

1. Implement `eidolith_prometheus::morphos::SdfScene` for your procedural prop, flora, or articulated creature.
2. Configure `BakeConfig`:
   - `width` / `height`: target pixel-art cell (e.g., `56×56` for *Mycelith*, `64×64` for trees)
   - `supersample`: `2` (2×2 = 4 rays/pixel majority vote) for production bakes; `1` for fast previews
   - `world_width` / `world_height`: orthographic world bounds snapped to whole texels
   - `palette`: `PaletteKind::Forest` or `PaletteKind::Sanctuary`
   - `enable_dither`: material-aware Bayer 4×4 ordered dithering
   - `enable_selout`: hue-shifted selective outline generation
   - `enable_orphan_cleanup`: removes isolated 1-pixel specks (`orphans=0` measured on *Mycelith*)
   - `glow_enabled`: bake once with `true` (production) and once with `false` (Atelier readability check)
3. Call `pack_atlas(&frames, columns, 2)` to emit a **straight-alpha RGBA8 PNG** with **`2 px` edge-extruded gutters** and top-left origin JSON manifest.

---

## 13. Skeleton, Animation, Material & Ecology Interfaces

### `ANIMA` (Skeletons, Sockets & Contact Pinning)
- Solvers: `solve_two_bone_ik(root, target, pole, l1, l2)` and `solve_fabrik(&mut joints, target, iterations)`.
- Flagship creature *Mycelith*: **15 bones**, **5 clips** (`Idle`, `Walk`, `Curious`, `ForageInteract`, `DefendSporeBurst`), **34 frames**, `480×300` atlas, `pivot_px = [28.00, 49.00]`, scale `56.0 / 1.95 px/m`.
- Logical sockets exported per frame: `cap_light`, `head_socket`, `hand_l`, `hand_r`, `foot_l`, `foot_r`.
- **CRITICAL locomotion integration rule:** Resample animation phase from gameplay horizontal velocity — **do not** double-apply authored root displacement on top of game physics.

### `CHROMA` & `SONORA` (Materials ↔ Acoustics)
- `MaterialId::from_cosmo_matter(m)` maps EIDOLITH `CosmoMatter` to the 11 procedural PBR materials; each emits albedo, normal, height, roughness, emission, `MaterialAppearance` hints, and 5-mode resonant frequencies/decays.
- `SONORA` directly reuses `eidolith::resonance_acoustics` (`ACOUSTIC_SAMPLE_RATE = 48_000`, `AcousticPath`, `AudioBusId`, `BusMixer`, `synthesize_ambience_bed`, `write_pcm16_wav`).

### `FLORA` & `ARGUS` (Ecology-Driven Placement)
- `FloraEnv::from_eco_patch(&patch, age, wind, sun_dir)` translates real `EcoPatch` state into growth, canopy vitality, drought dormancy, and wind lean.
- `verify_single_biome_placement(seed)` queries `WorldPlan::surface_y` and `sea_y`, skipping steep (`slope > 4`) or submerged sites so flora and creatures occupy ecologically valid, distinct positions.

---

## 14. Performance Measurements & Resource Requirements

Measured on **Windows 11 `x86_64`, Intel Core i9-14900HX, 32 GiB RAM, RTX 4070 Laptop GPU (8 GiB VRAM), `rustc 1.100.1 --release`** (full tables in [docs/prometheus/BENCHMARKS_V070.md](docs/prometheus/BENCHMARKS_V070.md)):

### Library Size Comparison (`v0.6.0` vs `v0.7.0`, MSVC Release)

| Profile | `v0.6.0 — AION` | `v0.7.0 — PROMETHEUS` | Exact Bytes (`v0.7.0`) |
| --- | ---: | ---: | ---: |
| `renderer-only` | `12.88 MiB` | **`12.88 MiB`** | `13,505,266` |
| `minimal-headless` | `14.05 MiB` | **`14.05 MiB`** | `14,735,858` |
| `full-simulation,horizon-v2,cosmogenesis-v4` | `19.45 MiB` | **`19.42 MiB`** | `20,366,840` |

### `AION_MIXED` (500 ticks, `--release`, exact hash `3a856a2516301d5c`)
- `1w`: **`8,516.1 tps`**, `p50=105 µs`, `p95=194 µs`, `p99=259 µs`, `tracked_bytes=35,940 B`
- `2w`: `3,723.8 tps` (`p50=259 µs`) · `4w`: `3,172.5 tps` (`p50=278 µs`) · `8w`: `2,996.8 tps` (`p50=265 µs`)
- `ORACLE_OVERHEAD_STRIDE16`: **`+2.79%`**, `parity=PASS`

### Demo E Host Generation Budget
- All 7 artifacts (`789,623 B`): **`1,228.67 ms`** total single-threaded on host CPU.
- **Physical Pixel 10 Pro Fold (GrapheneOS, 16 GiB RAM):** **`UNMEASURED`** on `v0.7.0`. Keep `eidolith-prometheus` offline until physical device profiling is executed.

---

## 15. Recommended Integration Sequence & Operation Eden Blueprint

1. **Phase 0 — Verify Release Integrity (Offline):** Download `v0.7.0` artifacts and verify `SHA256SUMS.txt`.
2. **Phase 1 — Single-Biome *Bioluminescent Fungal Clearing* (Offline Assets Only):** Start with one biome combining `AbyssalMycelium` silhouettes (plus optional `CanopyOak`/`RiparianWillow` edge trees) and a small group of *Mycelith* creatures placed strictly via `WorldPlan::surface_y`, `sea_y`, slope, and `EcoPatch` suitability — **not** random recolors.
3. **Phase 2 — Readability & Locomotion Gates:** Inspect glow-off frames (`glow_enabled = false`) at target mobile display scale and pass Atelier `check_locomotion.py --max-drift 1.5` (`0.0 px` / `0.0001 px` baseline).
4. **Phase 3 — Optional `SONORA` Modal Audio Cues:** Import selected 48 kHz 16-bit stereo PCM `.wav` cues behind the existing 6-bus `BusMixer`.
5. **Phase 4 — Runtime `eidolith` / `libeidolith_ffi.a` Upgrade (When Ready):** Bump to `v0.7.0` to gain the PR #14 Cosmogenesis debug overflow fix while keeping all `v0.6.0` ABIs/saves untouched and Android 2D free of 3D/Prometheus symbols.
6. **Phase 5 — Physical Device Profiling:** Measure real frame times, RAM, battery, and thermals on Pixel 10 Pro Fold before adopting any runtime procedural generation on consumer phones.

---

## 16. Known Limitations, Unresolved Issues & Licensing Firewall

- **Physical Pixel 10 Pro Fold (GrapheneOS):** **`UNMEASURED`** on `v0.7.0` (no physical device attached).
- **Android Horizon Lab APK signing (`versionCode = 10`):** **`BLOCKED_EXTERNAL`** (owner-controlled keystore password not configured on build host).
- **Consumer Atlas Importer:** `ContentPackV1` runtime atlas importer for baked Prometheus manifests is not yet built.
- **Interactive GUI Editor (`DAEDALUS`):** Current release provides pure-Rust JSON specs and headless CLI examples, not a GUI editor.
- **Licensing Firewall (14 External References in [RESEARCH_ARCHIVE.md](docs/prometheus/RESEARCH_ARCHIVE.md)):**
  - `ahujasid/mcp-for-blender` (`GPL-3.0`) and `espeak-ng` (`GPL-3.0`) are **strictly excluded**.
  - `Tencent-Hunyuan/HY-Motion-1.0` (custom non-OSI license excluding EU/UK/South Korea) is **strictly rejected**.
  - Everything in `eidolith-prometheus` is 100% original Apache-2.0 safe Rust with zero external crates, zero third-party models/artwork, and 100% original procedural audio.

---

## 17. Complete Executable Validation Procedures

```sh
# 1. Core AION / WorldForge / Cosmogenesis overflow fix (debug & release)
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --test overdrive_core
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --test overdrive_core

# 2. Lightweight isolation profiles
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --no-default-features --features minimal-headless --test aion_nexus
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --no-default-features --features renderer-only --test aion_nexus
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --features vesperwake-adapter --test worldforge

# 3. Horizon, FFI & Clippy
cargo test --manifest-path engine/eidolith-horizon/Cargo.toml --locked --offline --release
cargo test --manifest-path engine/eidolith-ffi/Cargo.toml --locked --offline --release --features horizon-v2,cosmogenesis-v4
cargo clippy --manifest-path engine/eidolith-ffi/Cargo.toml --locked --offline --all-targets --all-features -- -D warnings

# 4. Prometheus Clippy, tests & Demo E clean-room reconstruction
cargo clippy --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --all-targets -- -D warnings
cargo test --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline
cargo test --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release
cargo run --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release --example demo_e_reconstruction_test

# 5. Native C++ UBSan host checks
cmake -S native -B build/native -DEIDOLITH_NATIVE_UBSAN=ON
cmake --build build/native
ctest --test-dir build/native --output-on-failure

# 6. Android ARM64 2D-only build
bash android/tools/build-rust-ffi.sh arm64-v8a

# 7. Atelier locomotion drift gate (run from Chimera Foundry checkout, read-only)
python tools/check_locomotion.py --contacts <path-to>/demo_b_mycelith_contacts.json --max-drift 1.5
```

---

## 18. Migration & Rollback Instructions

- **Upgrading `v0.6.0` → `v0.7.0`:**
  1. Point git/SDK references to immutable tag `v0.7.0` (`6851ad796e3737eb67159230f6e91e65a071a9bf`).
  2. On Windows MSVC, ensure `synchronization.lib` is in the linker library list for Rust `1.100+` `eidolith_ffi.lib`.
  3. Rebuild; zero code changes are required for existing `v0.6.0` / `v0.5.0` / `v0.4.0` callers.
- **Disabling Prometheus:** Remove `eidolith-prometheus` from `Cargo.toml` (or disable the optional feature) and keep consumer biome-pack flags `false`.
- **Rolling Back to `v0.6.0 — AION`:** Pin git/SDK dependency back to immutable tag `v0.6.0` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`). All `v0.6.0` save formats and C/C++ ABIs remain 100% compatible.
