# Operation Prometheus → Vesperwake / Operation Eden Handoff

**Qualification Branch:** `feat/prometheus-aion-qualification` (based on AION `v0.6.0` / `2fd856309ec4ab59da8cbd4d62896404790d1c62`)  
**Preserved Original Branch:** [`feat/operation-prometheus`](https://github.com/ShamelesAbyss/EIDOLITH/tree/feat/operation-prometheus) (`6bb1438`)  
**Policy:** Neither `Vesperwake` nor `Chimera-Foundry` was modified; both remain strictly read-only.

---

## 1. Smallest Future Vesperwake Experiment: Single Subterranean Biome

Start with **one biome** (*Bioluminescent Fungal Clearing*):
- **Distinctive plant silhouettes** (`AbyssalMycelium` fluted glowing trees, plus optional `CanopyOak` / `RiparianWillow` edge silhouettes) whose **size, age, vitality, and lean** follow actual `EcoPatch` moisture/light/nutrients/wind — not random recolors.
- **A few readable creatures** (*Mycelith*, 15-bone rig, glow-off checked, contact-pinned walk cycle) placed **only on valid, non-submerged, low-slope terrain ledges** queried from `WorldPlan::surface_y` (verified via `argus::verify_single_biome_placement`).

### Exact Inputs
1. Deterministic world seed (`u64` / `i64`) + `WorldPlan::surface_y` / `sea_y` terrain query.
2. Local `EcoPatch` fields (`moisture`, `light`, `nutrients`, `biomass`, `dormant`) from `eidolith::worldforge::overdrive`.
3. Optional bounded integer trait loci (`&[u16]`, `max_val`) from AION `eidolith::hereditas` via `MorphosGenome::from_aion_hereditas_values`.
4. Human-readable `DAEDALUS` JSON specs (`docs/prometheus/evidence/demo_a_spec.json`, `demo_b_spec.json`, `demo_d_spec.json`).

### Exact Outputs
1. **Straight-alpha RGBA8 sprite atlases** (`2 px` edge-extruded gutters, top-left origin) split strictly via accompanying manifest rectangles (`docs/prometheus/evidence/demo_b_mycelith_manifest.json` — includes `pivot_px`, `duration_ms`, `facing`, and logical socket anchors `cap_light`, `head_socket`, `hand_l`, `hand_r`, `foot_l`, `foot_r`).
2. **Glow-off readability frames** (`BakeConfig::glow_enabled = false`) alongside glow-on production sprites.
3. **Contact-pinned locomotion log** (`docs/prometheus/evidence/demo_b_mycelith_contacts.json`), passing Chimera Foundry Atelier's `check_locomotion.py --max-drift 1.5` (`0.0 px` / `0.0001 px` measured drift). Resample animation phase from game velocity — do **not** double-apply authored root displacement.
4. **Optional offline 48 kHz 16-bit stereo PCM `.wav` cues** synthesized exclusively from original procedural math (`SONORA` + `eidolith::resonance_acoustics`).

### How to Disable Completely
- **Build-time:** Do **not** add `eidolith-prometheus` to the consumer's `Cargo.toml` (it is already completely absent from `engine/eidolith`, `engine/eidolith-ffi`, and Android builds).
- **Consumer-side (if adopted later):** Gate loading the single-biome sprite pack/manifest behind one off-by-default feature/config flag (e.g., `prometheus_biome_pack = false`); disabling it falls back to the existing atlas with **zero** core engine, save format, C/C++ ABI, or Android 2D runtime changes.

---

## 2. Maturity Boundary Table

| Item | Status |
| --- | --- |
| `eidolith-prometheus` library, AION `hereditas` bridge & placement check | **Verified on AION (Host)** |
| Android 2D-only `libeidolith_ffi.a` isolation (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`) | **Verified (Cross-Compile)** |
| Demos A–D artwork, 3D `.obj` mesh, 48 kHz WAVs & single-biome diorama | **Demo-Only (Offline Host)** |
| Clean-room SHA-256 reconstruction (Demo E, 7 artifacts) | **Verified on AION (Host)** |
| Atelier `check_locomotion.py` no-sliding gate on `Mycelith` walk | **Plant-Tested (Host)** |
| Upstream `pipeline.rs:589` debug multiply overflow | **FIXED in PR #14 (`74c0a9d`, `12/12` debug & release pass)** |
| Physical Pixel 10 Pro Fold (GrapheneOS) FPS / memory / thermals | **UNMEASURED** |
| Live Vesperwake in-game integration / `ContentPackV1` atlas importer | **Not Started (Consumer Follow-Up)** |
