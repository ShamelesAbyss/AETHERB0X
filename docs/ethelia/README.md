# Operation Ethelia — The Infinite Bestiary

> **Crate:** `engine/eidolith-ethelia` (`0.8.0`, generator stamp `ethelia-0.8.0`)  
> **Foundation:** `EIDOLITH v0.7.0 — PROMETHEUS` (`6851ad796e3737eb67159230f6e91e65a071a9bf`)  
> **Official Release:** `EIDOLITH v0.8.0 — ETHELIA: The Infinite Bestiary`  
> **Hard Invariants:** `#![forbid(unsafe_code)]`, **0 external crates**, Rust 2021 edition, MSRV `1.70+`, Apache-2.0, opt-in sibling crate keeping Android 2D `libeidolith_ffi.a` completely isolated (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`, `HAS_ETHELIA_SYMBOLS=0`).

---

## What Operation Ethelia Delivers

Operation Ethelia transforms EIDOLITH's computational artistry and simulation stack into a deterministic procedural biodiversity and artificial-life foundry:

- **11 Fictional Kingdoms of Life:** Verdant Woodlands, Bioluminescent Fungal, Crystalline Caverns, Subterranean Civilizations, Oceanic Abyssal, Celestial Floating, Volcanic Extreme, Corrupted Afflicted, Microfauna Tiny Life, Colossal Legendary, and Xenomorphic Unknown.
- **16 Radically Distinct Anatomical Bauplans:** Myceloid Biped, Cervid Quadruped, Hexapod Arthropod, Octopod Arachnid, Serpentine Segmented, Avian Winged, Aerostat Medusa, Armored Carapace, Troglodyte Humanoid, Aquatic Pelagic, Gelatinous Amoeboid, Botanical Ambulatory, Crystalline Construct, Burrowing Vermiform, Colossal Behemoth, and Astral Xenomorph.
- **10-Layer Digital Blueprint & 32-Gene `HEREDITAS` Schema:** Domain-separated 64-bit SplitMix64 streams (`Taxonomy`, `Morphology`, `Skeleton`, `MaterialChroma`, `BehaviorCortex`, `AudioSonora`, `Rarity`, `CosmeticDetail`), 7 developmental life stages (`Dormant` → `AncientExtraordinary`), interchangeable `AfflictionProfile` presets (`PrismBlight`, `HollowMire`, `SporeOverbloom`), tunable rarity discovery tables, quantized `[0..=1000]` `recombine_v1` compatibility projection, lossless `reproduce_sexual` (`recombine_v2`), and a **lossless 228-byte `ETH1` v2 binary codec** with IEEE-754 `f32` genes and IEEE CRC-32 checksum + strict decoder (`from_compact_bytes`).
- **Bounding-Sphere Accelerated SDF Anatomy & Perceptual `CHROMA`:** Compiled primitive lists with early bounding-sphere culling, per-species 28-swatch OKLCh/OKLab palettes, 8 spatial marking generators (including Chladni standing-wave eigenmodes), Bayer 4×4 material-aware dithering, hue-shifted selective outlines (`sel-out`), orphan cleanup, and glow-on/glow-off aesthetic verification.
- **Coupled CPG + Analytical 2-Bone IK & FABRIK Locomotion:** Anatomically matched gaits for `2`, `4`, `6`, and `8` legs (plus segment-length-preserving serpentine FABRIK undulation, avian flight strokes, medusa jet-pulse, magnetic hover, and gyroscopic resonance) verified across all **16 Bauplans × 7 stages** on **actual IK-solved `solved_end` contacts** (`0.000000–0.000001 px` stance drift, `0.0000 m` ground penetration, `0.000000` bone stretch, SDF geometry attachment `<= 0.06 m`).
- **`CORTEX` + `MNEMOSYNE` Behavior & Living Multi-LOD Ecosystems:** 16-trait personality vectors, 3 intelligence tiers (`Tier0ReflexSwarm`, `Tier1UtilityAgent`, `Tier2CortexCognitive` using real recurrent `CortexRuntime` + bounded `MemoryStore`), emergent visitor trust arcs (*Shy/Hiding → Curious/Peeking → Approaching → Trusted Companion*), Holling Type-II predator-prey ecology with **zero artificial positive floors** (genuine extinction to `0.0`, depletable seed/spore banks, explicit `recolonize_from_neighbor`), read-only `ORACLE` parity (`disabled == enabled`), and exact integer count + named identity conservation across all `Level 0 ↔ 1 ↔ 2 ↔ 3` simulation LOD transitions.
- **Bio-Acoustics (`SONORA`), Independent PNG/Package Verifier & Shared-Template Foundry:** Anatomy-coupled 48 kHz stereo vocalizations, multi-voice fungal clade choir, 8-second Kuramoto Resonance Choir emergence WAV, pure-Rust RFC 1951 PNG decoder (`BTYPE=00/01/10`, CRC-32, Adler-32, unfilters `0..=4`), `validate_portable_package` SHA-256 + geometry/PNG verification, and **`305.8×` faster** OKLab shared-template runtime variant instancing (`48×48`).
- **Offline Interactive Discovery Observatory:** Self-contained HTML5/Canvas/WebAudio bestiary explorer ([observatory/ethelia_discovery_observatory.html](observatory/ethelia_discovery_observatory.html)) requiring zero external servers or libraries.

---

## Archive Index

| Document | Contents |
| --- | --- |
| [ARCHITECTURE_AND_ENGINE_AUDIT.md](ARCHITECTURE_AND_ENGINE_AUDIT.md) | 21-subsystem engine audit, crate isolation, 4-level LOD scaling, maturity matrix |
| [MATHEMATICAL_SPECIFICATION.md](MATHEMATICAL_SPECIFICATION.md) | Stream formulas, 32-gene schema, lossless 228-byte `ETH1` v2 codec, SDF grammars, CPG/IK, OKLab, Chladni/Kuramoto |
| [RESEARCH_ARCHIVE.md](RESEARCH_ARCHIVE.md) | Academic/open-source references and strict Apache-2.0 IP & licensing firewall |
| [DIVERSITY_AND_BENCHMARKS.md](DIVERSITY_AND_BENCHMARKS.md) | Million-Seed Experiment metrics, Demo A–H tables, SHA-256 ledger, `UNMEASURED` mobile notice |
| [VISUAL_GALLERY.md](VISUAL_GALLERY.md) | Annotated showcase of all 15 compressed PNG plates across Demonstrations A–H |
| [DOWNSTREAM_INTEGRATION_GUIDE.md](DOWNSTREAM_INTEGRATION_GUIDE.md) | Opt-in adoption guide, zero-overhead proof, package contracts & release readiness checklist |

---

## Module Inventory (`engine/eidolith-ethelia/src/`)

`lib.rs` · `error.rs` · `png_fast.rs` · `taxonomy.rs` · `blueprint.rs` · `chroma_bio.rs` · `anatomy.rs` · `locomotion.rs` · `foundry.rs` · `behavior.rs` · `ecosystem_sim.rs` · `bio_sonora.rs` · `metrics.rs` · `observatory.rs`

---

## Reproducible Commands

```powershell
$env:CARGO_TARGET_DIR = 'D:\eidolith-ethelia-target'
$env:CARGO_BUILD_JOBS = '6'

cargo clippy --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --all-targets -- -D warnings
cargo test --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline
cargo test --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release

# Run flagship demonstrations A-H + clean-room bit-exact reconstruction
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_a_first_hundred -- docs/ethelia
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_b_mycelith_family -- docs/ethelia
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_c_anatomy_theater -- docs/ethelia
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_d_living_terrarium -- docs/ethelia
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_e_world_evolution -- docs/ethelia
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_f_million_seed -- docs/ethelia
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_g_discovery_observatory -- docs/ethelia
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_h_extraordinary_unknown -- docs/ethelia
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_reconstruct_ethelia -- docs/ethelia/evidence
```
