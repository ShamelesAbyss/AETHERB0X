# Operation Prometheus — AION (`v0.6.0`) Qualification Report

- **Base branch & exact SHA:** `main` (`EIDOLITH v0.6.0 — AION`) at `2fd856309ec4ab59da8cbd4d62896404790d1c62`
- **Qualification branch:** `feat/prometheus-aion-qualification`
- **Preserved original branch (unmodified):** [`feat/operation-prometheus`](https://github.com/ShamelesAbyss/EIDOLITH/tree/feat/operation-prometheus) at `6bb143878d7964031d664ee8ad0ccf6112171876`
- **Crate boundary:** Opt-in standalone sibling crate `engine/eidolith-prometheus` (`#![forbid(unsafe_code)]`, `0` external Rust crates, `0` third-party models/assets, `100%` original procedural audio)
- **Core engine / ABI / Android diff vs `main`:** **0 bytes modified** (`engine/eidolith`, `engine/eidolith-horizon`, `engine/eidolith-ffi`, `android/`, `native/`, `tools/` untouched)

---

## 1. Visual Proof (Before / After & Flagship Renders)

### Before / After: Raw 3D Ortho vs ICONOGRAPH Pixel Art
Side-by-side comparison of raw unstyled orthographic rendering versus OKLab perceptual palette quantization, material-aware Bayer 4×4 dithering, hue-shifted selective outlines ("sel-out"), and orphan-pixel cleanup:

![Before and after ICONOGRAPH comparison](assets/before_after_iconograph.png)

### Demonstration A — The First Forest (`FLORA` + `MORPHOS` + `ICONOGRAPH`)
![Four procedural tree families](assets/demo_a_tree_families.png)
![Age and EcoPatch drought/wind adaptation](assets/demo_a_growth_and_ecology.png)
![Five-stage ICONOGRAPH 3D-to-2D pipeline breakdown](assets/demo_a_iconograph_pipeline.png)

### Demonstration B — The First Creature: *Mycelith* (`ANIMA` + `ICONOGRAPH` + `SONORA`)
![Mycelith 15-bone rig and ICONOGRAPH breakdown including glow-off preview](assets/demo_b_mycelith_construction.png)
![Contact-pinned 2-bone IK walk cycle with fixed floor reference](assets/demo_b_mycelith_walk_strip.png)

### Demonstration C — The Material Library (`CHROMA` + `SONORA`)
![Eleven procedural CHROMA PBR material sets](assets/demo_c_material_gallery.png)

### Demonstration D — Single-Biome Living Diorama (*Bioluminescent Fungal Sanctuary*)
![Bioluminescent Fungal Sanctuary hero render](assets/demo_d_sanctuary_hero.png)
![Lit composite, EIDOLITH Lumen LightingField, and depth pass triptych](assets/demo_d_sanctuary_triptych.png)

---

## 2. Qualification Test Matrix (Exact Measured Results)

### AION Core & Android 2D-Only Constraints

| Check | Exact Result |
| --- | --- |
| `eidolith` default `--locked --offline --release` | **249 passed, 0 failed** (65 suites) |
| `eidolith` `--no-default-features --features minimal-headless --test aion_nexus` | **2 passed, 0 failed** |
| `eidolith` `--no-default-features --features renderer-only --test aion_nexus` | **2 passed, 0 failed** |
| `eidolith` `--features vesperwake-adapter --test worldforge` | **7 passed, 0 failed** |
| `eidolith-horizon` `--locked --offline --release` | **13 passed, 0 failed** (7 suites) |
| `eidolith-ffi` default `--locked --offline --release` | **6 passed, 0 failed** |
| `eidolith-ffi` `--features vesperwake-adapter --release` | **6 passed, 0 failed** |
| `eidolith-ffi` `--features horizon-v2,cosmogenesis-v4 --release` | **6 passed, 0 failed** |
| `eidolith-ffi` `clippy --all-targets --all-features -- -D warnings` | **PASS** |
| Android 2D cross-compile (`aarch64-linux-android`, `vesperwake-adapter`) | **PASS** (`28,966,040 B` `libeidolith_ffi.a`, **`HAS_3D_SYMBOLS=0`**, **`HAS_PROMETHEUS_SYMBOLS=0`**) |
| `git diff origin/main -- engine/eidolith engine/eidolith-horizon engine/eidolith-ffi android native tools` | **EMPTY (0 files modified)** |

### PROMETHEUS Crate, Demos & Cross-Repo Locomotion Gate

| Check | Exact Result |
| --- | --- |
| `eidolith-prometheus` `clippy --all-targets -- -D warnings` | **PASS** (`0` errors, `0` warnings) |
| `eidolith-prometheus` `cargo test` (debug) | **10 passed, 0 failed** (`0.56 s`) |
| `eidolith-prometheus` `cargo test --release` | **10 passed, 0 failed** (`0.08 s`) |
| Demo A (`demo_a_first_forest`) | **PASS** (`branches=12`, `clusters=6`, `obj_verts=2,088`, `obj_tris=4,198`) |
| Demo B (`demo_b_first_creature`) | **PASS** (`frames=34`, `atlas=480x300`, `orphans=0`, `contrast=9.82`, `walk_churn=0.502`, `pin_drift_px=0.000000`) |
| Demo C (`demo_c_material_library`) | **PASS** (`materials=11`, `tile_size=72`, `individual_wavs=11`) |
| Demo D (`demo_d_living_diorama`) | **PASS** (`native=320x180`, `display=960x540`, `audio_ms=6000`) |
| Demo E (`demo_e_reconstruction_test`, portable temp dir) | **PASS** (`7/7` bit-exact SHA-256, `789,623 B`, `1,240.28 ms`, `world_probe=true`) |
| Chimera Foundry Atelier `check_locomotion.py --max-drift 1.5` | **PASS** (`walk_l_cycle0`: `0.0 px`, `walk_r_cycle0`: `0.0001 px`) |

### Clean-Room Reconstruction Digests ([evidence/reconstruction_report.json](evidence/reconstruction_report.json))

| Artifact | Bytes | Run A (ms) | SHA-256 | Exact Match |
| --- | ---: | ---: | --- | :---: |
| `abyssal_tree.png` | 16,516 | 672.97 | `f3d5c00f1e5947f45c2bfe26f21604f5aa5862b38e6c840e6a89332fa7b16488` | **TRUE** |
| `abyssal_tree.obj` | 189,736 | 34.41 | `45065b4df06526a00a62da5df9f4b3056447d8afd4a4b95b65473efcc8d731b1` | **TRUE** |
| `mycelith_walk_02.png` | 12,668 | 361.13 | `08a3fb1431a0ba59eae25f78c15aa39b7dc659d2dded8ae3e8a5389147aecd88` | **TRUE** |
| `mycelith_contacts.json` | 1,527 | 0.05 | `64f027a355957376ab4bc21fb531b11381cb6b678afdbb8fdc7f0157f7b8be7d` | **TRUE** |
| `chroma_corrupted_64.rgb` | 12,288 | 27.39 | `d727aab23132a485da6c50cc995c57979aa4e28dbab3d9c723f7268894d730f4` | **TRUE** |
| `crystal_impact.wav` | 172,844 | 36.01 | `97205f69c3ddd4b69a681c378dcd590727c46eecf7f6628c38de8b73061da789` | **TRUE** |
| `sanctuary_2s.wav` | 384,044 | 108.33 | `72accda731d6ba117fe77278d61e4203528457902ef49d95cb58e21286e95c13` | **TRUE** |

---

## 3. Tracked Separate Upstream Finding (Not Modified in This PR)

- **File:** `engine/eidolith/src/worldforge/cosmogenesis/pipeline.rs:589`
- **Status:** **Reproduced on untouched `origin/main` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`)** in debug test builds:
  ```text
  thread 'audit_a_staged_pipeline_produces_real_stage_diffs' panicked at src/worldforge/cosmogenesis/pipeline.rs:589:44:
  attempt to multiply with overflow
  ```
- **Cause:** `u64::from(spec.id) * 0x9E37_79B9_7F4A_7C15` overflows in debug builds (passes under `--release`).
- **Proposed separate fix (not applied here):** Replace `*` with `.wrapping_mul(0x9E37_79B9_7F4A_7C15)` in a dedicated core PR.

---

## 4. Reproducible Commands

```sh
# PROMETHEUS crate verification
cargo clippy --manifest-path engine/eidolith-prometheus/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path engine/eidolith-prometheus/Cargo.toml
cargo test --manifest-path engine/eidolith-prometheus/Cargo.toml --release

# Demos A-E (outputs default to ./evidence; override via first CLI argument)
cargo run --release --manifest-path engine/eidolith-prometheus/Cargo.toml --example demo_a_first_forest
cargo run --release --manifest-path engine/eidolith-prometheus/Cargo.toml --example demo_b_first_creature
cargo run --release --manifest-path engine/eidolith-prometheus/Cargo.toml --example demo_c_material_library
cargo run --release --manifest-path engine/eidolith-prometheus/Cargo.toml --example demo_d_living_diorama
cargo run --release --manifest-path engine/eidolith-prometheus/Cargo.toml --example demo_e_reconstruction_test

# Optional cross-repo locomotion gate (read-only Chimera Foundry script)
python <chimera-foundry>/atelier/tools/check_locomotion.py evidence/demo_b_mycelith_contacts.json --max-drift 1.5
```

---

## 5. Honest Scope & Status Labels

- **Verified on AION (Host & Cross-Compile):** `eidolith-prometheus` unit/integration tests, Clippy, clean-room SHA-256 reconstruction, AION regression suite, Android 2D-only `libeidolith_ffi.a` symbol isolation (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`).
- **Demo-Only (Offline Host):** Demos A–D renders, `.obj` mesh, 48 kHz WAVs, and offline `DAEDALUS` JSON specs.
- **Unmeasured on Physical Device:** **Pixel 10 Pro Fold (GrapheneOS)** frame time, memory, battery, and thermals remain **`UNMEASURED`**.
- **See also:** [RESEARCH_ARCHIVE.md](RESEARCH_ARCHIVE.md) · [ARCHITECTURE_AND_SIMULATION_AUDIT.md](ARCHITECTURE_AND_SIMULATION_AUDIT.md) · [EDEN_HANDOFF.md](EDEN_HANDOFF.md) · [evidence/](evidence/)
