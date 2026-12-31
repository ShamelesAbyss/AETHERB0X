# Operation Ethelia — Future Downstream Integration Guide

> **Boundary Statement:** Operation Ethelia modified **zero** downstream games (`Vesperwake`, `Chimera Foundry`, `Noema`, `Demiurge`, `The Last Expedition`), **zero** engine release artifacts, and **zero** Android 2D / C ABI contracts. All adoption decisions belong exclusively to the repository owner in future operations.

---

## 1. Opt-In Activation & Zero-Overhead Proof

`engine/eidolith-ethelia` is a **standalone sibling crate** — `eidolith`, `eidolith-horizon`, and `eidolith-ffi` do **not** depend on it:

- **When disabled (default):** `0` extra bytes, `0` extra symbols (`HAS_ETHELIA_SYMBOLS=0`), `0` initialization cost, `0` threads.
- **When enabled in an offline tool or desktop target:**
  ```toml
  [features]
  default = []
  ethelia-tools = ["dep:eidolith-ethelia"]

  [dependencies]
  eidolith = { git = "https://github.com/ShamelesAbyss/EIDOLITH.git", tag = "v0.8.0" }
  eidolith-ethelia = { git = "https://github.com/ShamelesAbyss/EIDOLITH.git", tag = "v0.8.0", optional = true }
  ```

---

## 2. Consuming Portable Creature Packages (`ethelia.creature_package.v1`)

Offline baking (`foundry::bake_portable_creature_package`) exports self-contained static directories requiring zero raymarching at game runtime:

| File | Format | Runtime Role |
| --- | --- | --- |
| `atlas.png` | Straight-alpha RGBA8 PNG, top-left origin, `2 px` extruded gutters | Drop-in sprite sheet for LUMEN / Vulkan 2D binding `1` |
| `glow_off_preview.png` | Straight-alpha RGBA8 PNG | Atelier readability gate without bioluminescence |
| `package_manifest.json` | Pure JSON (`ethelia.creature_package.v1`) | Frame rects, pivots, sockets, `collision_radius_m`, `mass_kg`, `stride_freq_hz`, SHA-256 |
| `contacts.json` | Atelier `check_locomotion.py` schema | Contact-pin verification on actual IK-solved `solved_end` (`0.000000–0.000001 px`) |
| `geometry.obj` | Surface-nets triangle mesh | Reference 3D mesh for inspection or external pipelines |
| `blueprint.json` | `ethelia.blueprint.v1` | Human-readable deterministic identity & quantized 32 `u16` genes |
| `blueprint.eth1` | `ETH1` v2 (`228 B`, CRC-32) | Lossless bit-exact IEEE-754 `f32` genes, lineage, env & affliction record |

**Critical Locomotion Rule:** Drive animation playback phase from gameplay horizontal velocity — do **not** double-apply authored root displacement on top of physics.

---

## 3. Custom Affliction & Rarity Tuning Contracts

Future games can establish their own visual corruption lore and encounter pacing without modifying Ethelia:

```rust
use eidolith_ethelia::blueprint::{AfflictionProfile, DiscoveryTuning};

let game_affliction = AfflictionProfile {
    id: "void_rime",
    asymmetry_strength: 0.55,
    crystalline_outgrowth: 0.72,
    hollow_carve: 0.20,
    hue_shift_deg: 218.0,
    glow_override: 0.88,
    aggression_shift: 0.22,
    erratic_shift: 0.30,
};

let rare_tuning = DiscoveryTuning {
    uncommon_prob: 0.20,
    rare_prob: 0.05,
    mythic_prob: 0.01,
    anomaly_prob: 0.002,
};
```

---

## 4. Runtime Scaling Recommendations

1. **Mobile (`Pixel 10 Pro Fold`, GrapheneOS):** Pre-bake species templates offline (`BakeTier::MobileCompact` `40×40` or `Standard` `48×48`), validate via `validate_portable_package` (`14.91 ms` host), then instantiate individual color/glow variations at runtime using `SharedSpeciesTemplate::instantiate_variant` (`0.1538 ms` host-measured at `48×48`, `305.8×` faster than raymarching). Profile FPS, RAM, and thermals on physical hardware before enabling any runtime SDF generation.
2. **Population Scale:** Keep distant regions at `SimLodLevel::Level0Dormant` / `Level1RegionalEcology` using `transition_lod` / `fold_to_lod` / `unfold_to_lod` — named companions and rare discoveries stay preserved verbatim in `identity_vault`.
3. **Persistence:** Store lossless **`228`-byte `ETH1` v2** records (`to_compact_bytes` / `from_compact_bytes`) plus `MNEMOSYNE` `MNM1` checkpoints for persistent companions.

---

## 5. Checklist Before Promoting to `EIDOLITH v0.8.0 — ETHELIA`

- [ ] Review PR from `feat/operation-ethelia` into `main` (do not force-push or overwrite `v0.7.0`).
- [ ] Run GitHub Actions `verify.yml` host & Android workflows on the PR.
- [ ] Profile runtime package loading + `SharedSpeciesTemplate` on physical Pixel 10 Pro Fold (currently `UNMEASURED`).
- [ ] Optional: add a lightweight `ContentPackV1` creature-atlas importer in a future downstream operation.
- [ ] Bump `VERSION` and publish `v0.8.0` release **only** after explicit owner approval.
