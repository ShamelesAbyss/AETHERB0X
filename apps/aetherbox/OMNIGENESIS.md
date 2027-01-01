# First Light · Operation Omnigenesis

**AETHERB0X Android 0.4.0-dev, build 5** · Local checkpoint on `dev/omnigenesis` · Based on [Living Worlds v0.3.0](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.3.0), commit `db778bf39508f9f8366ff74f40743c07c1aefd48`.

## Start beside the river

Press **Play** and open **Menu → Find & follow**. Choose Brial Briar to travel with a founder. Hold **World** to hide the controls and tap to restore them. Drag to leave the follow camera. Pinch for close inspection or pull back beyond the edge of the continent. A favorite belongs to its local saved slot and stays there when you reopen the world.

In **World → New world**, shuffle a seed or enter 9181 and choose Watershed at 64 × 64. First Light gives three camps a shared valley on this seed. Clear First Light to shape the wilderness yourself. Try lowering a channel with a one-tile brush before placing anyone. The geography is reproducible, including the drainage. The fates of the towns come from the simulation.

**Menu → Chronicle** opens the annals, town records and people. Use **Log** for the detailed event stream. For a sample journal, extract its `.abj`, choose **World → Import world backup as new slot**, then **World → Load saved world**. Several experiments share a seed. Open each after importing so you can tell them apart. Keep original backups. Older releases cannot open the new Watershed preset.

## Explore adoptive families on the kinship branch

In a modern Watershed world, try **Menu → Chronicle → People → Explore families**. Open a founder’s record, choose an adopted child and use **Follow** to find a living relative on the map. The list keeps a favorite at the top even after a loss. Each record shows the resident’s original name, permanent number, town of origin and current home or year of loss. The register includes later generations, even when the first birth has disappeared from the event log.

When the town pays for a birth, one living resident in the same town may welcome the child. Founders qualify immediately. Residents born in the town system qualify after 16 civic years. Anyone away on a journey is ineligible. The town prefers the resident with the fewest past adoptions, then the one nearest its center, then the lowest resident number. With no eligible guardian, the birth stands alone. Names carry no evidence of kinship.

These links describe adoption. Residents have no simulated biological parentage or inherited traits. Reopening a Watershed journal reconstructs the same households from its founding, birth and loss events, including for older recordings of these worlds. Looking at a family spends no resources and adds no save records. See the [three-generation replay and checks](docs/kinship.md).

## Three experiments you can replay

| World | Intervention | Observed result on the host |
| --- | --- | --- |
| Box, seed 7433, 32 × 32 | Settle Verdant at (12, 16) and Stonekin at (19, 16) on the prepared valley map. Leave them alone. | Trade relations opened at tick 8. No shipments completed. Population reached 24 by tick 104. Food ran out in Willowhollow. A supply dispute led to war at 704. All 16 Verdant were gone by 744 and all eight Stonekin by 1048. Six empty homes remained at 8192. |
| Same save at tick 688 | Decree an alliance once. | The war was averted. Willowhollow still lost all 16 people. At tick 1100 Cairnwatch had eight residents and 247 food. The untreated branch had zero people and zero food. The decree did not guarantee a permanent alliance. |
| Watershed, seed 9181, 32 × 32 | Found Sunwash on fertile ground at (12, 13). Wait 8192 ticks. | Three founders, one birth and three harvests yielding 24 food in total. The town still held 59 food and four living residents after 256 civic years. |
| Watershed, seed 9181, 64 × 64 | On an empty map, lower each of eight tiles once, x 20 through 27 on row 22. Add no rain. | All eight tiles were wet at tick 12. At tick 48 they contained 2467 water units versus zero in the matched control. Both journals reopened and continued through tick 49. |

A civic year represents 32 ticks. Year 257 begins after 8192 ticks. These are individually simulated residents. They do not yet age through generations. The two long runs test persistence and survival, with no claim of dynastic succession. The separate 64 × 64 First Light run grew from three camps to four by tick 48.

## What changed

- **Terrain** · `src/terrain/watershed.rs` builds warped continental landforms, mountain spines, temperature, ice, rainfall, drainage basins and streams. The seventh preset has a distinct wire value. The six earlier presets retained their geography across 144 comparisons.
- **Coast and wildlife** · `src/studio_view/ocean.rs` and `src/studio.rs` use depth, nearby shore, time and local conditions to draw shoals, foam, coral, glints and bioluminescence. The moving surface is an artistic approximation. The channel experiment measures the underlying water model. First Light places up to 24 animals from six families on suitable cells.
- **Settlement** · `android/rust/src/landfall.rs` journals founding, expansion and wildlife through player commands. In Watershed, towns spend food to sow viable plots. A living worker must reach the crop to collect it. The growth rules in `src/valley_farms.rs` leave older presets' farm timing alone.
- **Memory** · `src/chronicle.rs` reconstructs history from play and cold replay, outside the save digest. It keeps 20 opening entries, 140 recent entries and up to 32 census samples. The resident favorite is local metadata and does not travel in an exported journal. Camera tracking uses stable living IDs.
- **Android** · The world preview, follow camera, inertial pan, observation mode, scaled map controls, Chronicle and file picker use the existing Android host. Returning from the picker now defers the import until the window and rendering surface are ready. Two separate sample imports were opened in the emulator, including the shortage in year 22.
- **Engine** · [EIDOLITH v0.8.0 ETHELIA](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.8.0) at `e35589df9d6f43b42ec987c7b088bde65bf0afd4` was already integrated. The app retains PROMETHEUS procedural imagery, ETHELIA blueprints and habitats, and the AION/Lumen Vulkan path. The pinned engine and native SDK directories match the release. Android metadata distinguishes this preview. Rust crate metadata remains at the baseline version.

## Build and verification

Run from `apps/aetherbox` with Rust 1.100.1. Choose unused output names for experiments.

```sh
cargo test --release --locked --offline --lib --tests
cargo test --release --locked --offline --manifest-path android/rust/Cargo.toml --lib
cargo test --release --locked --offline --test watershed -- --ignored --nocapture
cargo run --release --locked --offline --example two_valleys -- valleys
cargo run --release --locked --offline --example valley_farm -- 9181 sunwash.abj
cargo run --release --locked --offline --example river_diversion -- river
```

The release-mode suites passed 463 app tests and 47 Android Rust host tests. Six tests were marked ignored in those runs. The terrain diagnostic and desktop film were exercised separately. Six Java suites passed for world slots, local checkpoints, durable pairs, score cues, deferred cues and sound level. The app test suite includes corrupted-save rejection. No whole-engine recertification is implied.

Terrain-only host timing, 100 seeds per side, in milliseconds.

| Tiles | Median | 95th percentile |
| --- | ---: | ---: |
| 32 × 32 | 0.769 | 0.801 |
| 64 × 64 | 3.172 | 5.116 |
| 96 × 96 | 2.920 | 6.805 |
| 128 × 128 | 12.370 | 13.898 |

These timings exclude atlas creation, rendering, simulation and loading. A 32 × 32 two-valley host run took 4.001 seconds for 8192 ticks, with 3.724 seconds for cold replay and checks. The Android creation UI offers 64, 96 and 128. The 32-cell examples are importable experiments.

On Linux use JDK 21, Android SDK platform 35, Build Tools 35.0.0, NDK 27.2.12479018 and the Rust target for the desired ABI. Set `ANDROID_SDK_ROOT` and `JAVA_HOME`. From the repository root, use a fresh output folder per build.

```sh
rustup target add aarch64-linux-android x86_64-linux-android
ANDROID_STATIC_PACKAGE_CHECK=1 ANDROID_ABI=arm64-v8a bash apps/aetherbox/android/build-host.sh /tmp/aetherbox-arm64
ANDROID_STATIC_PACKAGE_CHECK=1 ANDROID_ABI=x86_64 bash apps/aetherbox/android/build-host.sh /tmp/aetherbox-emulator
```

ARM64 is the default. The canonical package remains `com.shamelessabyss.aetherbox`, Android 8.0+ with Vulkan. The unsigned static check is internal. The installable local ARM64 preview was linked with AAPT2's `--rename-manifest-package com.shamelessabyss.aetherbox.preview`, keeping the original fully qualified Java activity and JNI names, then aligned and signed with a development key. Its launcher label is also AETHERB0X. It has separate storage and cannot upgrade the production app. The preview passed APK v2 signature verification, 16 KiB alignment and a 29-export JNI check. Its signing certificate SHA-256 is `f54114864b203424fb351346b275b3ea7621d11d4e50a3a27c92bcdcc0b8cc35`. No key material belongs in the source or evidence. The production signing process and release safeguards remain in force.

### Android journey

The [Vesperwake journey](https://github.com/ShamelesAbyss/Vesperwake/blob/main/tools/river_journey.sh), [emulator workflow](https://github.com/ShamelesAbyss/Vesperwake/blob/main/.github/workflows/river-journey.yml) and its signed upgrade and software Vulkan tests were read-only references. The AETHERB0X [workflow](../../.github/workflows/aetherbox-journey.yml) uses its own Java instrumentation, launcher, gestures, JNI renderer checks and journal assertions.

1. On a manual dispatch with full Git history, build the pinned v0.3.0 player from an archive with just the target ABI adapted. Build the current x86_64 player and separate instrumentation APK. Sign all three with one throwaway test key.
2. Start a fresh named API 35 x86_64 guest with KVM, software Vulkan and no snapshots. Use only an explicit emulator serial. Verify QEMU, guest name, ABI, Android version, feature flags and empty player package state. Never target a personal device.
3. Install build 4 and create a Three Hearths save. Replace it with build 5 without clearing storage. Check the old journal hash, play a new Watershed world, inspect and follow a resident, reshape terrain, save and reopen, then cold-open on a wider display and compare the journal again.
4. Check the Lumen renderer log, screenshots and decodable screen recording. The job retains evidence for seven days. APKs and keys stay out of uploaded artifacts. The manual workflow is committed locally and has not run on GitHub. The full Git bundle retains its required baseline.

### Evidence boundaries

- **Local Android emulator** · Android 15 API 35, AOSP x86_64, SwiftShader Vulkan 1.2. The PowerShell driver ran against a disposable AVD with a private ADB server. Portrait was 864 × 1728, unfolded simulation 1024 × 1000. All four phases passed twice. On the final pass the old save at tick 25 survived the signed upgrade byte for byte. The Watershed save at tick 17 and the favorite survived the display change. One memory sample during play was 36,980 KiB total PSS. The recordings show the earlier successful pass before a file-picker return fix and text corrections. Final-pass screenshots and digests accompany them.
- **Desktop Vulkan** · NVIDIA GeForce RTX 4070 Laptop GPU, offscreen Lumen. The ignored `landfall_film` test emits the Android host atlas and 360 draw packets to a fresh `AETHERBOX_FILM` directory. The native proof renderer's `--film` mode renders those packets at 960 × 960 through tick 90. The 30 fps video is an encoding choice. The river comparison uses CPU previews of the game's draw packets.
- **Physical hardware** · No phone access, external testing service or physical results. ARM64 runtime, GrapheneOS, actual fold transitions, battery, thermal behavior and sustained frame pacing remain unmeasured. The test-key upgrade confirms data continuity for this pair of builds. The production certificate was never used.

## Continue from this checkpoint

1. Preserve the original six preset identities, historical ABJ readers, rollback pairs, the current renderer ABI and the production signing procedure. Keep a fresh branch from this Git checkpoint. Re-run the saved examples and both emulator layouts after any lifecycle or replay change.
2. Prioritize durable rollover before extending long runs. Current replay budgets at 64, 96 and 128 cells per side are 16,384, 7,281 and 4,096 ticks respectively. Test interrupted replacement, a corrupt newest generation and exact continuation before enabling longer timelines.
3. Give residents age, households and succession behind a new replay version. Retain stable identities and make a favorite's descendants discoverable. Broader political systems, full evolutionary diversity, marine societies and large-scale warfare remain open design work.
4. Profile dense settlements and sustained high-speed play. The current examples establish small-world behavior only. Keep emulator and physical measurements separate. No personal phone is required for continued development.
