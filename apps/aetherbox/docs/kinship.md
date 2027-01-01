# First Light family records

**Menu → Chronicle → People → Explore families** opens a snapshot of a modern Watershed world. Choose a resident to see their guardian and descendants, including those who have died. **Follow** tracks a living resident by worker ID. **Everyone** returns to the register. A favorite stays at the top even after a loss.

## Replaying three generations

The Android host test starts First Light at seed **9181**, size **64 × 64**. It commits `SetCivicExpansion(false)` after 120 ticks and `SetCivicExpansion(true)` after 640 ticks. All other changes follow from the simulation.

| Resident | Recorded history by tick 680 |
| --- | --- |
| Krag Irondelve #6 | Founder of Cairnwick, now in Cairnford |
| Krag Slate #18 | Born at tick 96, adopted by #6 |
| Thorn Slate #22 | Born at tick 680, adopted by #18 |
| Boric Slate #12 | Adopted by Hilda Irondelve #5, retained after death |

With expansion left on, the same seed produced nine founders at tick zero and ten adoptions by tick 96. The first two adoptions occurred at tick 8. Brial Briar #1 welcomed Syla Briar #10 in Willowwash. The uninterrupted run reached 45 records, 14 adoptions and one loss by tick 384, with no grandchildren through tick 4096. The timings of new settlements and births matter.

## Identity and storage

The register records **adoption**. Names and shared addresses never prove a relation. Only a successful birth paid for by the town can create a link. Eligible guardians are living members of the same town who are present and either founders or at least 16 civic years past birth. Fewer prior adoptions, shorter distance to the town center and lower worker ID break ties in that order. A child can have no guardian. Every guardian predates the child, so the links form a forest.

Replaying ABJ8 or ABJ9 reconstructs this history. The register uses no random draws, changes no decisions and adds no journal or checkpoint bytes. A separate history keeps early links after the civic event log rolls over. The bound of 12 towns, three founders per town and at most one birth per town per eight ticks allows 98,340 records over 65,536 ticks. The Android reader only requests the private ABK1 snapshot when opened. It uses a name table and 17 bytes per resident under the 2 MiB transfer limit.

## Focused checks

Run from `apps/aetherbox` with an external Cargo target directory if desired.

```sh
cargo test --release --locked --offline -j 2 --lib kinship
cargo test --release --locked --offline -j 2 --test omnigenesis_chronicle --test v010_save_compat
cargo test --release --locked --offline -j 2 --manifest-path android/rust/Cargo.toml --lib first_light
javac -encoding UTF-8 -d "$TEMP_CLASSES" android/src/com/shamelessabyss/aetherbox/FamilyBook.java android/tests/FamilyBookTest.java
java -ea -cp "$TEMP_CLASSES" com.shamelessabyss.aetherbox.FamilyBookTest
```

Use a temporary class directory for `TEMP_CLASSES`. Cold replay of the two-decision run reproduced the household rows, canonical state and journal bytes. A separate control with family tracking disabled produced the same simulation and save bytes. Three v0.1.0 golden fixtures matched on reopening and after one and eight ticks. The host JVM also decoded snapshots taken directly from the Rust Android host. Android UI and instrumentation sources compiled, and the arm64 JNI syntax check passed. The on-device journey remains unrun on this branch.
