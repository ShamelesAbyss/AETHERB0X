# AETHERB0X Worldforge v0.9.0 · Engineering qualification

[Player notes](../../RELEASE_NOTES_v0.9.0.md) · [Field observations](Fieldwork.md) · [Terrain survey and contact sheets](README.md)

This report compares the Android game with Dominion at `759e3a023deab0ccf7d36a97e05ba4529e799cc1`. The integrated source under test was `8b1b9444e876fbc27eeb8bbcb6127155e4de3358`. These revisions identify the game independently of any engine tags.

The merged Windows host passed the default native suite and two separately selected surveys. The earlier Android emulator journeys exercised the UI, saves and map filters at the revisions below. These runs do not establish performance on physical Android hardware or verify a production signing key.

## Integrated Windows host · 8b1b944

The optimized [Android host library](../../android/rust/Cargo.toml) ran **82 tests successfully, 0 failed, 10 ignored** in 106.67 seconds. Two of those ten, `survey_installed_atlas` and `survey_forged_harbors`, then passed together in 47.76 seconds. Eight optional fixtures or longer surveys remained outside those runs. No Android process ran in these tests.

The [Worldforge tests](../../android/rust/src/forge/tests.rs) compared the native preview and created world for all six inhabited geographies at 64 × 64. They checked chart bytes, every cell, the journal and canonical simulation bytes. Separate cases exercised founder rules, empty terrain, blank canvas, malformed requests, a checkpoint with families and wildlife at tick 72, and a completed supply trip between towns without a dry route.

### Restoring 24 inhabited worlds

Each size used the six geographies once, with seed `13762283057876645407` except Wandering Continents, which used `11513014200915312508`. Each checkpoint and full portable replay had to match the source world. Both restored simulations advanced three further ticks and had to agree again.

| Side | Ticks before save | Living wildlife at save | Local payload reopen | Full journal replay |
| ---: | ---: | ---: | ---: | ---: |
| 64 | 240 | 44–103 | 16–21 ms | 550–679 ms |
| 96 | 24 | 128–234 | 36–42 ms | 129–159 ms |
| 128 | 24 | 227–434 | 60–69 ms | 245–277 ms |
| 256 | 8 | 912–1,681 | 249–268 ms | 358–419 ms |

These ranges cover in-memory operations on six different worlds per row. They exclude file I/O, Android startup and rendering. The checks use a host callback that accepts the local payload. Android authentication and storage require a separate journey. The unequal tick counts prevent a direct speed comparison across sizes. Eight ticks at 256 × 256 provide little evidence about long-term stability or animal turnover.

### A crossing with cargo

Eight inhabited 64 × 64 worlds ran for 768 ticks each without player commands. Four saw departures. The other four stayed quiet despite having ports. The tests reopened the first launch in each active world through both save paths.

| Geography | Seed | Launches | Of which migrations | Deliveries | Food delivered | Returns |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Shattered Seas | 3 | 16 | 2 | 14 | 168 | 13 |
| Shattered Seas | 14 | 20 | 3 | 17 | 204 | 16 |
| Shattered Seas | 13762283057876645407 | 53 | 0 | 51 | 612 | 50 |
| Wandering Continents | 1 | 6 | 0 | 6 | 72 | 6 |
| **Total** | | **95** | **5** | **88** | **1,056** | **85** |

Zero departures occurred on Shattered Seas seed 0, Rift Coast 7, Drowned Crown 4 and River Kingdoms 9181. The totals count events through tick 768. A ship can still be away at the cutoff.

For the player example, the integrated chart placed Thrulendel at (32, 5) and Falashaw at (26, 3). The first supply launch was at tick 56. The separate [sailor trace](Fieldwork.md#a-sailor-comes-home) recorded delivery of twelve food at tick 66 and return at tick 76 during harbor development. The integrated trip test follows the same passenger, origin and destination through a positive delivery and return.

### Repeating the native checks

Run from the repository root with a project-specific Cargo target directory and the locked dependencies available locally. The second command selects only the two survey tests.

```sh
cargo test --manifest-path apps/aetherbox/android/rust/Cargo.toml --offline --locked --release --lib -j 2
cargo test --manifest-path apps/aetherbox/android/rust/Cargo.toml --offline --locked --release --lib -j 2 -- forge::tests::survey_ --ignored --nocapture
```

## Earlier observations by revision

### Initial Worldforge · 3abe76d

The [six untouched worlds](Fieldwork.md#six-worlds-left-alone) ran on Windows for 320 ticks each at 64 × 64. All six matched a full replay. Desktop offscreen Vulkan used a GeForce RTX 4070 Laptop GPU. Three camera views left the simulation unchanged at four sampled ticks. No voyages launched. Subsequent harbor work changed founding sites and how courts make contact. For example, the high-seed Shattered Seas world started with **53** wildlife here and **57** in the integrated survey. The two runs cannot be joined into one timeline.

A controlled habitat trial compared two matching untouched runs with 49 accepted Sunbarrow edits on one island at tick zero. No animal commands were issued. All branches began with four Lantern Myceliths on that island. At tick 76 the edited island had zero and the control had five. At tick 160 it was zero versus six, with six still alive elsewhere in the edited world. Energy fell before the local disappearance. The records do not identify the cause of every death.

An Android 15 x86_64 emulator used SwiftShader and a QA-signed application. [Twenty consecutive draws](shuffles.csv) produced twenty different chart hashes. Previous restored the nineteenth chart and facts. A separate cold-launch journey reopened a save at tick 8, recovered from a deliberately damaged disposable cache via replay and reopened a private copy at tick 42. The original portable journal retained its SHA-256 across the trial.

### Hosted QA upgrade · 1305969

The [GitHub Actions journey](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53204649885) upgraded a QA-signed v0.7.0 player from code 8 to a development package at code 9. It recorded 151 seconds of emulator gameplay, checked 35 screenshots and matched the saved journal hash across portrait and wide layouts. This exercise predates a Dominion-to-Worldforge production upgrade.

### Ecology map · f80cbbb

The [Android 15 habitat journey](Fieldwork.md#through-the-canopy) saw 43 living creatures at tick 61 on Caeurth. Resizing the SwiftShader guest from 864 × 1728 to 1024 × 1000 preserved the census and all five habitat totals. Dense isolated 570 of 4,096 cells. A paused contrast change could clear the movement reading in that build. The later fix at `fa3985b` preserves identical samples and includes a JVM regression. The earlier captures document the original trial.

## Compatibility and limits

- The [earlier terrain comparison](same-cells.csv) found zero changed initial cells in 112 checks of the seven historical presets. Its generator baseline was `20880003`. This check addresses terrain only. Native tests also exercised older journal families, rolling continuation and preservation of the portable source.
- New Worldforge journals bind the terrain family to Dominion rules. The integrated tests rejected a simulated pre-harbor `WFG1` disposable cache with a valid checksum and reopened the portable journal exactly. Private anchors have a separate format. A stale disposable cache can require slower replay.
- The [portable journal](../../src/journal.rs) allows at most 8,192 commands and 262,176 bytes. Imported creature cards consume additional space. Worldforge allows up to 65,536 ticks at side 64, 58,254 at 96, 32,768 at 128 and 8,192 at 256. Rolling private copies stay on the installation and cannot be exported.
- Wildlife counts refer to individual Bestiary records. The separate mass scheduler exercise does not measure the resident or animal population in an ordinary game. No physical Fold frame rate, battery, temperature or sustained large-world recovery measurements are available from these tests.
