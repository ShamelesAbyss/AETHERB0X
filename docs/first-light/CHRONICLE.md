# AETHERB0X • Development chronicle

[First Light field guide](GUIDE.md) · [Technical checkpoint](../../apps/aetherbox/OMNIGENESIS.md) · [Version history](../../CHANGELOG.md)

## The town the peace treaty saved

At tick 8, Willowhollow and Cairnwatch opened trade relations. No shipment arrived. That distinction became important at tick 688, when Willowhollow had sixteen people and an empty pantry. Seven tiles away, eight Stonekin shared 174 food.

We kept a copy of that world. In the first run the camps fought over supplies. Willowhollow fell silent by tick 744 and Cairnwatch by tick 1048. After 256 civic years, the two clusters of houses were still visible.

The second run started from the same journal with a single alliance decree. It prevented the war. It never produced a meal for the sixteen Verdant. At tick 1100, however, every Stonekin was alive and their town held 247 food. **The village that survived was the one that already had food.**

That is why the field guide includes the moment *before* the choice as a playable save. The next experiment belongs to the player.

## How the valley took shape

| Milestone | What changed | What survived the change |
| --- | --- | --- |
| [Living Worlds · db778bf](https://github.com/ShamelesAbyss/AETHERB0X/commit/db778bf39508f9f8366ff74f40743c07c1aefd48) | Native weather brushes, creature close-ups, construction stages and snapshots | Original app identity and player journal readers |
| [dev/omnigenesis · f27a3ae](https://github.com/ShamelesAbyss/AETHERB0X/commit/f27a3aef9a73835659c6507e9c067909095c2729) | Watershed, First Light, autonomous farms, coastal art, follow camera, Chronicle and a replay laboratory | All six established terrain recipes and the pinned engine |
| [release/v0.4.0 · 45c3123](https://github.com/ShamelesAbyss/AETHERB0X/commit/45c3123c300b892bdccb7ee913f1fba9d2eb0f07) | Build 5, reproducible ARM64 packaging, signed test-pair installation and hosted Android journeys | ARM64 release architecture, production application ID and separate local signer |
| [Integration · PR #5](https://github.com/ShamelesAbyss/AETHERB0X/pull/5) | Source review, Android and engine checks, release documentation and evidence | Full ancestry from the four earlier Android releases |

### What testing changed

- An extreme pinch could move a specimen away from the fingers. The camera now uses the same bounds for zoom and touch anchoring. A regression test checks that the gesture cannot accidentally paint.
- Returning from the Android file picker could resume the game before the surface was ready. Import now waits for the window and the native surface. We opened the prewar valley, checked the year 22 shortage, and imported the river into a second slot.
- The river comparison began as an eight-cell experiment. At tick 48, every lowered tile held water and every untouched comparison tile was dry. Reloading and stepping both journals produced the same state as uninterrupted play.
- Early trials of the camera and wider layout exposed how easily the map could get lost behind controls. Observation mode and a compact follow view leave the world visible while people move.

### The release run

[First Light v0.4.0](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.4.0) ships build 5. Two clean builds produced the same unsigned APK. After production signing, all ten entries still matched. The v2 and v3 signatures use the same certificate as Living Worlds. The twelve published assets were downloaded and verified before the release became the latest stable version.

The first hosted Android run reached Save but timed out before the cold reopen finished. We separated the time limits for video and gameplay, reduced the portrait size to the tested 864 × 1728 and allowed the resident dialog to settle. The second runner lacked room for the default virtual disk. The emulator now uses a 3 GiB data partition. The [final Android checks](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53093257117) and [hosted engine checks](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53093257109) passed. In the last local Android run, the signed QA update retained the tick 26 journal byte for byte. A second journal, saved at tick 16, survived the wider display with the favorite intact.

### Beyond First Light · A smaller population had the longer family line

The [kinship experiment](../../apps/aetherbox/docs/kinship.md) begins after the First Light release. It records an adoption only when a town pays for a birth and an eligible resident is there to welcome the child. The world journal already has the history needed to reconstruct these moments.

Two versions of seed 9181 shared their first 120 ticks. With continuous expansion, twelve settlements held 44 people by tick 680. There were no grandchildren. When settlement expansion paused from tick 120 to 640, the seven towns held 21 people. In that smaller world, Krag Irondelve #6 had welcomed Krag Slate #18. At tick 680, Krag Slate welcomed Thorn Slate #22.

The difference was timing. The last birth in the larger world came at tick 384. Nobody born in the valley had yet reached the age of 16 civic years required to adopt. In the smaller world, Krag Slate was 584 ticks old when Thorn arrived. Those extra seasons let a second generation become guardians. Both histories are reproducible from the same starting journal.

The next question is whether a household can carry a town’s memory through a change of leadership. Natural aging, biological inheritance and succession remain open work.
