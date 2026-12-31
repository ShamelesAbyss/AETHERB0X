# Operation Ethelia v0.8.0 — Diversity Analysis, Benchmarks & Verification Ledger

**Measured Host Hardware:** Windows 11 `x86_64` · Intel Core i9-14900HX · 32 GiB RAM · RTX 4070 Laptop GPU (8 GiB VRAM, unused — deterministic CPU execution) · `rustc 1.100.1`, `--release`, `CARGO_BUILD_JOBS=6`, `threads=4` batch cap  
**Physical Mobile Device (`Pixel 10 Pro Fold`, GrapheneOS):** **`UNMEASURED`** (no device attached during `v0.8.0` qualification; never extrapolate host throughput to mobile).

---

## 1. Demonstration F — The Million-Seed Experiment (`demo_f_million_seed_report.json`)

Every number below is **measured directly** from evaluating `1,000,000` distinct deterministic organism blueprints (`world_seed = 20261000000`) through bounded 4-thread chunked streaming (`chunk_size = 25,000`) using the **lossless `228`-byte `ETH1` v2 codec with IEEE CRC-32**:

| Metric | Measured Value | Honest Scope Note |
| --- | ---: | --- |
| **Evaluated organism definitions** | **`1,000,000`** | Full `CreatureBlueprint` + `ExpressedOrganism` + `ETH1` v2 + CRC-32 |
| **Stratified visual renders generated** | **`100`** | 10×10 grid rendered at `36×36` in `demo_f_million_seed_dashboard.png` |
| **Elapsed wall-clock time (4 threads)** | **`2.076 s`** | Host CPU only; GPU idle |
| **Measured generation throughput** | **`481,723.8 org/s`** | Excludes SDF raymarching (blueprint + coherence + CRC-32 `ETH1` v2) |
| **Biomechanical validity rate** | **`1,000,000 / 1,000,000` (`100.000%`)** | Finite scale, mass, stride frequency, segment count >= 4 |
| **Sampled exact binary hash duplicates** | **`0 / 100,000`** | Strided FNV-1a 64-bit check over 100,000 full 228-byte `ETH1` v2 records |
| **Deterministic replay spot-check** | **`64 / 64` EXACT** | Re-evaluated strided seeds byte-for-byte identical |
| **Lossless serialized footprint (`ETH1` v2)** | **`228.0 B / organism`** | Exact IEEE-754 `f32` genes + lineage + env + CRC-32 (`217.44 MiB` for 1M) |
| **Folded batch digest** | **`7cd9c7a2aeb4fc59`** | Deterministic across runs |

### Measured Kingdom Distribution (`N = 1,000,000`)
- Verdant Woodlands: `90,882` · Bioluminescent Fungal: `91,189` · Crystalline Caverns: `90,522` · Subterranean Civilizations: `90,490` · Oceanic Abyssal: `91,412` · Celestial Floating: `91,608` · Volcanic Extreme: `90,627` · Corrupted Afflicted: `90,590` · Microfauna Tiny Life: `90,556` · Colossal Legendary: `90,866` · Xenomorphic Unknown: `91,258`.

### Measured Rarity Distribution (Default `DiscoveryTuning`)
- **Common:** `652,747` (`65.27%`) · **Uncommon:** `240,713` (`24.07%`) · **Rare:** `84,695` (`8.47%`) · **Mythic:** `17,812` (`1.78%`) · **Anomaly:** `4,033` (`0.40%`).

---

## 2. Ascension Runtime & Hardening Benchmarks (`ascension_benchmarks.json`)

| Operation | Measured Value | Notes |
| --- | ---: | --- |
| `ETH1` v2 encode (`10,000` records) | **`266,040 rec/s`** | `228 B/rec`, exact IEEE-754 `f32` + CRC-32 |
| `ETH1` v2 decode + strict validate (`10,000` records) | **`98,349 rec/s`** | `10,000 / 10,000` bit-exact round-trip |
| Full 3D SDF raymarch bake (`48×48`, `1×`) | **`47.032 ms`** | Offline host CPU reference |
| `SharedSpeciesTemplate::instantiate_variant` (`48×48`) | **`0.1538 ms`** | **`305.8×` faster** (zero SDF raymarching) |
| Full offline bake (`56×56`, `2×2` SS, Demo G) | **`208.2 ms`** | Variant `0.240 ms` |
| Pure-Rust PNG encode / decode (`48×48`) | **`0.324 ms` / `0.256 ms`** | `1,182 B`, pixel-exact round-trip |
| Portable package bake / validate (`MobileCompact`) | **`804.81 ms` / `14.91 ms`** | `22` frames, `6/6` SHA-256 + PNG + OBJ + ETH1 verified |
| Ecosystem `10,000` ticks (`ORACLE` off / on) | **`0.635 µs` / `0.800 µs` per tick** | Exact `state_digest()` parity |
| `LOD` L2 active vs L0 dormant | **`43` active → `6` buckets + `2` vaulted** | Exact integer count & identity conservation |
| `AEGIS` particle ceilings | `512` / `2048` / `4096` / `8192` | `Efficiency` / `Balanced` / `Performance` / `Overdrive` |

---

## 3. Honest IK Locomotion & Contact-Pin Integrity (Demos B & C)

All contact-pin drift values are now measured on **actual IK-solved foot positions (`solved_end`)**, NOT pre-IK desired targets, and validated across **all `16` Bauplans × `7` life stages** (`verify_skeleton_geometry_attachment <= 0.06 m`):

| Bauplan | Gait Family | Max Pin Drift (`px`) | Ground Pen (`m`) | Bone Stretch | Contrast On / Off | Pass |
| --- | --- | ---: | ---: | ---: | ---: | :---: |
| Hexa-Mycelith (Demo B) | Hexapod Tripod (6-leg) | `0.000001` | `0.000000` | `0.000000` | — | **PASS** |
| Cervid Quadruped | Quadruped Trot (4-leg) | `0.000001` | `0.000000` | `0.000000` | `10.42` / `10.42` | **PASS** |
| Hexapod Arthropod | Hexapod Tripod (6-leg) | `0.000000` | `0.000000` | `0.000000` | `10.05` / `10.05` | **PASS** |
| Octopod Arachnid | Octopod Wave (8-leg) | `0.000001` | `0.000000` | `0.000000` | `8.64` / `8.64` | **PASS** |
| Serpentine Segmented | Serpentine FABRIK | `0.000000` | `0.000000` | `0.000000` | `6.50` / `7.54` | **PASS** |
| Avian Winged | Winged Flight | `0.000000` | `0.000000` | `0.000000` | `11.27` / `11.27` | **PASS** |
| Aerostat Medusa | Jet-Pulse + Tentacles | `0.000000` | `0.000000` | `0.000000` | `6.21` / `8.04` | **PASS** |

---

## 4. Living Ecosystem (Zero Artificial Floors — Demo D)

- **1,200-tick Living Terrarium (`Normal` regime):** Exact LOD fold/unfold conservation verified; digest **`e95d43f1b4273b7a`**; trust outcomes: *Curious* → **`Trusted Companion`**, *Shy/Cautious* → **`Curious/Peeking`**.
- **5,000-tick Stress Test (`ethelia_validation`):** Zero artificial positive floors; all 6 consumer guilds oscillate cleanly without extinction, exact `L0 <-> L1 <-> L2 <-> L3` count & named-identity conservation, bit-exact `ORACLE` disabled == enabled parity.
- **Catastrophic Collapse Test (`ethelia_validation`):** All producers, seed/spore banks, and consumers collapse to exact **`0.0`**, stay **`0.0`** through `500` restored ticks (zero spontaneous resurrection), and recover only via explicit `recolonize_from_neighbor`.
- **Note on Predator Saturation:** In Demo D's `Normal` regime under abundant herbivore prey, the predator population reaches its upper carrying capacity ceiling (`24.0`).

---

## 5. Bit-Exact Reconstruction SHA-256 Ledger (`ethelia_reconstruction_report.json`, 12/12 PASS)

| Artifact | Bytes | SHA-256 | Exact Match |
| --- | ---: | --- | :---: |
| `hexa_mycelith_blueprint.json` | `635` | `97b7b4feb0a48939e823690139c49096819e739deafcba67e042435056b5d5cb` | **PASS** |
| `hexa_mycelith_blueprint.eth1` | `228` | `14f43cced84c1072c78952584b362dc4f3e85619d8cb1f401801cc3d2267bd8f` | **PASS** |
| `hexa_mycelith_walk_02_glow_on.png` | `1,250` | `0580755509a4bcdd0f89e9d3d977882dc18412e7620e5325aedbc9e28fe85155` | **PASS** |
| `hexa_mycelith_walk_02_glow_off.png` | `1,261` | `c06be303a7115310a9ee9eacf9b6967a2a7fee1df1bad7799ad7f9bfa7c35989` | **PASS** |
| `hexa_mycelith.obj` | `35,603` | `a2a10ee9200410aa2aa70bf3dc64c7da933d0810f890f1e7af7fbe76a2b2744a` | **PASS** |
| `hexa_mycelith_contacts.json` | `3,330` | `a4f8cb1a0ed2468e209791219e4d827e7832e483bd30384258a1772deaeb44f3` | **PASS** |
| `verdant_cervid_elder.png` | `1,293` | `74b64b4697116b7e6532d17a354e0b1a03263533375160202e20f60a8605b2b8` | **PASS** |
| `hexa_mycelith_template_variant.png` | `845` | `6066cb1013669c71efceab9d8ecba19cf020561337b305bbfa4b14a3c1368bef` | **PASS** |
| `xeno_harmonic_song.wav` | `172,844` | `3c1f2d6ea2ced8842651abbbd2de91bef8302ec2604dbe2fd18b0a08eec2dcff` | **PASS** |
| `parallel_batch_64_eth1.bin` | `14,592` | `eef639fc64cace6d475f0e249d71fee8a3a1feda117f3f96f6c527f10b687cd7` | **PASS** |
| `ecosystem_500_digest.hex` | `16` | `f14d01d2e181f94b4fad0cf51aced1d2913007c8a31cfa3536c9ff55f67eae5b` | **PASS** |
| `cortex_mnemosyne_trust.txt` | `160` | `8e30f2c86036c20fddf81285ca46ac51099cc2a11a115d0513fe0a5fb7bbe85d` | **PASS** |
