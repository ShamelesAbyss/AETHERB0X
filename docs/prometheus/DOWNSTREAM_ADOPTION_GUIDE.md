# EIDOLITH v0.7.0 — Downstream Adoption Guide

**Audience:** Future downstream game repositories (e.g., Vesperwake / Operation Eden, Chimera Foundry, independent EIDOLITH clients).  
**Boundary Policy:** Publishing `EIDOLITH v0.7.0 — PROMETHEUS` does **not** modify any downstream game repository or force any game to adopt Prometheus runtime features.

---

## 1. Capability Matrix

| Capability | Preserved from `v0.6.0` (AION) | New in `v0.7.0` (PROMETHEUS) | Activation / Feature Flag | Runtime Overhead When Disabled |
| --- | :---: | :---: | --- | --- |
| Core simulation (`CHRONOS`, `ATLAS`, `AEGIS`, `ENTROPY`, `NEXUS`, `ORACLE`, `GENESIS ALife`) | Yes | Maintained | `minimal-headless` / `full-simulation` | Unchanged |
| `LUMEN II` standalone 2D renderer | Yes | Maintained | `renderer-only` (zero sim deps) | Unchanged |
| Legacy subsystems (`WorldForge`, `Cosmogenesis`, `Overdrive`, `Resonance`, `Kinetics 2D`, `CORTEX`, `HEREDITAS`, `MNEMOSYNE`, `BIOSPHERE II`, `SYNAPSE`) | Yes | Fixed `pipeline.rs:589` debug multiply overflow (`.wrapping_mul`) | `full-simulation` / `legacy-subsystems` | Zero (bit-identical release digests) |
| C11 / C++17 SDKs & Android 2D ABI (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`) | Yes | Maintained (`versionCode = 10`) | `eidolith-ffi` | Zero |
| **`MORPHOS`** (3D SDF geometry, CSG, surface-nets `.obj` export, `MorphosGenome`) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |
| **`CHROMA`** (11 seamless PBR materials, Gray-Scott RD, acoustic modal props) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |
| **`FLORA`** (4 L-system + golden-angle tree families coupled to `EcoPatch`) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |
| **`ANIMA`** (15-bone `Mycelith` rig, 2-bone IK, FABRIK, foot pinning, Atelier contacts) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |
| **`ICONOGRAPH`** (orthographic G-buffer, OKLab palette, Bayer dither, sel-out, 2 px atlas) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |
| **`SONORA`** (5-mode modal audio, SFX synth, formant voice, ambience via `resonance_acoustics`) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |
| **`ARGUS`** (silhouette/orphan QA, walk pin drift, `WorldPlan` & single-biome placement probe) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |
| **`DAEDALUS`** (human/agent-readable JSON specs + SHA-256 input fingerprints) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |
| **Pure-Rust PNG encoder & bitmap label font** (`eidolith_prometheus::png`) | — | Yes (opt-in crate) | Depend on `eidolith-prometheus` | **Zero** |

---

## 2. Two Independent Adoption Paths

### Path A — Offline Asset Generation (Zero Engine Dependency Upgrade Required!)
You can adopt **Prometheus** purely as a **development-time / build-time asset foundry** without upgrading a downstream game's runtime `eidolith` dependency:
1. Run `demo_a_first_forest` .. `demo_e_reconstruction_test` (or a custom binary depending on `eidolith-prometheus`) offline on a build host.
2. Export deterministic straight-alpha PNG sprite atlases (`2 px` extruded gutters), Atelier-compatible JSON manifests (`pivot_px`, `duration_ms`, named logical sockets), glow-off review frames, `contacts.json` (verified against `--max-drift 1.5`), `.obj` meshes, and 48 kHz 16-bit stereo PCM `.wav` cues.
3. Ship only the pre-baked static assets inside the game — **zero** raymarching, Gray-Scott simulation, or Prometheus code executes on players' phones.

### Path B — Direct Rust Crate Dependency (Opt-In)
Add `eidolith-prometheus` ONLY to a tooling crate or behind an off-by-default feature:

```toml
[features]
default = []
prometheus-tools = ["dep:eidolith-prometheus"]

[dependencies]
eidolith = { path = "../EIDOLITH/engine/eidolith" }
eidolith-prometheus = { path = "../EIDOLITH/engine/eidolith-prometheus", optional = true }
```

Minimal self-contained usage example:

```rust
use eidolith::worldforge::overdrive::EcoPatch;
use eidolith_prometheus::flora::{generate_tree, FloraEnv, TreeSpecies};
use eidolith_prometheus::iconograph::{bake_ortho, BakeConfig, PaletteKind};
use eidolith_prometheus::math::Vec3;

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
let tree = generate_tree(TreeSpecies::AbyssalMycelium, 4242, env);
let bake = bake_ortho(&tree, &BakeConfig { palette: PaletteKind::Sanctuary, ..BakeConfig::default() });
// bake.sprite is straight-alpha RGBA8 ready for atlas packing!
```

---

## 3. Recommended Integration Order

1. **Validate offline first (single biome):** Start with one biome (e.g., *Bioluminescent Fungal Clearing*) using pre-baked `AbyssalMycelium` silhouettes and contact-pinned `Mycelith` sprites placed by `WorldPlan` elevation/slope and `EcoPatch` conditions.
2. **Pass the visual & motion gates:** Inspect glow-off previews at actual mobile viewport size and verify exported `contacts.json` stays `<= 1.5 px` world-space drift (`check_locomotion.py`).
3. **Add `SONORA` modal WAV cues (optional):** Bake material-specific footsteps/impacts offline or wire them behind the existing 6-bus `BusMixer`.
4. **Upgrade runtime `eidolith` only when ready:** `v0.7.0` preserves `v0.6.0` save codecs (`CHR1`, `ATLS`, `ENT1`, `GNS2`, `AICK`, `MNM1`, `BRN1`, `BSP2`, `EK2D`, `EK2V2`, `ELT1`, `EHS1`, `EHS2`, `ECDS`), public C/C++ ABIs, and Android 2D `HAS_3D_SYMBOLS=0`.
5. **Measure on physical mobile hardware:** Before enabling any runtime procedural generation on consumer phones, collect real frame-time, RAM, battery, and thermal data on physical Pixel 10 Pro Fold (GrapheneOS) — currently **`UNMEASURED`**.

---

## 4. Disable & Rollback Procedures

- **To disable Prometheus:** Remove `eidolith-prometheus` from `Cargo.toml` (or disable the `prometheus-tools` feature) and toggle off any consumer-side biome asset flag (`prometheus_biome_pack = false`). Zero core engine, save format, or ABI impact.
- **To roll back to `v0.6.0 — AION`:** Pin git/SDK dependency back to tag `v0.6.0` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`). All `v0.6.0` save formats and C/C++ ABIs remain 100% compatible.
