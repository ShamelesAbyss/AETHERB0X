# The warning at Cairnhold

**Pandæmonium preview · Native simulation on Windows · Gameplay revision 20606a4**

In one world, a council ignored a warning. In another, a witness persuaded the ruler to seize a circle’s pages. The simulation chose both outcomes.

## Three trails to follow

**Watershed 584 · The Hollow Seed.** At tick 44 Thorn Irondelve prayed after a flood in Cairnhold. Aelath stayed silent. At tick 72 Thorn found the name Vehdren the Hollow Seed beneath an old prayer. By tick 88 four other citizens were ready to help. Orin Quarryman spoke up. Krag Irondelve dismissed the warning and Flintskitter emerged at tick 104. Much later the same town faced a second creature.

**Watershed 9182 · A confiscation.** Brak Soot gathered five followers in Ashford at tick 216. Ashk Soot spoke before the council, and at tick 232 Varn Kiln seized the pages. The group scattered. Elsewhere, a different town had already suffered a breach. Look for a trace of lingering resentment if the group reforms.

**Watershed 1003 · A change of heart.** Durn Soot’s circle attracted seven followers. Sixteen ticks after the warning, Durn abandoned the rite. No creature broke through.

## What the eight worlds did

| Seed | Residents at 640 | Towns | Warnings | Creatures summoned | Public objections | Reconciliations |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 9181 | 2,107 | 69 | 0 | 0 | 0 | 0 |
| 7433 | 2,509 | 78 | 0 | 0 | 0 | 0 |
| 584 | 2,545 | 67 | 2 | 2 | 2 | 0 |
| 42 | 1,946 | 64 | 0 | 0 | 0 | 0 |
| 1003 | 2,037 | 57 | 1 | 0 | 0 | 1 |
| 2106 | 2,372 | 68 | 1 | 1 | 1 | 0 |
| 9182 | 1,861 | 61 | 3 | 1 | 2 | 0 |
| 2201 | 1,810 | 46 | 2 | 2 | 0 | 0 |

Each trial used the Android host’s new-world and action interfaces with ordinary councils, automatic founding, Watershed and side 64. The only additional instruction was to awaken the Pantheon at tick zero. After 640 steps, each journal was reopened. All eight journals and all eight full world snapshots matched their original bytes. These were native trials, separate from the Android emulator and physical hardware.

The choice of worlds is a small fixed sample. Counts describe what happened in that sample. In an earlier experiment the same seeds produced warnings without a single breach. Large towns competed for the next turn, and an unrelated blessing could silence another town’s ritual. The revised model reserves separate meetings for urgent petitions and allows a new breach only after 192 ticks. A warning gives the player at least twelve ticks to respond. Local beliefs and petitions reset when a session ends. Actual powers and creature summons are recorded in the world.

Run from the repository root with Rust and an isolated build directory.

```sh
cargo test --locked --offline --manifest-path apps/aetherbox/android/rust/Cargo.toml --lib unanswered_petitions_in_ordinary_living_worlds -- --ignored --nocapture
```

## Selected records from the player

The account shows the most recent entry first, so a decision and its consequences can share a tick. The report below keeps that ordering within a tick.

- **9181 · 460** After 3 unanswered petitions, Emra Ember found the name of Araweth the Hollow Seed beneath a prayer to Aelanis in Ashhollow.
- **7433 · 200** After 2 unanswered petitions, Ivar Barrow found the name of Morooath the Hollow Seed beneath a prayer to Aelevra in Sunvale.
- **584 · 72** After one unanswered petition, Thorn Irondelve found the name of Vehdren the Hollow Seed beneath a prayer to Aelath in Cairnhold.
- **584 · 88** Thorn Irondelve gathered 4 followers in Cairnhold. A forbidden rite for Vehdren the Hollow Seed is forming. Peace, food or a stocked fort can turn them back.
- **584 · 104** Flintskitter emerged in Cairnhold after Thorn Irondelve broke the seal of Vehdren the Hollow Seed.
- **584 · 104** Krag Irondelve dismissed Orin Quarryman’s warning about Vehdren the Hollow Seed in Cairnhold.
- **584 · 544** After one unanswered petition, Dagna Bolder found the name of Vathweth the Breath Below beneath a prayer to Ythoryn in Cairnhold.
- **584 · 560** Dagna Bolder gathered 4 followers in Cairnhold. A forbidden rite for Vathweth the Breath Below is forming. Peace, food or a stocked fort can turn them back.
- **584 · 576** Cindercoil emerged in Cairnhold after Dagna Bolder broke the seal of Vathweth the Breath Below.
- **584 · 576** Krag Irondelve dismissed Orin Quarryman’s warning about Vathweth the Breath Below in Cairnhold.
- **42 · 104** After one unanswered petition, Hana Millwright found the name of Morolyr the Hollow Seed beneath a prayer to Moreith in Sunhold.
- **1003 · 352** After 2 unanswered petitions, Durn Soot found the name of Vehoath the Hollow Seed beneath a prayer to Nimeith in Ashhold.
- **1003 · 552** Durn Soot gathered 7 followers in Ashhold. A forbidden rite for Vehoath the Hollow Seed is forming. Peace, food or a stocked fort can turn them back.
- **1003 · 568** Durn Soot abandoned the rite. The circle in Ashhold reconciled.
- **2106 · 132** After one unanswered petition, Lina Alder found the name of Arakesh the Breath Below beneath a prayer to Veleith in Sunvale.
- **2106 · 144** Lina Alder gathered 2 followers in Sunvale. A forbidden rite for Arakesh the Breath Below is forming. Peace, food or a stocked fort can turn them back.
- **2106 · 160** Flintskitter emerged in Sunvale after Lina Alder broke the seal of Arakesh the Breath Below.
- **2106 · 160** Garrin Millwright dismissed Lina Vane’s warning about Arakesh the Breath Below in Sunvale.
- **9182 · 40** After one unanswered petition, Brial Briar found the name of Vathoath the Hollow Seed beneath a prayer to Ytheith in Willowwick.
- **9182 · 44** After one unanswered petition, Orin Irondelve found the name of Arasenn the Hollow Seed beneath a prayer to Ytheith in Cairnstead.
- **9182 · 72** Brial Briar gathered 4 followers in Willowwick. A forbidden rite for Vathoath the Hollow Seed is forming. Peace, food or a stocked fort can turn them back.
- **9182 · 76** Orin Irondelve gathered 5 followers in Cairnstead. A forbidden rite for Arasenn the Hollow Seed is forming. Peace, food or a stocked fort can turn them back.
- **9182 · 88** Flintskitter emerged in Willowwick after Brial Briar broke the seal of Vathoath the Hollow Seed.
- **9182 · 96** The last breach left the seal cold. Orin Irondelve could not call Arasenn the Hollow Seed into Cairnstead.
- **9182 · 96** Krag Irondelve dismissed Dagna Quarryman’s warning about Arasenn the Hollow Seed in Cairnstead.
- **9182 · 132** After one unanswered petition, Lina Millwright found the name of Morodren the Breath Below beneath a prayer to Veliel in Sunhollow.
- **9182 · 200** After 2 unanswered petitions, Brak Soot found the name of Elunhess the Hollow Seed beneath a prayer to Ytheith in Ashford.
- **9182 · 216** Brak Soot gathered 5 followers in Ashford. A forbidden rite for Elunhess the Hollow Seed is forming. Peace, food or a stocked fort can turn them back.
- **9182 · 232** Ashk Soot spoke out in Ashford. Varn Kiln seized Brak Soot’s pages. The circle scattered, but the anger remains.
- **9182 · 380** After one unanswered petition, Krag Deepcut found the name of Vehoath the Breath Below beneath a prayer to Veliel in Cairnwick.
- **2201 · 172** After one unanswered petition, Thorn Irondelve found the name of Morosenn the Breath Below beneath a prayer to Ithevra in Cairnhold.
- **2201 · 184** Thorn Irondelve gathered 3 followers in Cairnhold. A forbidden rite for Morosenn the Breath Below is forming. Peace, food or a stocked fort can turn them back.
- **2201 · 200** Flintskitter emerged in Cairnhold after Thorn Irondelve broke the seal of Morosenn the Breath Below.
- **2201 · 616** Thorn Irondelve gathered 7 followers in Cairnhold. A forbidden rite for Morosenn the Breath Below is forming. Peace, food or a stocked fort can turn them back.
- **2201 · 632** Flintskitter emerged in Cairnhold after Thorn Irondelve broke the seal of Morosenn the Breath Below.

**AETHERB0X · EIDOLITH · Shameless Abyss**
