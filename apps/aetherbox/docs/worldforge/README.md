# Worldforge terrain atlas

[Android atlas, wildlife observations and replay checks](Fieldwork.md)

**Six families. Twelve consecutive seeds each.** These are host diagnostics drawn from the terrain cells before any settlers arrive. The colors show water depth, ground, vegetation, snow and vents. The silhouettes reduce the same cells to dry land in cream and water in navy. Neither view measures Android rendering or gameplay.

## The reference worlds

The top row shows Watershed with seed **9181**, then Archipelago and Ring with **13762283057876645407**. The bottom row keeps those seeds and changes the recipes to River Kingdoms, Shattered Seas and Drowned Crown. [See the terrain colors](old-and-new-terrain.png) or [compare the six measurements](reference.csv).

![Two rows of terrain silhouettes. The original nine-island grid and circular lagoon sit above fractured islands and a breached basin.](old-and-new-silhouette.png)

For old recipes, [112 comparisons](same-cells.csv) found zero changed cells against the original generator. That covers seven presets, four sizes and seeds 0, 9181, 13762283057876645407 and 18446744073709551615. This compares all initial terrain fields. Save restoration and simulation continuation require separate tests.

## Browse the 64 × 64 sheets

Each row of pictures reads left to right. The top four are **0–3**, the middle four **4–7**, and the bottom four **8–11**. The generator received those seeds directly. The order is fixed so a difficult start stays in view. Open any sheet to inspect it at full size.

| Terrain | Land and water |
|:---:|:---:|
| **Shattered Seas** · [Full size](ShatteredSeas-64-terrain.png) | [Silhouettes](ShatteredSeas-64-silhouette.png) |
| ![Shattered Seas, seeds 0–11, colored](ShatteredSeas-64-terrain.png) | ![Shattered Seas, seeds 0–11, masks](ShatteredSeas-64-silhouette.png) |
| **Drowned Crown** · [Full size](DrownedCrown-64-terrain.png) | [Silhouettes](DrownedCrown-64-silhouette.png) |
| ![Drowned Crown, seeds 0–11, colored](DrownedCrown-64-terrain.png) | ![Drowned Crown, seeds 0–11, masks](DrownedCrown-64-silhouette.png) |
| **Wandering Continents** · [Full size](WanderingContinents-64-terrain.png) | [Silhouettes](WanderingContinents-64-silhouette.png) |
| ![Wandering Continents, seeds 0–11, colored](WanderingContinents-64-terrain.png) | ![Wandering Continents, seeds 0–11, masks](WanderingContinents-64-silhouette.png) |
| **River Kingdoms** · [Full size](RiverKingdoms-64-terrain.png) | [Silhouettes](RiverKingdoms-64-silhouette.png) |
| ![River Kingdoms, seeds 0–11, colored](RiverKingdoms-64-terrain.png) | ![River Kingdoms, seeds 0–11, masks](RiverKingdoms-64-silhouette.png) |
| **Rift Coast** · [Full size](RiftCoast-64-terrain.png) | [Silhouettes](RiftCoast-64-silhouette.png) |
| ![Rift Coast, seeds 0–11, colored](RiftCoast-64-terrain.png) | ![Rift Coast, seeds 0–11, masks](RiftCoast-64-silhouette.png) |
| **Emberlands** · [Full size](Emberlands-64-terrain.png) | [Silhouettes](Emberlands-64-silhouette.png) |
| ![Emberlands, seeds 0–11, colored](Emberlands-64-terrain.png) | ![Emberlands, seeds 0–11, masks](Emberlands-64-silhouette.png) |

### What the review caught

* **Shattered Seas** merged too many islands in the [first trial](ShatteredSeas-earlier.png). Submerged fractures now separate the blocks. Seed 3 splits 800 dry cells across 20 islands. The tradeoff is short land routes. [Seed 14](ShatteredSeas-64-review-terrain.png), third in the review strip, has the fewest candidate tiles in the whole natural sample and a walk of just 17 steps.
* **Drowned Crown** keeps 502 water cells enclosed in seed 4. In seed 1 the inner water opens to the ocean and just one water cell remains enclosed. A breach can turn an inland sea into a bay.
* **Wandering Continents** can still produce one dominant landmass. Seed 6 puts 99.9% of its land on the largest mass. Seed 10 has eight masses and the largest has only 25.4%.
* **River Kingdoms** has long, branching river corridors, but [snowy seed 74](RiverKingdoms-64-review-terrain.png), third in the strip, leaves just 606 candidate tiles out of 2,437 dry cells. At 256 × 256, rivers still occasionally strand single dry tiles, up to 13 in one map.
* **Rift Coast** can leave land bridges across apparent straits. Seed 6 looks split along a diagonal, yet all the land connects. Seed 7 has six separate masses and ten one-cell crossings.
* **Emberlands** too often filled the frame with [one plateau](Emberlands-earlier.png). A chain of overlapping volcanic shields, submerged faults and collapsed craters now leaves four large islands in seed 0 and a single landmass in seed 6. Both have active vents.

## Measurements

The [raw survey](terrain.csv) contains seeds 0–99 at sides 64, 96, 128 and 256. This gives **2,400 natural maps** plus 400 intentionally identical Blank Canvas controls. Every natural map contained four spaced candidates. The table shows 64 × 64 medians except the final column, which reports the minimum. [All size ranges and medians](summary.csv) are available separately.

| Family | Landmasses | Largest share of land | Enclosed water cells | Walk in steps | Fewest candidate tiles |
|---|---:|---:|---:|---:|---:|
| Shattered Seas | 13 | 24.6% | 5 | 32 | 335 |
| Drowned Crown | 2 | 99.9% | 189.5 | 96.5 | 643 |
| Wandering Continents | 3 | 43.2% | 7 | 59 | 462 |
| River Kingdoms | 1 | 100% | 11 | 120.5 | 606 |
| Rift Coast | 3 | 95.8% | 44 | 99 | 725 |
| Emberlands | 2.5 | 60.1% | 31.5 | 77 | 538 |

The [pair comparison](closest.csv) checked all 118,800 natural pairs of the same family and size under all eight square symmetries. The closest pair still differed in **2,132 of 16,384 cells (13.01%)** after rotating the second map by 180°. The first two maps below are those Emberlands seeds at 128 × 128 in their original orientation. Seed 11 has two major islands and a 152-step walk. Seed 95 has one and a 216-step walk. The remaining three maps show the fewest candidates, smallest main island and largest main island.

![Emberlands review strip showing seeds 11, 95, 28, 66 and 6](Emberlands-128-review-silhouette.png)

No natural pair fell below the 10% difference threshold. This comparison leaves the maps centered and ignores color, terrain height and decoration. An early grid check missed the original Archipelago because the islands varied in area. The revised detector checks alignment of the nine major island centers. It now catches the reference grid. A second check catches the original Ring by measuring variation in the radii of both shores. Neither flagged a natural map. These are checks for specific patterns, and similar-looking maps can still occur.

## Reproduce the survey

From `apps/aetherbox`, run the [survey example](../../examples/worldforge_survey.rs) with a fresh output directory.

```sh
cargo run --locked --offline --release --example worldforge_survey -- OUT
```

The example writes the raw measurements, closest pairs, references, all four sizes of sheets and review strips. The summary aggregates the raw measurements. The separate historical comparison used the original terrain module at `20880003a5a3ee89a8eed6b65946f021209b9587`. This run used the isolated generator and PNG modules with Rust 1.100.1 on Windows. Timings cover host generation only. The compact PNGs preserve the original decompressed scanlines exactly.

* **Geography.** Connectivity follows the four cardinal neighbors. Enclosed water cannot reach the edge. Coast counts dry–wet edges and its ratio divides by the square root of dry area. Sea gap measures water steps between the two largest masses, with −1 when unavailable. A crossing is one wet tile separating distinct masses on opposite sides.
* **Walk.** Two breadth-first sweeps give a lower bound on the diameter of the largest walkable area. The survey excludes water, ice, lava, fire, non-solid cells and elevations over 340 cm.
* **Candidates.** A walkable tile must be at least two cells from the edge with three walkable neighbors, vegetation of at least 100 and a temperature of 0–40°C. The survey accepts up to four such tiles at least eight cardinal steps apart. Founders, wildlife, ships and armies were outside this terrain-only test.
