# Living History · Family records

**Menu → Chronicle → People → Explore families** opens a snapshot of a modern Watershed world. Choose a resident to see their guardian and descendants, including those who have died. **Follow** tracks a living resident by worker ID. **Everyone** returns to the register. A favorite stays at the top even after a loss.

## A move becomes a memory

Choose **Town history** to see who founded a settlement, who reached a new home by sea, who took office or left it vacant, and which households welcomed or lost a resident. Each row gives the settlement, civic year and exact tick. The newest events appear first. Tap a row marked **Open** to meet the person it names.

Choose **Residents**, open a name and tap **Life story**. Here the same events are filtered to that resident, their guardian and their adopted children. A change of leadership gives you a path from the departing leader to the successor, even if they are unrelated. Follow a living resident to see where they are now.

In the three-generation world below, find **Krag Irondelve #6**. His home at the start was Cairnwick. Read his life story to see how Cairnford began, then find **Krag Slate #18** and see who arrived at tick 680. In Hilda Irondelve’s story, look for the year her adopted child Boric was lost. The record stays with the family even after the town’s short event log has moved on.

## Weaving the household cloth

Choose a living resident and **Follow**. Tap **Family trail** above the map, then **Weave**. Each diamond belongs to one person. Every adopted child carries their guardian’s stitches and adds a new one. A resident who crosses the valley keeps the same motif. Each surviving branch can still teach you its pattern after a guardian dies.

Try to finish the cloth in as few visits as possible. A row marked **+2** can fill two empty diamonds with a single visit. Tap the row to follow that relative on the map. Their stitch travels beside their name. Tap **Loom** to see what you recovered. Use the arrows to read the name and history behind a diamond. Long cloths have a slider that reaches every generation.

In the paused three-generation world below, start with Krag Irondelve. See if you can complete five stitches in four visits. Where would you go to recover Krag Slate’s pattern without visiting him?

<details>
<summary>One route through two settlements</summary>

| Follow | Home at tick 680 | Stitches recovered so far |
| --- | --- | ---: |
| Krag Irondelve #6 | Cairnford | 1 of 5 |
| Thorn Slate #22 | Cairnford | 3 of 5 |
| Erik Slate #14 | Cairnreach | 4 of 5 |
| Grun Slate #16 | Cairnford | 5 of 5 |

Thorn’s fir comes with Krag Slate’s swallow and Krag Irondelve’s dawn. Erik and Grun each have a separate stitch. Start with Thorn on a fresh load and you can finish in three visits.

</details>

The loom counts everyone still alive and every ancestor with a living descendant. A new child adds a diamond. If a branch dies out, its final stitches leave the cloth and its names stay in the register. **Cloth complete** means you have recovered every surviving stitch at that moment.

The patterns come from the recorded family tree. The game remembers your visits only while this world stays open in the current activity. Reopening a save rebuilds the same cloth with a fresh challenge. Weaving leaves the town’s decisions, random draws, backups and checkpoints unchanged.

## Replaying three generations

From `apps/aetherbox`, give the example a new directory name. It creates two ordinary ABJ8 backups. Both start from the same recorded First Light opening on seed **9181**, size **64 × 64**, through tick 120.

```sh
cargo run --release --locked --offline -j 2 --example three_generations -- kin-demo
```

1. Import `kin-demo/three-generations.abj` with **World → Import world backup as new slot**. Import leaves the current world open. Choose **World → Load saved world** and open the new Watershed realm. Keep it paused at tick 680, in civic year 22.
2. Open **Menu → Chronicle → People → Explore families**. Select **Krag Irondelve #6**. Find **Thorn Slate #22** under **Grandchild via #18**. Open Thorn’s record and choose the guardian **Krag Slate #18** to walk back up the family.
3. Choose **Everyone** and open **Hilda Irondelve #5**. Her adopted child **Boric Slate #12** still has a record after death. Select any living relative and use **Follow** to find them on the map.
4. Note the first realm’s short ID, then import and load `kin-demo/continuous-expansion.abj`. Both slots show Watershed and seed 9181. Compare Krag Irondelve’s descendants in the two registers. Worker numbers identify individuals within a single history and can refer to different births after the histories diverge.

The three-generation run commits `SetCivicExpansion(false)` after 120 ticks and `SetCivicExpansion(true)` after 640 ticks. The simulation keeps running throughout. The other run leaves expansion on. The example reads both files back and checks the journal bytes, canonical state, Chronicle and family register against the live simulations.

| History at tick 680 | Towns founded | Living | Lost | Adoptions | Grandchildren | ABJ8 bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Expansion paused and resumed | 7 | 21 | 1 | 13 | 1 | 992 |
| Continuous expansion | 12 | 44 | 1 | 14 | 0 | 928 |

The smaller population has the longer family line. Krag Slate was 584 ticks old when Thorn arrived, past the 512-tick threshold for adoption. The continuous run had reached its last birth by tick 384, while every first-generation child was still too young to adopt.

| Resident | Recorded history by tick 680 |
| --- | --- |
| Krag Irondelve #6 | Founder of Cairnwick, now in Cairnford |
| Krag Slate #18 | Born at tick 96, adopted by #6 |
| Thorn Slate #22 | Born at tick 680, adopted by #18 |
| Boric Slate #12 | Adopted by Hilda Irondelve #5, retained after death |

Both histories start with nine founders. The first two adoptions occurred at tick 8. Brial Briar #1 welcomed Syla Briar #10 in Willowwash. The uninterrupted run reached 45 records, 14 adoptions and one loss by tick 384, with no grandchildren through tick 4096.

## Identity and storage

The register records **adoption**. Names and shared addresses never prove a relation. Only a successful birth paid for by the town can create a link. Eligible guardians are living members of the same town who are present and either founders or at least 16 civic years past birth. Fewer prior adoptions, shorter distance to the town center and lower worker ID break ties in that order. A child can have no guardian. Every guardian predates the child, so the links form a forest.

Replaying ABJ8 or ABJ9 reconstructs this history. The register uses no random draws, changes no decisions and adds no journal or checkpoint bytes. A separate history keeps early links after the civic event log rolls over. The bound of 12 towns, three founders per town and at most one birth per town per eight ticks allows 98,340 records over 65,536 ticks.

The timeline keeps the latest 8,192 town events. If any fall outside that window the register reports the count and keeps every recorded family link. A destination appears only after arrival or a new settlement’s successful founding. A vacant office and a death are separate events. There is no assumption that a relative inherits leadership.

The Android reader requests a private ABK2 snapshot only when opened. It carries a name table, 17 bytes per resident and 14 per witnessed event within the 2 MiB transfer limit. The reader still understands earlier ABK1 rows. Neither format is written into a world save.

## Focused checks

Run from `apps/aetherbox` with an external Cargo target directory if desired.

```sh
cargo test --release --locked --offline -j 2 --lib kinship
cargo test --release --locked --offline -j 2 --test omnigenesis_chronicle --test v010_save_compat
cargo test --release --locked --offline -j 2 --manifest-path android/rust/Cargo.toml --lib first_light
javac -encoding UTF-8 -d "$TEMP_CLASSES" android/src/com/shamelessabyss/aetherbox/FamilyBook.java android/tests/FamilyBookTest.java
java -ea -cp "$TEMP_CLASSES" com.shamelessabyss.aetherbox.FamilyBookTest
```

To replay the loom route on a JVM, choose a fresh filename for the native family snapshot. The Rust test creates that file once and rejects an existing path.

```sh
fixture="$TEMP_CLASSES/three-generations.abk"
AETHERBOX_FAMILY_FIXTURE="$fixture" cargo test --release --locked --offline -j 2 \
  --manifest-path android/rust/Cargo.toml --lib kinship_first_light
src=android/src/com/shamelessabyss/aetherbox
javac -encoding UTF-8 -d "$TEMP_CLASSES" "$src/FamilyBook.java" "$src/FamilyTrail.java" \
  "$src/HearthMark.java" "$src/HouseholdCloth.java" "$src/WovenBand.java" android/tests/FamilyTrailTest.java
java -Xmx128m -ea -cp "$TEMP_CLASSES" com.shamelessabyss.aetherbox.FamilyTrailTest "$fixture"
```

This check covers the two towns, a lost guardian, a change of home, a new child and a synthetic 98,340-person line. The Android player journey separately opens the loom from the map and checks that the saved journal stays byte-identical.

Use a temporary class directory for `TEMP_CLASSES`. Cold replay of the two-decision run reproduced the household rows, canonical state and journal bytes. A separate control with family tracking disabled produced the same simulation and save bytes. Three v0.1.0 golden fixtures matched on reopening and after one and eight ticks. The host JVM also decoded snapshots taken directly from the Rust Android host. Android UI and instrumentation sources compiled, and the arm64 JNI syntax check passed. The release and development Rust hosts both reproduced the two 680-tick histories from scratch and re-saved both backups byte for byte.

For a cross-language check, set `AETHERBOX_FAMILY_FIXTURE` to a new scratch file before the Android Rust test and pass the resulting file as the final argument to `FamilyBookTest`. The test refuses to overwrite an existing file. It checks that Java can read Krag’s move and appointment, Boric’s death and Thorn’s adoption from the native replay.

### Household history verification

The Android Rust host produced a 1,096-byte snapshot at tick 680. The JVM reader recovered all 22 resident records and 26 town events. The larger valley had 59 events. Both timelines replayed exactly. The two ABJ8 files retained their original hashes from the earlier family experiment.

| File | SHA-256 |
| --- | --- |
| `three-generations.abj` | `891b3a4a320e9c681a103ba800b1b795e9dc035688cb6ac8d643103176e62603` |
| `continuous-expansion.abj` | `f8bcf6faf3addb8c2f359db3f4c525239f500d2c78c24e12823aa3f6b637a79f` |

A separate controlled loss test removed a town’s leader. A different living resident took office at the next decision. After the remaining residents died, the office became vacant exactly once. The register kept both the departing and incoming worker IDs.

On the Android 15 x86_64 software Vulkan guest, preview `f6a5d16` imported the original backup and displayed both tick-679 records in **Town history** and both relevant **Life story** views. The wide-screen recording followed Thorn from Cairnford to Erik in Cairnreach and returned to Krag Irondelve in Cairnford. The camera returned to exactly the same map crop. The [loom and the map shield](../../../README.md#living-history--v050-in-development) are from preview `23f39c3`. Neither recording measures production phone performance.

## What the original family preview showed

<img align="right" width="270" src="three-generations.png" alt="Krag Irondelve’s Year 22 register shows Krag Slate and grandchild Thorn Slate">

On a fresh offline Android emulator, we opened the system file picker, imported the 992-byte three-generation save and loaded it from a new slot. The world reopened paused at tick 680, with 21 living residents. Under Krag Irondelve’s four descendants we found **Thorn Slate #22 · Grandchild via #18**. We opened Thorn’s record, chose the guardian and followed **Krag Slate #18** on the map.

The side-by-side preview used a temporary QA key on disposable Android 15 x86_64 emulators with software Vulkan. At tick 100, Brial Briar #1 and Syla Briar #10 showed each other in the register. Selecting Syla showed Brial as her guardian and **Follow** moved to Syla. A second run at tick 107 confirmed the same family link and kept the follow label through play and pause.

The first run exposed a welcome prompt that stayed on screen after the world started. In b23a80d, the first Play or successful single step replaces it with a hint about **Find & follow**. We checked the rendered text and its accessibility label. Other status messages survive the change. The feature branch passed 466 app tests, 49 Android host tests and eight JVM suites locally. Four app tests and two host tests remain opt-in. These results cover the development build. The v0.4.0 release contains the underlying worlds and has no family register.

<br clear="all">

### Source history

[e728874](https://github.com/ShamelesAbyss/AETHERB0X/commit/e7288742c908e605859877ceed3c5cd612edd7fe) records births and losses and adds the family browser. [b23a80d](https://github.com/ShamelesAbyss/AETHERB0X/commit/b23a80d401f07cf551fb01aefabd959b3808b622) corrects the opening hint. [3369150](https://github.com/ShamelesAbyss/AETHERB0X/commit/3369150e9189ca09a2adeda2b9a52bcda73deadf) reproduces both worlds. The branch builds on [First Light](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.4.0) and retains its journal format.
