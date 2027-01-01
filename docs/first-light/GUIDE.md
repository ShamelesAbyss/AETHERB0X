# First Light • Field guide

[Return to AETHERB0X](../../README.md) · [How these worlds were tested](../../apps/aetherbox/OMNIGENESIS.md) · [First Light downloads](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.4.0)

[Open the offline guide](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.4.0/First-Light.html) · [Get the eleven .abj worlds](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.4.0/Playable-worlds.zip)

**Start with one life.** Open **World → New world**, choose Watershed, enter **9181** at **64 × 64** and leave First Light checked. Press **Play**. In **Menu → Find & follow**, choose **Brial Briar**. A flag marks Brial's home. Watch which side of the stream the first houses go up on.

| To do this | Try this |
| --- | --- |
| Explore on foot | Pinch closer, then drag to release the follow camera. Use Inspect when you want to pan without painting. |
| Watch the whole valley | Tap World to fit. Hold World to hide controls. Tap once to bring them back. |
| Catch up after a long run | Open Menu → Chronicle. Compare town stores with the sequence of harvests, births and losses. |
| Watch one life across sessions | Set a favorite, then save the world. One bookmark stays with each local slot. |
| Revisit a decision | Extract an .abj file from Playable-worlds.zip. Use World → Import world backup as new slot, then World → Load saved world. Import one branch at a time when the seeds match. |

## The last meal

Open **valley-0688.abj**. There are 24 people in the valley and one town has no food. Pause. Look at both towns in the Chronicle before choosing who to help.

Try three branches. Let the first play without interference. In the second, start with **alliance-0688.abj**, which already contains one decree. In the third, return to the original save and try changing the food supply.

<details>
<summary>What happened in the two measured branches?</summary>

| Tick | Left alone | Alliance at tick 688 |
| ---: | --- | --- |
| 688 | 16 Verdant, 8 Stonekin | 16 Verdant, 8 Stonekin |
| 704 | War over supplies | No war |
| 744 | 8 Stonekin, 137 food | 8 Stonekin, 171 food |
| 1048 | Empty valley | 8 Stonekin, 232 food |
| 1100 | Empty valley | 8 Stonekin, 247 food |

Willowhollow starved either way. A single act of diplomacy changed Cairnwatch's chances without solving its neighbor's shortage. This is an observation from one reproducible world.

</details>

## Cut through the bank

Start from **river-before.abj** or create Watershed **9181** at **64 × 64** with First Light off. Pause and lower one tile at a time on row **22**, from column **20** through **27** inclusive. Leave the weather alone.

<details>
<summary>Compare with the unedited bank at tick 48</summary>

The channel wetted from both ends. Three tiles held water at tick 1, five at tick 4 and eight at tick 12. At tick 48 every cut tile reached at least 160 water units, with 2,467 in total. All eight comparison tiles stayed dry. Open **river-untouched.abj** and **river-diverted.abj** to compare the shores.

</details>

## Count the empty roofs

**valley-8192.abj** and **sunwash-8192.abj** both begin year 257. One world has six roofs and no residents. In the other, three founders and a child still have 59 food between them. Read the first entries and the last entries of the Chronicle side by side. A civic year lasts 32 ticks. The game does not yet model aging across generations.

The offline **First-Light.html** companion includes a draggable river comparison, a choice between the two political histories and individual journals. Open the downloaded HTML in a browser. It needs no account or network after download.
