# Operation Ethelia — Diversity Analysis, Benchmarks & Verification Ledger

**Measured Host Hardware:** Windows 11 `x86_64` · Intel Core i9-14900HX · 32 GiB RAM · RTX 4070 Laptop GPU (8 GiB VRAM, unused — CPU deterministic execution) · `rustc 1.100.1`, `--release`, `CARGO_BUILD_JOBS=6`, `threads=4` batch cap  
**Physical Mobile Device (`Pixel 10 Pro Fold`, GrapheneOS):** **`UNMEASURED`** (no device attached during Operation Ethelia; do not extrapolate host throughput to mobile).

---

## 1. Demonstration F — The Million-Seed Experiment (`demo_f_million_seed_report.json`)

Every number below is **measured directly** from evaluating `1,000,000` distinct deterministic organism blueprints (`world_seed = 20261000000`) through bounded 4-thread chunked streaming (`chunk_size = 25,000`):

| Metric | Measured Value | Honest Scope Note |
| --- | ---: | --- |
| **Evaluated organism definitions** | **`1,000,000`** | Full `CreatureBlueprint` + `ExpressedOrganism` + `ETH1` binary serialization |
| **Stratified visual renders generated** | **`100`** | 10×10 grid rendered at `36×36` in `demo_f_million_seed_dashboard.png` |
| **Elapsed wall-clock time (4 threads)** | **`1.377 s`** | Host CPU only; GPU idle |
| **Measured generation throughput** | **`726,289.1 org/s`** | Excludes SDF raymarching (blueprint + coherence + serialization) |
| **Biomechanical validity rate** | **`1,000,000 / 1,000,000` (`100.000%`)** | Finite scale, mass, stride frequency, segment count $\ge 4$ |
| **Sampled exact binary hash duplicates** | **`0 / 100,000`** | Strided FNV-1a 64-bit check over 100,000 full 102-byte `ETH1` records |
| **Deterministic replay spot-check** | **`64 / 64` EXACT** | Re-evaluated strided seeds byte-for-byte identical |
| **Compact serialized footprint (`ETH1`)** | **`102.0 B / organism`** | Fixed 38 B header + 32 × `u16` genes = `97.27 MiB` if all 1M stored raw |
| **Folded batch digest** | **`7ba9fdebbf87f346`** | Deterministic across runs |

### Measured Kingdom Distribution (`N = 1,000,000`)
- Verdant Woodlands: `90,882` · Bioluminescent Fungal: `91,189` · Crystalline Caverns: `90,522` · Subterranean Civilizations: `90,490` · Oceanic Abyssal: `91,412` · Celestial Floating: `91,608` · Volcanic Extreme: `90,627` · Corrupted Afflicted: `90,590` · Microfauna Tiny Life: `90,556` · Colossal Legendary: `90,866` · Xenomorphic Unknown: `91,258`.

### Measured Rarity Distribution (Default `DiscoveryTuning`)
- **Common:** `652,747` (`65.27%`) · **Uncommon:** `240,713` (`24.07%`) · **Rare:** `84,695` (`8.47%`) · **Mythic:** `17,812` (`1.78%`) · **Anomaly:** `4,033` (`0.40%`).

### Theoretical vs. Demonstrated Distinction
While the 32-gene `u16` continuous genome space exceeds $10^{60}$ raw states, Operation Ethelia claims **only** what was measured:
- `1,000,000` distinct valid blueprints generated & verified (`0/100,000` exact hash dupes).
- `108` full SDF-baked species visually inspected in Demo A (`100` additional stratified renders in Demo F).
- `16` structurally distinct anatomical Bauplans and `13` locomotion signatures verified.

---

## 2. Visual Silhouette Diversity & Aesthetic QA (Demo A — `108` Species)

- **Aesthetic & Readability Gate (`glow_on` AND `glow_off`):** **`108 / 108` PASS** (`0` orphan pixels)
- **Mean Pairwise Binary Silhouette IoU Distance:** **`0.5326`** (`0.0 = identical`, `1.0 = disjoint`)
- **Mean Pairwise 64-bit `dHash` Hamming Distance:** **`12.42 / 64`**
- **Near-Duplicate Pairs (`IoU dist < 0.08` & `dHash < 4`):** `65 / 5,778` (`1.12%` — occurring between same-bauplan variants sharing similar camera silhouettes, honestly tracked rather than masked)
- **Total parallel bake time (4 threads, `44×44`):** **`2,273.9 ms`** (`~21 ms / species`)

---

## 3. Locomotion & Contact-Pin Integrity (Demos B & C)

| Bauplan | Gait Family | Max Pin Drift (`px`) | Ground Pen (`m`) | Bone Stretch | Contrast On / Off | Pass |
| --- | --- | ---: | ---: | ---: | ---: | :---: |
| Hexa-Mycelith (Demo B) | Hexapod Tripod (6-leg) | `0.000000` | `0.000000` | `0.000000` | — | **PASS** |
| Cervid Quadruped | Quadruped Trot (4-leg) | `0.000000` | `0.000000` | `0.000000` | `10.42` / `11.40` | **PASS** |
| Hexapod Arthropod | Hexapod Tripod (6-leg) | `0.000000` | `0.000000` | `0.000000` | `10.05` / `10.05` | **PASS** |
| Octopod Arachnid | Octopod Wave (8-leg) | `0.000000` | `0.000000` | `0.000000` | `7.46` / `7.46` | **PASS** |
| Serpentine Segmented | Serpentine FABRIK | `0.000000` | `0.000000` | `0.000000` | `6.50` / `8.36` | **PASS** |
| Avian Winged | Winged Flight | `0.000000` | `0.000000` | `0.000000` | `11.27` / `11.27` | **PASS** |
| Aerostat Medusa | Jet-Pulse + Tentacles | `0.000000` | `0.000000` | `0.000000` | `6.21` / `8.04` | **PASS** |

---

## 4. Shared-Template Runtime Instancing Tradeoff (Demo G)

- **Full offline 3D SDF raymarch (`56×56`, `2×2` supersample):** **`214.3 ms`**
- **Shared-template OKLab runtime palette variant (`SharedSpeciesTemplate::instantiate_variant`):** **`0.363 ms`** (**`590×` faster**, zero SDF math, reuses baked animation atlas)
- **Portable package export (`MobileCompact`, `40×40`):** `22` atlas frames, `920` surface-nets `.obj` triangles

---

## 5. Additional Demonstrations Summary

- **Demo D (`1,200` ticks):** Exact LOD fold/unfold conservation verified; digest `b815bca80a55bf2e`; `MNEMOSYNE` + `CORTEX` RAM **`1,128 B`**; trust outcomes: *Curious* → **`1.000` (`Trusted Companion`)**, *Balanced* → **`1.000` (`Trusted Companion`)**, *Shy/Cautious* → **`0.339` (`Curious/Peeking`)**.
- **Demo E (`40` generations via `hereditas::recombine_v1`):**
  - *Verdant Basin:* `+19.6 °C`, glow `0.176`, hue `120.2°`
  - *Crystal Abyss:* `-3.8 °C`, glow `0.920`, hue `205.2°`
  - *Volcanic Caldera:* `+49.0 °C`, glow `0.736`, hue `16.6°`
  - *Twilight Mire:* `+10.5 °C`, glow `0.888`, hue `299.2°`
- **Demo H (Kuramoto Resonance Choir):** `7` oscillators, `R(0) = 0.2967 → R(239) = 0.9966`, Chrono-Flora awakened at step **`88`**, `384,000` stereo frames (`8.0 s @ 48 kHz`).

---

## 6. Bit-Exact Reconstruction SHA-256 Ledger (`ethelia_reconstruction_report.json`)

| Artifact | Bytes | SHA-256 | Exact Match |
| --- | ---: | --- | :---: |
| `hexa_mycelith_blueprint.json` | `639` | `6249ab24295031639568d12ffbcc850dff1711a47a92e3c05e30c3a5b83dc88f` | **PASS** |
| `hexa_mycelith_walk_02.png` | `1,274` | `510ae85e3298fc68c105e3c35abd298faf7a0fec2f483f8d43adf636274a0eae` | **PASS** |
| `hexa_mycelith.obj` | `38,907` | `80f90a5e709e8eef785ca49936888f2b3b74f9b2ea350ca544e5007e65a08cf7` | **PASS** |
| `hexa_mycelith_contacts.json` | `3,330` | `ba06e2b63e8dcc4d21ad031cadda506cc36ff0a49b573beabb8989df742a1532` | **PASS** |
| `xeno_harmonic_song.wav` | `172,844` | `3c1f2d6ea2ced8842651abbbd2de91bef8302ec2604dbe2fd18b0a08eec2dcff` | **PASS** |
| `ecosystem_300_digest.hex` | `16` | `cb4b161259d876c6ca50516f592282e51987b4a5eaee79b59b485622f17a4453` | **PASS** |
