# AETHERB0X qualification ledger (internal, not released)

EIDOLITH input: immutable v0.8.0 ETHELIA, `e35589df9d6f43b42ec987c7b088bde65bf0afd4`.
The application lives under this opt-in directory; existing engine sources,
public C headers, native targets, Android sample scripts, and existing save
codecs have not changed. The Android application's own host archive links opt-in
modules; it is distinct from the stock Android SDK archive.

| Scope | Current evidence | Still not established |
|---|---|---|
| 1 • Foundation/world | Six alternate top-down layouts based on WorldForge lattice; NEXUS/CHRONOS tick ownership; closed ENTROPY grid; ATLAS edits; CHROMA-seeded conservative canopy substrate changes; actual VI strata survey and VII strip cache; identical repeated 1,000-tick host outputs. | Live WSI, cross-platform float bake parity, full requested biome/disaster inventory. |
| 2 • Bestiary/visuals | Original model-derived atlas, actual LUMEN draw/readback and texture ablation on software Vulkan; real ETHELIA spawns, offspring, life stages, actual wetland disruption and extinction, portable cards. Alternate real 10,000-actor game mode and ABJ1 replay reproduced whole-world bytes with LOD commands. | Full unrestricted live taxonomy generator, device load/thermal/LOD visual qualification. The procedural survey specimens outside the six game templates are recipes, not live actors. |
| 3 • Kingdoms/combat | Four baselines plus eligible Lantern Kin charters; actual finite harvest and paid workshop upgrades; real treaty/war and contact checks; naval migration counts the same existing resident, and native articulated calamities use EIDOLITH projectile contacts. | Full naval warfare, broader culture/technology tree and identity/animation polish. |
| 4 • Powers/UI | Ten independently configured environmental ages, functional procedural six-tab HUD, real brushes/directions/shapes, first destruction tools, typed trait edits and magical states, native boss possession. | Every long-tail power in the master directive and consistent interaction parity across hosts. |
| 5 • Audio/reporting | Original procedural SONORA and trust-weighted Ethelia audio; actual cues are generated from accepted world events; CPU PNG output verified independently; bounded read-only ORACLE reports with honest missing values. | Physical-device playback and graceful long sustained use on-device. |
| 6 • Integrated verification | Six upstream crate default test suites previously passed (297 tests); stock ARM64 archive binaries verified no 3D/Prometheus/ETHELIA symbols; app tests and independent replay; arm64 package static checks (JDK/NDK/AAPT2/16 KiB). | A single exact-source pass of all mandatory gates plus final live device proof, distribution/signing, and a qualified release. |

## Repeat the checks

See [the native host guide](native/README.md) and [Android host guide](android/README.md)
for the currently supported entry points. Run the opt-in app gates from an existing
EIDOLITH checkout with a matching offline Rust toolchain. Do not claim physical
Fold, panel scanout or GPU performance from a headless benchmark.

```sh
cargo check --manifest-path apps/aetherbox/Cargo.toml --locked --offline
cargo test --manifest-path apps/aetherbox/Cargo.toml --locked --offline
cargo clippy --manifest-path apps/aetherbox/Cargo.toml --locked --offline --all-targets -- -D warnings
bash apps/aetherbox/tools/qualify.sh --help
```

The actual host protocol smoke test drives the real app process: atlas, HUD draw
packets, two civilizations, creature spawn/trait/affliction, native Ward hit,
climate change, audio, ORACLE, and cold rejection/reopen. The independent replay
case compares complete files, not a displayed FPS/clock or a single state hash.
