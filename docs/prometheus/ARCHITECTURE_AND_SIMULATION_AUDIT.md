# Operation Prometheus — Architecture & AION `v0.6.0` Audit

## 1. Honest Audit Against `EIDOLITH v0.6.0 — AION` (`2fd856309ec4`)

On the preserved original `v0.3.0` exploration branch ([`feat/operation-prometheus`](https://github.com/ShamelesAbyss/EIDOLITH/tree/feat/operation-prometheus)), several higher-level simulation subsystems (`HEREDITAS`, `CORTEX`, `MNEMOSYNE`, `CHRONOS`, `ENTROPY`, `ATLAS`, `NEXUS`, `ORACLE`) did not yet exist. On current `main` (**`v0.6.0 — AION`**, SHA `2fd856309ec4ab59da8cbd4d62896404790d1c62`), all of those core systems are now present in `engine/eidolith`:

| Subsystem | Status on AION `v0.6.0` | How `eidolith-prometheus` Relates |
| --- | --- | --- |
| `worldforge` (`WorldPlan`, `CosmoMatter`, `EcoPatch`, `EcologySim`, `AiActor`, `LightingField`) | **Present & Verified** | Directly reused by `chroma`, `flora`, `argus`, and Demo D |
| `lumen_atmosphere` (`MaterialAppearance`, `BiomeAtmosphereWeights`) | **Present & Verified** | Bridged by `chroma::MaterialSample::to_material_appearance` |
| `resonance_acoustics` (`BusMixer`, `AcousticPath`, `write_pcm16_wav`, `synthesize_ambience_bed`) | **Present & Verified** | Directly reused by `sonora` (zero duplication) |
| `hereditas` (bounded integer trait genetics, lineage, dominance) | **Present on AION** | Read-only seam added: `morphos::MorphosGenome::from_aion_hereditas_values` |
| `ecosystem` (`EcosystemWorld2D`, `LocomotionKind`, `SpeciesRole`) | **Present on AION** | Documented future bridge; `argus::verify_single_biome_placement` validates terrain/ecology placement without modifying core |
| `biosphere_v2`, `genesis_alife`, `cortex`, `mnemosyne`, `chronos`, `entropy`, `atlas`, `lumen_aion`, `aegis_governor`, `nexus`, `oracle` | **Present on AION** | Preserved 100% untouched; no duplicate implementations added inside `eidolith-prometheus` |
| `eidolith-cosmogenesis-3d` (Universalis 3D) | **Standalone Prototype** | Remains excluded from Android 2D builds (`HAS_3D_SYMBOLS=0`) |

---

## 2. Opt-In Standalone Crate Boundary

`engine/eidolith-prometheus` sits beside `engine/eidolith-cosmogenesis-3d`:
- **Package:** `eidolith-prometheus` (`0.1.0`, Apache-2.0, Rust 2021, MSRV 1.70+)
- **Safety:** `#![forbid(unsafe_code)]`
- **Dependencies:** `eidolith = { path = "../eidolith" }` and `std` ONLY (**0 external crates**)
- **Default Engine Impact:** **Zero.** `engine/eidolith`, `engine/eidolith-horizon`, `engine/eidolith-ffi`, `android/`, `native/`, and `tools/` are **byte-for-byte unchanged** relative to `origin/main` (`2fd856309ec4`).
- **Android 2D Build Impact:** **Zero.** Verified via `aarch64-linux-android` cross-compile + `llvm-nm` (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`).
- **Core Compatibility Seam:** `engine/eidolith-prometheus` depends on `eidolith` with default features (`full-simulation`, which includes `legacy-subsystems` where `worldforge`, `lumen_atmosphere`, and `resonance_acoustics` live). Minimal/renderer-only builds (`--no-default-features --features minimal-headless` / `renderer-only`) do not pull in or link `eidolith-prometheus`.

---

## 3. Three-Tier Execution Architecture

| Tier | Environment | Workloads | Constraint |
| --- | --- | --- | --- |
| **A. Development-Time** | Desktop host (`x86_64`) | SDF raymarching, Gray-Scott RD tuning, multi-angle ICONOGRAPH bakes, Demos A–D, ARGUS probes | Run with `--release`; CPU-deterministic |
| **B. Build-Time** | Reproducible CI / release host | Clean-room asset reconstruction from `DAEDALUS` specs + seeds | 100% bit-exact SHA-256 parity; zero external binary artwork |
| **C. Runtime** | Mobile target (`Pixel 10 Pro Fold`, GrapheneOS) | Pre-baked straight-alpha sprite atlases, contact-synced resampling, `Lumen` tinting, lightweight audio cues | Zero raymarching or Gray-Scott on device; physical Fold telemetry **`UNMEASURED`** |

---

## 4. Module Inventory (`engine/eidolith-prometheus/src/`)

- `math.rs` — SplitMix64 RNG, FNV-1a, pure-Rust SHA-256, `Vec2`/`Vec3`/`Mat3`/`Quat`, smooth CSG, 2D/3D gradient noise, fBM, domain warp, Worley cellular noise, sRGB↔linear & OKLab perceptual color space.
- `png.rs` — Deterministic pure-Rust RGBA8 PNG encoder (stored DEFLATE blocks + Adler-32 + IEEE CRC-32) + crisp 5×7 bitmap label font.
- `morphos.rs` — Analytical 3D SDF scene graph, raymarcher, soft shadows, AO, surface-nets `.obj` isosurface exporter, and `MorphosGenome` (including `from_aion_hereditas_values`).
- `chroma.rs` — 11 seamless procedural PBR materials, deterministic 2D Gray-Scott reaction-diffusion solver, tangent-space normal/height/roughness/emission synthesis, `CosmoMatter`/`MaterialAppearance` bridges, and 5-mode `AcousticMaterialProps`.
- `flora.rs` — 4 parametric L-system + golden-angle phyllotaxis (`137.507764°`) tree families (`CanopyOak`, `AlpineSpire`, `RiparianWillow`, `AbyssalMycelium`) coupled to `EcoPatch`.
- `anima.rs` — Hierarchical skeletons, analytical 2-bone IK, FABRIK chain solver, world-space foot pinning, flagship creature `Mycelith` (15-bone rig, 5 clips, 34 frames), socket anchors, and Atelier-compliant `contacts.json` export.
- `iconograph.rs` — Orthographic 3D G-buffer renderer with majority-vote supersampling, OKLab palette quantization, material-aware Bayer 4×4 dithering, hue-shifted selective outlines ("sel-out"), orphan-pixel cleanup, glow-off toggle, and `2 px` extruded-gutter sprite atlas packer.
- `sonora.rs` — 5-mode physical modal synthesis, `jsfxr`-inspired SFX synth, dual-formant vocal tract synthesizer, and adaptive sanctuary soundscape reusing `eidolith::resonance_acoustics`.
- `argus.rs` — Silhouette/orphan QA, temporal stability score, walk contact pin drift check, `run_world_exploration_probe`, and `verify_single_biome_placement`.
- `daedalus.rs` — Pure-Rust human- and agent-readable deterministic JSON creator specs (`ForestSpec`, `CreatureSpec`, `DioramaSpec`) with SHA-256 input fingerprints.
