# Operation Ethelia — Mathematical Specification

Generator Stamp: `ethelia-0.8.0` · Schema Version: `1` · Binary Format: `ETH1` v2 (`228` B) · Genome Schema ID: `0x4554_4845_4C49_4101`

---

## 1. Domain-Separated Deterministic Streams (`taxonomy.rs`)

Each organism identity is keyed by:
$$K = (\text{world\_seed}: u64,\ \text{region\_x}: i32,\ \text{region\_y}: i32,\ \text{species\_ordinal}: u32,\ \text{individual\_ordinal}: u64,\ \text{schema\_version}: u16)$$

Every stream uses explicit wrapping SplitMix64 mixing:
$$f(x) = \text{xor\_rshift}_{31}\Big(\text{mul}\big(\text{xor\_rshift}_{27}(\text{mul}(\text{xor\_rshift}_{30}(x + \gamma), c_1)), c_2\big)\Big)$$
with $\gamma = \texttt{0x9e37\_79b9\_7f4a\_7c15}$, $c_1 = \texttt{0xbf58\_476d\_1ce4\_e5b9}$, $c_2 = \texttt{0x94d0\_49bb\_1331\_11eb}$, followed by XOR against a unique 64-bit ASCII domain tag across 8 strictly isolated streams:
- `Taxonomy`, `Morphology`, `Skeleton`, `MaterialChroma`, `BehaviorCortex`, `AudioSonora`, `Rarity`, `CosmeticDetail`.

**Invariance Guarantee:** Consuming arbitrarily many samples from `CosmeticDetail` or `AudioSonora` never alters any draw from `Morphology`, `Skeleton`, or `BehaviorCortex`. Verified by unit test `domain_streams_are_isolated`.

---

## 2. 10-Layer Digital Blueprint & Lossless 228-Byte `ETH1` v2 Codec (`blueprint.rs`)

- **32-Gene `HEREDITAS` v2 Schema:** 28 continuous `GeneSpec::NumericRange` genes + 4 `GeneSpec::Categorical` genes (`cranial_ornament_kind` ∈ `0..6`, `dorsal_feature_kind` ∈ `0..6`, `pattern_mode` ∈ `0..8`, `intelligence_tier` ∈ `0..3`).
- **Quantized `[u16; 32]` Compatibility Projection (`to_hereditas_u16`):** Maps every gene onto `[0, 1000]` (`0.1%` resolution per numeric range) for interoperability with `eidolith::hereditas::recombine_v1` and `eidolith_prometheus::morphos::MorphosGenome::from_aion_hereditas_values`. **Not bit-exact** — use `ETH1` v2 below for lossless persistence.
- **Lossless Binary Wire Layout (`ETH1` v2, exact `228` bytes, CRC-32 verified):**
  - `[0..4]`: ASCII magic `b"ETH1"`
  - `[4..6]`: binary format version `2` (`u16` LE)
  - `[6..8]`: `schema_version` (`u16` LE)
  - `[8..13]`: `kingdom`, `plan`, `stage`, `rarity`, `affliction_code` (`5 × u8`)
  - `[13..16]`: reserved (`[0u8; 3]`, rejected if non-zero)
  - `[16..44]`: `world_seed` (`u64`), `region_x` (`i32`), `region_y` (`i32`), `species_ordinal` (`u32`), `individual_ordinal` (`u64`) — all LE
  - `[44..72]`: `lineage_id` (`u64`), `generation` (`u32`), `parent_a` (`u64`), `parent_b` (`u64`) — all LE
  - `[72..96]`: `env.{temp_c, moisture, light_level, crystal_density, gravity_g}` + `moisture_optimum` (`6 ×` exact IEEE-754 `f32` LE)
  - `[96..224]`: 32 genes (`32 × 4 B` LE: exact IEEE-754 `f32` bits for numeric genes, `u32` variant for categorical genes)
  - `[224..228]`: IEEE CRC-32 trailer (`eidolith::nexus::crc32_ieee(&bytes[..224])` LE)
- **Strict Validation (`from_compact_bytes`):** Rejects wrong length, magic, binary/schema version, non-zero reserved bytes, CRC mismatch, invalid discriminants, NaN/Inf, out-of-range environment/gene values, and invalid `Genome::validate` records.
- **Froude Biomechanical Scaling:**
  $$f_{\text{stride}} = \text{clamp}\!\left(0.36 \sqrt{\frac{g}{L_{\text{leg}}}},\ 0.28,\ 3.80\right)\ \text{Hz}, \qquad m = \text{clamp}(s^3 \cdot e \cdot \rho \cdot 12,\ 0.12,\ 85000)\ \text{kg}$$

---

## 3. Bounding-Sphere Accelerated Parametric SDF Anatomy (`anatomy.rs`)

Each posed creature compiles into a flat array `Vec<CompiledSdfPart>` storing `(PrimKind, center, inv_rot, bound_r, smooth_k, mat_id, zone, base_tint, emissive)`. During `SdfScene::eval(p)`, any additive primitive satisfying:
$$\|p - c\|_2 - r_{\text{bound}} > d_{\text{best}} + 0.04$$
is skipped before evaluating its exact SDF (`RoundCone`, `Ellipsoid`, `RoundBox`, `Torus`, `FungalCap`, or `ChladniShell`).

### Chladni Standing-Wave Shell (`AstralXenomorph`)
For normalized direction $q = (p - c)/\|p - c\|_2$ and integer mode pair $(n, m)$:
$$d_{\text{Chladni}}(p) = 0.72 \Big(\|p - c\|_2 - r - A \big[\sin(n\pi q_x)\sin(m\pi q_y) + \sin(m\pi q_x)\sin(n\pi q_z)\big]\Big)$$

---

## 4. Perceptual OKLCh / OKLab Color & Biological Markings (`chroma_bio.rs`)

- **28-Swatch `CustomBioPalette`:** Generated deterministically from `(kingdom, hue_primary_deg, hue_accent_deg, affliction)`:
  - `0..6`: Primary ramp (cool shadow hue shift $+25^\circ$ → warm highlight shift $-12^\circ$)
  - `6..12`: Neutral structure / belly / bark ramp
  - `12..18`: High-chroma marking & bioluminescence accent ramp
  - `18..22`: Warm focal eye / highlight gold-ivory ramp
  - `22..26`: Symbiotic moss / mineral complement ramp
  - `26..28`: Affliction / deep crevice accent swatches
- **8 Spatial Marking Modes:** `Countershaded`, `TuringSpots`, `WarpedStripes`, `VoronoiScales`, `Iridescent` (Fresnel hue shift), `BiolumVeins`, `MossBark`, `ChladniNodal`.
- **Aesthetic Gate (`evaluate_aesthetics`):** Requires `opaque > 20`, `orphan_pixels == 0`, `contrast_glow_on >= 2.5`, and `contrast_glow_off >= 2.2`.

---

## 5. Coupled CPG Multi-Leg Gaits & World-Locked IK (`locomotion.rs`)

Given normalized stride phase $\phi \in [0, 1)$, leg $i$ uses phase offset $\Delta_i$:
- **Biped (2 legs):** $\Delta = [0.0,\ 0.5]$
- **Quadruped (4 legs):** $\Delta = [0.0,\ 0.5,\ 0.5,\ 0.0]$
- **Hexapod Tripod (6 legs):** $\Delta = [0.0,\ 0.5,\ 0.5,\ 0.0,\ 0.0,\ 0.5]$
- **Octopod Wave (8 legs):** $\Delta = [0.0,\ 0.5,\ 0.25,\ 0.75,\ 0.5,\ 0.0,\ 0.75,\ 0.25]$

When $\phi_i = (\phi + \Delta_i) \bmod 1 < 0.55$, the foot target is **mathematically locked in world space** while `pelvis.x` advances by $\phi \cdot \text{stride}$; analytical 2-bone IK (`solve_two_bone_ik`) solves exact hip-knee flexion, yielding **`0.000000 px`** stance drift. Serpentine chains use `solve_fabrik` with traveling lateral waves scaled by `flexibility`.

---

## 6. Symphonic Morphogenesis — Trust-Weighted Kuramoto Choir (Demo H)

$N = 7$ piezo-acoustic Xenomorph oscillators with intrinsic frequencies $\omega_i \in [0.72, 1.38]$ evolve under rising social coupling $K(t) \in [0.08, 1.65]$:
$$\frac{d\theta_i}{dt} = \omega_i + \frac{K(t)}{N} \sum_{j \neq i} \sin(\theta_j - \theta_i), \qquad R(t) = \frac{1}{N} \left|\sum_{j=1}^N e^{i\theta_j(t)}\right|$$

When $R(t) \ge 0.85$ (observed at step `88` in Demo H; final `R(239) = 0.9966`), the Symbiotic Resonance Halo activates and the synthesized 7-voice stereo choir converges from detuned partials onto a shimmering pure **D-major-9** chord (`146.83..659.25 Hz`).

---

## 7. Anatomy-Coupled Bio-Acoustics (`bio_sonora.rs`)

Fundamental pitch scales allometrically with mass/scale: $f_0 = f_{\text{plan}} \cdot \text{pitch\_stage} / s^{0.45}$, spanning `58 Hz` (`ColossalBehemoth`) to `690 Hz` (`AvianWinged`). Crystalline/Xenomorph species synthesize pure inharmonic modal bell partials (`1.0, 1.502, 2.412 × f0`); arthropods emit rapid amplitude-modulated stridulation pulse trains; organic fauna synthesize dual-formant resonant vocal tracts `(F1, F2)`. All audio routes through `eidolith::resonance_acoustics::BusMixer` at `48,000 Hz` stereo PCM.
