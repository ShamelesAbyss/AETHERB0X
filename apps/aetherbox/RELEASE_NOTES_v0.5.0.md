# AETHERB0X v0.5.0 — Living History

**Android · ARM64 · Vulkan · Build 6**

In Year 22, Erik Slate founded Cairnreach. One tick later his sibling Krag adopted Thorn. The towns were now miles apart, but both still carried the same family's Dawn pattern. Living History lets you follow that connection back to the people who made it.

## What changed since First Light

- **Family records.** The People register connects guardians, adopted children and grandchildren. Choose a resident to follow their current life or read the last recorded chapter of someone who died.
- **Town history.** Trace founding, settlement changes and succession. A new town can take a family's customs across the map. Losing a carrier can end a local branch.
- **Family trail.** Select a living person in the register and follow them on the map. Use the trail to revisit relatives in other settlements. The name in the status bar identifies the selected resident when several share a tile.
- **Weave.** Each person contributes a stitch and the patterns passed down by guardians. Visit relatives to complete the cloth. The cloth represents adoption and shared history. Visiting people leaves their decisions and supplies unchanged.
- **Wide Android layouts.** The same saved world can be followed across portrait and wide layouts. The Chronicle and family trail remain available after reopening.

## Find Thorn's story

1. Start from the Three Generations demonstration world. If importing a backup, choose **World → Import world backup as new slot**, then **Load saved world**. Keep the original backup.
2. Pause in Year 22. Open **Menu → Chronicle → People → Explore families**. Look for the founding at tick 679 and the adoption at 680.
3. Open Krag Irondelve, resident 6. Select Thorn Slate, resident 22. Choose **Follow → Family trail → Weave**.
4. Try visiting Thorn, Erik and Grun. Look at the names of the towns where the Dawn pattern survives. Compare the second valley, where expansion continued without a pause.

## Compatibility and limits

The official package is `com.shamelessabyss.aetherbox`. It requires Android 8.0 or later, ARM64 and Vulkan. Export favorite worlds before updating. Keep the installed game and its data intact if Android reports a conflict. The separate Loom Preview has its own storage and test certificate.

Reopening a world resets the weaving challenge. Family marks can share shapes, and multiple residents can occupy one tile. Long histories retain the original replay limits. Later Routes experiments and the Rise of Empires simulation belong to different builds.

## Evidence

[Living History integration](https://github.com/ShamelesAbyss/AETHERB0X/pull/8) · [Android upgrade and gameplay](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53106237854) · [First Light](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.4.0)

On an Android 15 x86_64 emulator with software Vulkan, the original build 5 to 6 test kept the same save bytes at tick 27. A separate world reopened at tick 19. The test used a temporary QA signer. These observations do not measure physical Fold performance.

**AETHERB0X · EIDOLITH · Shameless Abyss**
