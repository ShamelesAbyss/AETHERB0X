# EIDOLITH v0.7.0 — PROMETHEUS Release Notes

## The Architecture of Creation — Opt-In Computational Artistry & Core Stability

**`EIDOLITH v0.7.0 — PROMETHEUS`** advances EIDOLITH from `v0.6.0 — AION` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`) by integrating **Operation Prometheus** as an opt-in, zero-dependency, pure safe Rust (`#![forbid(unsafe_code)]`) sibling crate ([`engine/eidolith-prometheus`](../engine/eidolith-prometheus/)) and resolving the Cosmogenesis `PassInspector::inspect_rect` debug multiplication overflow (PR #14, `74c0a9d`).

**Core stability guarantee:** Every `v0.6.0` (AION), `v0.5.0` (NOOSPHERE), `v0.4.0` (LEVIATHAN), `v0.3.0` (INFINITUM), and `v0.2.0` (CONVERGENCE) API, save codec, public C/C++ ABI, and Android 2D-only build constraint (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`, `16 KiB` aligned) is preserved unchanged. Downstream applications that do not opt into `eidolith-prometheus` experience **zero dependency, binary-size, initialization, or runtime impact**.

---

## What's New in `v0.7.0`

### 1. Opt-In Standalone Crate: `eidolith-prometheus` (`prometheus-0.7.0`)
- **`MORPHOS` (`src/morphos.rs`)** — Deterministic 3D SDF scene graph (`RoundedCone`, `Capsule`, `Ellipsoid`, `Torus`, `RoundBox`, `RadialRibs`, smooth CSG), raymarcher, soft shadows, AO, surface-nets `.obj` mesh extractor, and `MorphosGenome::from_aion_hereditas_values` read-only bridge to AION `eidolith::hereditas`.
- **`CHROMA` (`src/chroma.rs`)** — 11 seamless procedural PBR materials (`Wood`, `AncientStone`, `Bark`, `Moss`, `EnchantedMetal`, `Crystal`, `Fabric`, `Water`, `FungalTissue`, `Volcanic`, `CorruptedMatter`), deterministic 2D Gray-Scott reaction-diffusion solver, tangent-space normal/height/roughness/emission synthesis, `CosmoMatter`/`MaterialAppearance` bridges, and 5-mode resonant acoustic properties.
- **`FLORA` (`src/flora.rs`)** — 4 parametric L-system + golden-angle phyllotaxis (`137.507764°`) species (`CanopyOak`, `AlpineSpire`, `RiparianWillow`, `AbyssalMycelium`) coupled directly to `EcoPatch` moisture/light/nutrients/dormancy/wind.
- **`ANIMA` (`src/anima.rs`)** — Hierarchical skeletons, analytical 2-bone IK, FABRIK chain solver, world-space foot pinning, flagship creature *Mycelith* (15-bone rig, 5 clips, 34 frames), socket anchors, and Atelier-compliant `contacts.json` export.
- **`ICONOGRAPH` (`src/iconograph.rs`)** — Orthographic 3D G-buffer renderer with majority-vote supersampling, OKLab perceptual palette quantization, material-aware Bayer 4×4 dithering, hue-shifted selective outlines ("sel-out"), orphan-pixel cleanup, glow-off toggle, and `2 px` extruded-gutter straight-alpha atlas packing.
- **`SONORA` (`src/sonora.rs`)** — 5-mode physical modal impact synthesis, `jsfxr`-inspired SFX synth, dual-formant vocal tract synthesizer, and adaptive sanctuary soundscape reusing `eidolith::resonance_acoustics` (100% original procedural audio).
- **`ARGUS` (`src/argus.rs`)** — Silhouette/orphan QA, temporal stability score, walk contact pin drift check, `WorldPlan` exploration probe, and `verify_single_biome_placement`.
- **`DAEDALUS` (`src/daedalus.rs`) & `png` (`src/png.rs`)** — Pure-Rust human/agent-readable JSON asset specs with SHA-256 fingerprints, deterministic RGBA8 PNG encoder (stored DEFLATE + Adler-32 + CRC-32), and built-in 5×7 bitmap label font.

### 2. Core Maintenance Fix — Cosmogenesis Debug Overflow (PR #14, `74c0a9d`)
- **`engine/eidolith/src/worldforge/cosmogenesis/pipeline.rs:589`:** Replaced `u64::from(spec.id) * 0x9E37_79B9_7F4A_7C15` with explicit `.wrapping_mul(...)`, eliminating the debug-mode `attempt to multiply with overflow` panic while preserving bit-exact release-mode pass digests.
- Full scan of `engine/eidolith/src/` confirmed this was the sole non-wrapping 64-bit hash multiply in core `eidolith`.
- Added regression test `pass_inspector_debug_release_parity_and_boundary_seeds` in `engine/eidolith/tests/overdrive_core.rs` (`12/12` pass in both debug and `--release`).

### 3. Five Flagship Reproducible Demonstrations & CI Qualification
- **Demo A (`demo_a_first_forest`)** — 4 procedural species, `EcoPatch` growth/drought adaptation, 5-stage pipeline breakdown, surface-nets `.obj` mesh (`obj_verts=2,088`, `obj_tris=4,198`).
- **Demo B (`demo_b_first_creature`)** — *Mycelith* 15-bone rig, glow-off vs final comparison, `before_after_iconograph.png`, 34-frame `480×300` atlas, Atelier `contacts.json` (`0.0 px` / `0.0001 px` drift).
- **Demo C (`demo_c_material_library`)** — 11 seamless PBR tile sets + 11 individual 48 kHz modal impact WAVs.
- **Demo D (`demo_d_living_diorama`)** — *Bioluminescent Fungal Sanctuary* (`320×180` native / `960×540` display + `6,000 ms` 48 kHz stereo soundscape).
- **Demo E (`demo_e_reconstruction_test`)** — Clean-room double reconstruction in portable temp dirs (**`7/7` bit-exact SHA-256**, `789,623 B`, `1,228.67 ms`).
- **GitHub Actions (`.github/workflows/verify.yml`):** Added `eidolith-prometheus` Clippy (`-D warnings`), tests, and Demo E reconstruction checks to the `host` job; `android` CI remains 100% isolated from Prometheus and 3D symbols.

---

## Verified Benchmarks & Backward Compatibility (`v0.6.0` → `v0.7.0`)

See full comparison tables in [docs/prometheus/BENCHMARKS_V070.md](prometheus/BENCHMARKS_V070.md).

| Metric | `v0.6.0 — AION` | `v0.7.0 — PROMETHEUS` | Delta |
| --- | ---: | ---: | --- |
| MSVC `renderer-only` `.lib` | `12.88 MiB` | **`12.88 MiB`** (`13,505,266 B`) | **No growth** |
| MSVC `minimal-headless` `.lib` | `14.05 MiB` | **`14.05 MiB`** (`14,735,858 B`) | **No growth** |
| MSVC `full+horizon+cosmo` `.lib` | `19.45 MiB` | **`19.42 MiB`** (`20,366,840 B`) | **No growth** |
| `AION_MIXED` `1w` throughput / hash | `8,194.6 tps` / `3a856a2516301d5c` | **`8,516.1 tps`** / **`3a856a2516301d5c`** | **Exact parity (`1/2/4/8w`)** |
| `NOOSPHERE` consumer hashes | `3148d31584b53c73` / `97e409ce68ff0b7f` | **`3148d31584b53c73`** / **`97e409ce68ff0b7f`** | **Exact parity** |
| `overdrive_core` debug tests | 10/11 (panic `pipeline.rs:589`) | **12/12 PASS** | **Fixed** |
| `eidolith-prometheus` tests (dbg / rel) | — | **10/10** (`0.58 s`) / **10/10** (`0.08 s`) | New |
| Atelier `check_locomotion.py` (`<= 1.5 px`) | — | **`0.0 px` / `0.0001 px` PASS** | New |
| Android `arm64-v8a` `libeidolith_ffi.a` | `HAS_3D_SYMBOLS=0` | **`HAS_3D_SYMBOLS=0`**, **`HAS_PROMETHEUS_SYMBOLS=0`** | Isolated |

---

## Supported Platforms & Release Artifacts

| Package | Target / Toolchain | Status |
| --- | --- | --- |
| `EIDOLITH-SDK-v0.7.0-Windows-x86_64.zip` | MSVC 2022 (`full-simulation,horizon-v2,cosmogenesis-v4`) | Verified `/W4 /WX` |
| `EIDOLITH-SDK-v0.7.0-Linux-x86_64.tar.gz` | Ubuntu 24.04 CI (`-fsanitize=undefined`) | Verified in CI & WSL |
| `EIDOLITH-SDK-v0.7.0-Android-arm64.zip` | NDK `27.2.12479018` (`arm64-v8a`, `HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`) | Cross-compile verified |
| `EIDOLITH-Engine-v0.7.0-Source.zip` | Exact tagged source tree | Archive verified |
| `EIDOLITH-Documentation-v0.7.0.zip` | Full docs, galleries, adoption & handoff guides | Archive verified |
| `EIDOLITH-Benchmark-Results-v0.7.0.zip` | Measured logs, JSON digests, comparison report | Archive verified |
| `RELEASE-MANIFEST-v0.7.0.json` & `SHA256SUMS.txt` | Machine-readable commit, toolchain, sizes & SHA-256 digests | Verified |

---

## Honest Scope, Known Limitations & Rollback

- **Experimental / Demo-Only:** `eidolith-prometheus` Demos A–D, offline `.obj` meshes, 48 kHz WAVs, and `DAEDALUS` JSON specs are offline host tools/demonstrations. A full interactive GUI editor and `ContentPackV1` atlas importer are future work.
- **Physical Pixel 10 Pro Fold (GrapheneOS):** **`UNMEASURED`** on `v0.7.0` (no physical device attached).
- **Android Horizon Lab APK signing (`versionCode = 10`, `"0.7.0-prometheus"`):** **`BLOCKED_EXTERNAL`** (owner-controlled keystore password not configured on build host).
- **Downstream isolation:** `Vesperwake` and `Chimera-Foundry` remain strictly unmodified. See [DOWNSTREAM_ADOPTION_GUIDE.md](prometheus/DOWNSTREAM_ADOPTION_GUIDE.md) and [EDEN_HANDOFF.md](prometheus/EDEN_HANDOFF.md).
- **Rollback:** Pin back to immutable tag `v0.6.0` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`); all `v0.6.0` save formats and C/C++ ABIs remain 100% compatible.
