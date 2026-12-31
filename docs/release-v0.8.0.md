# EIDOLITH v0.8.0 — ETHELIA Release Notes

## The Infinite Bestiary — Hardened Procedural Biodiversity, Emergent Artificial Life & Official Release

**`EIDOLITH v0.8.0 — ETHELIA`** promotes **Operation Ethelia** to official engine release status atop **`v0.7.0 — PROMETHEUS`** (`6851ad796e3737eb67159230f6e91e65a071a9bf`), delivering **Phase I Engineering Hardening** across ecological integrity, lossless genetic serialization, actual IK-solved locomotion validation, independent pure-Rust PNG decoding, portable package integrity verification, expanded 12-artifact clean-room reconstruction, and runtime qualification.

**Core stability & isolation guarantee:** Every `v0.7.0` (PROMETHEUS), `v0.6.0` (AION), `v0.5.0` (NOOSPHERE), `v0.4.0` (LEVIATHAN), `v0.3.0` (INFINITUM), and `v0.2.0` (CONVERGENCE) public C/C++ ABI, save codec, and `nexus.rs` version compatibility constant is preserved unchanged. Android 2D `libeidolith_ffi.a` remains completely isolated (**`HAS_3D_SYMBOLS=0`**, **`HAS_PROMETHEUS_SYMBOLS=0`**, **`HAS_ETHELIA_SYMBOLS=0`**, **`HAS_AION_SYMBOLS=1`**, **`HAS_NOOSPHERE_SYMBOLS=1`**). Downstream applications that do not opt into `eidolith-ethelia` incur **zero dependency, binary-size, initialization, or runtime cost**.

---

## Key Engineering Hardening & Additions in `v0.8.0`

### 1. Ecological Integrity (`src/ecosystem_sim.rs`)
- **Removed all artificial positive population lower floors** (`8.0 / 10.0 / 12.0 / 4.0 / 5.0 / 3.0 / 1.5`). Consumer guilds below `CONSUMER_EXTINCTION_EPS` (`0.5`) undergo genuine extinction to exact **`0.0`** and stay **`0.0`** permanently with zero spontaneous resurrection.
- Added explicit biological recovery mechanisms: finite, depletable `flora_seed_bank` / `fungi_spore_bank` and validated `recolonize_from_neighbor(diet, immigrants, source_region)`.
- Added `EcosystemRegime::{Normal, SevereDrought, CatastrophicCollapse}`, `ExtinctionEvent`, `MigrationEvent`, `oracle_enabled` read-only toggle (verified bit-exact `state_digest()` parity), and `transition_lod` across every `L0 <-> L1 <-> L2 <-> L3` transition conserving integer counts and `identity_vault` named/rare entities.
- Verified with a **5,000-tick `Normal` stress test** (zero extinctions, zero floors, exact LOD & `ORACLE` parity) and a **1,300-tick `CatastrophicCollapse` test** (all guilds hit exact `0.0`, stay `0.0` for 500 restored ticks, recover only via explicit immigration).

### 2. Genetic Integrity & Lossless `ETH1` v2 Codec (`src/blueprint.rs`, `src/error.rs`)
- Added typed `EtheliaError` enum (`Display + std::error::Error`) and checked `try_from_u8` discriminants across `KingdomId`, `BodyPlan`, `DevelopmentalStage`, and `RarityClass`.
- Upgraded `ETH1` binary serialization to **lossless `ETH1` v2 (`228 B` exact, IEEE CRC-32 trailer)** preserving exact IEEE-754 `f32` bits for all 28 numeric genes, exact `u16` categoricals, lineage IDs, generation, parent IDs, `RegionalEnvironment`, `moisture_optimum`, and `AfflictionProfile` wire code.
- Implemented strict **`CreatureBlueprint::from_compact_bytes`** rejecting invalid length, magic, binary/schema version, non-zero reserved bytes, CRC-32 mismatch, invalid discriminants, NaN/Inf, out-of-range environment/gene values, and failed `Genome::validate` checks.
- Implemented **`CreatureBlueprint::recombine_v2`** delegating directly to `eidolith::hereditas::reproduce_sexual` while clarifying honestly that `to_hereditas_u16()` is a **quantized `[0..=1000]` compatibility projection (`0.1%` step per numeric range)**.

### 3. Honest IK Locomotion & SDF Geometry Attachment (`src/locomotion.rs`)
- Fixed pre-IK contact recording: `LimbContact::world_pos` now records the **actual IK-solved foot position (`solved_end`)** rather than the desired target (`desired_pos`).
- Derived segment lengths directly from rest hip-to-foot geometry for bent-knee reachability across all 16 Bauplans, 7 life stages, and extreme proportions/afflictions.
- Fixed serpentine vertebra-spacing bug by applying the lateral undulation wave **before** `solve_fabrik` and re-enforcing exact inter-vertebra spacing (`0.000000` bone stretch across the entire cycle, strict `<= 0.05` limit enforced for all 16 Bauplans with no special-case relaxation).
- Added **`verify_skeleton_geometry_attachment`** confirming actual compiled `OrganismSdf` signed distance `<= 0.06 m` at every solved hip, knee, foot, and spine joint across all **`16 × 7 = 112`** Bauplan × life-stage combinations.

### 4. Independent Pure-Rust PNG Decoder & Package Verifier (`src/png_fast.rs`, `src/foundry.rs`)
- Implemented a **zero-dependency pure-Rust PNG decoder (`decode_rgba_png`)** validating PNG signature, every chunk's IEEE CRC-32, `IHDR` invariants (`8`-bit RGBA, `MAX_PNG_DIM = 4096`, `MAX_PNG_PIXELS = 16,777,216`, `MAX_PNG_INPUT_BYTES = 32 MiB`), zlib header & Adler-32 trailer, full RFC 1951 DEFLATE (`BTYPE = 00` stored, `01` fixed Huffman, `10` dynamic Huffman), zip-bomb output capping, and all 5 PNG row unfilters (`0..=4`).
- Updated `bake_portable_creature_package` to emit lossless `blueprint.eth1` and per-file `files_sha256` digests, and added **`validate_portable_package`** verifying SHA-256 hashes, decoded PNG dimensions/alpha/pixels, Wavefront `.obj` finiteness & 1-based face indices, `contacts.json` structure, and `blueprint.eth1` species match.

### 5. Version Promotion & Expanded Qualification
- Unified `VERSION` and all 6 crates (`eidolith`, `eidolith-horizon`, `eidolith-ffi`, `eidolith-cosmogenesis-3d`, `eidolith-prometheus`, `eidolith-ethelia`) to **`0.8.0`**.
- Updated `ETHELIA_VERSION = "ethelia-0.8.0"`, `PROMETHEUS_VERSION = "prometheus-0.8.0"`, and Android Horizon Lab to `versionCode = 11`, `versionName = "0.8.0-ethelia"`.
- Expanded `demo_reconstruct_ethelia` from 6 to **12 bit-exact SHA-256 artifacts** and added `demo_ascension_benchmarks`.

---

## Verified Benchmarks & Backward Compatibility (`v0.7.0` → `v0.8.0`)

| Metric | `v0.7.0 — PROMETHEUS` | `v0.8.0 — ETHELIA` | Status |
| --- | ---: | ---: | :---: |
| MSVC `renderer-only` `.lib` | `13,505,266 B` (`12.88 MiB`) | **`13,505,232 B`** (`12.88 MiB`) | Zero growth |
| MSVC `minimal-headless` `.lib` | `14,735,858 B` (`14.05 MiB`) | **`14,738,754 B`** (`14.06 MiB`) | `+0.02%` |
| MSVC `full+horizon+cosmo` `.lib` | `20,366,840 B` (`19.42 MiB`) | **`20,367,282 B`** (`19.42 MiB`) | `+0.002%` |
| MSVC 2022 C11/C++17 `/W4 /WX` ABI tests | 7/7 PASS | **7/7 PASS** | Exact ABI parity |
| Android `arm64-v8a` `libeidolith_ffi.a` | `HAS_3D=0, HAS_PROM=0` | **`28,966,528 B`, `HAS_3D=0, HAS_PROM=0, HAS_ETH=0`** | Isolated |
| `eidolith-prometheus` Demo E reconstruction | `7/7` bit-exact | **`7/7` bit-exact (`prometheus-0.8.0`)** | Verified |
| `eidolith-ethelia` validation suite (dbg / rel) | 9/9 | **12/12 (`2.69 s` dbg / `0.97 s` rel)** | Hardened |
| `eidolith-ethelia` reconstruction ledger | `6/6` bit-exact | **`12/12` bit-exact (`ethelia-0.8.0`)** | Verified |
| Million-Seed Experiment (`N = 1,000,000`, `ETH1` v2) | `726,289 org/s` (`102 B`) | **`481,723.8 org/s` (`228 B` lossless + CRC-32, `2.076 s`)** | `0/100,000` dupes |
| `ETH1` v2 encode / decode (`10,000` round-trips) | — | **`266,040 rec/s` / `98,349 rec/s`** | `10,000/10,000` exact |
| `SharedSpeciesTemplate` `48×48` variant speedup | — | **`0.1538 ms` vs `47.032 ms` (`305.8×` faster)** | Verified |
| Portable package bake / validate (`MobileCompact`) | — | **`804.81 ms` / `14.91 ms` (`6/6` files)** | Verified |
| Real IK-solved pin drift (Demos B & C) | `0.000000 px` (pre-IK) | **`0.000000–0.000001 px` (actual `solved_end`)** | Honest |
| Ecosystem `10,000` ticks (`ORACLE` off / on) | — | **`0.635 µs` / `0.800 µs` per tick** | Exact digest parity |

---

## Supported Platforms & Release Artifacts

| Package | Target / Purpose | Status |
| --- | --- | --- |
| `EIDOLITH-SDK-v0.8.0-Windows-x86_64.zip` | MSVC 2022 (`full-simulation,horizon-v2,cosmogenesis-v4`) | Verified `/W4 /WX` |
| `EIDOLITH-SDK-v0.8.0-Linux-x86_64.tar.gz` | Ubuntu 24.04 CI (`-fsanitize=undefined`) | Verified in CI |
| `EIDOLITH-SDK-v0.8.0-Android-arm64.zip` | NDK `27.2.12479018` (`arm64-v8a`, zero 3D/Prometheus/Ethelia symbols) | Cross-compile verified |
| `EIDOLITH-Engine-v0.8.0-Source.zip` | Exact tagged `v0.8.0` source tree | Archive verified |
| `EIDOLITH-Documentation-v0.8.0.zip` | Full docs, galleries, Ethelia/Prometheus archives & handoffs | Archive verified |
| `EIDOLITH-Benchmark-Results-v0.8.0.zip` | Measured `v0.8.0` JSON reports, reconstruction ledgers & logs | Archive verified |
| `RELEASE-MANIFEST-v0.8.0.json` & `SHA256SUMS.txt` | Machine-readable commit, toolchain, sizes & SHA-256 digests | Verified |

---

## Known Limitations & Migration from `v0.7.0 — PROMETHEUS`

- **Physical Pixel 10 Pro Fold (GrapheneOS):** **`UNMEASURED`** (no physical device attached during `v0.8.0` qualification).
- **Android Horizon Lab APK signing (`versionCode = 11`, `"0.8.0-ethelia"`):** **`BLOCKED_EXTERNAL`** (owner-controlled QA keystore password not configured on build host).
- **Offline mobile baking default:** Pre-bake species templates offline (`BakeTier::MobileCompact`) and use `SharedSpeciesTemplate::instantiate_variant` at runtime until physical-device profiling confirms runtime SDF safety.
- **Migration from `v0.7.0`:**
  - Existing C/C++ consumers (`eidolith_ffi.lib` / `libeidolith_ffi.a`) require **zero** code changes; all `v0.2.0`–`v0.7.0` ABIs and save formats are preserved verbatim.
  - Rust consumers opting into `eidolith-ethelia` should update `ETH1` readers/writers from the legacy `102 B` quantized v1 prototype layout to the lossless **`228 B` `ETH1` v2** codec (`to_compact_bytes` / `from_compact_bytes`).
  - Downstream games remain strictly unmodified. See [ETHELIA_V080_RELEASE_HANDOFF.md](../ETHELIA_V080_RELEASE_HANDOFF.md) and [docs/ethelia/DOWNSTREAM_INTEGRATION_GUIDE.md](ethelia/DOWNSTREAM_INTEGRATION_GUIDE.md).
- **Rollback:** Pin back to immutable tag `v0.7.0` (`6851ad796e3737eb67159230f6e91e65a071a9bf`).
