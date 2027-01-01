# Field maps · development preview

These changes follow [Dominion v0.8.0](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.8.0). The signed build 9 predates these controls.

## Watch a border move

Start a new **Watershed** world, choose size **64**, enter **9181** and leave **Living World** and **Independent civilizations** on. Hold **−** to fit the island. Choose **Map → Kingdoms** and press Play. The crown marks the capital. Tap a flag for local figures and the combined holdings of its kingdom.

**↑** marks a gain of land and **↓** a loss. If the land count holds steady, the arrows show a change in town count. They last for 24 simulation steps after the last observed change. The map excludes maritime influence from land totals. **◆** marks a realm with a disputed claim.

## Read the landscape

[Follow a juvenile shoal through a drought and find a spotted fawn in the meadow](wildlife.md) · Post-Worldforge development preview.

| [Biomes](terrain.png) | [Prayer circles](speakers.png) | [Aethermire](mire.png) |
| --- | --- | --- |
| ![Terrain colors across a wooded island](terrain.png) | ![Four speakers and their followers](speakers.png) | ![Rings identify two separate spills](mire.png) |

**Map → Biomes.** Open **Legend** and tap Woodland to dim the rest of the island. The [nine terrain counts](coverage.png) include 929 woodland tiles across this later 4,096-tile survey. Pause, switch to Kingdoms and return. The counts should be unchanged.

**Map → Religions.** Open **Circles** to find a speaker. To allow divine interventions in a compatible world, choose **Menu → The Pantheon → Awaken**. Gods can bless settlements or summon dangerous creatures. In our run, Caelen Briar led two followers in Willowwash. A tap on the speaker opened the court. Only living local followers count. Circles reset on load. Opening the map leaves the gods asleep if they were quiet.

**Map → Supernatural corruption.** Pause and cast **Weather → Next → Aethermire** on dry ground. Switch to the corruption map and cast on another dry tile. [Our legend](strength.png) counted two intense spills and 4,094 clear tiles. Larger rings mark stronger charge. Run at half speed to follow it downhill. Water can weaken a spill.

These five original Android screenshots came from preview a67b73b on an Android 15 x86_64 emulator at 864 × 1728 with SwiftShader Vulkan. The test build still shows a technical casting confirmation. The later border arrows and changes to resident spacing are separate work.

## Look above the door

| Before spacing | Residents at rest |
| --- | --- |
| ![Several residents standing together in front of one Rivetkin roof](resting.png) | ![The same four residents spaced beside the door](spacing.png) |

Zoom in on a completed home with at least three occupants. Each of the six founding traditions has its own attic silhouette. In close view, groups of two to six stationary residents spread out within the same tile. Walkers keep their paths.

These are matched desktop Vulkan frames from cb3ecca and b7a0305. Both show the same player-founded Rivetkin home on seed 9181 at step 86, with an identical world and journal. Neither the desktop comparison nor the Android software renderer measures phone performance.
