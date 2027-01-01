# AETHERB0X v0.4.0 — First Light

**Android ARM64 · Build 5 · Android 8.0 or later · Vulkan**

A flag goes up beside the river. A forager leaves camp to tend the first field. Before long, another town appears on the opposite bank. Follow the people who live there or step back and see how long the peace lasts.

## Start a world

Choose **Watershed**, seed **9181**, size **64 × 64**. Leave **First Light** on for three nearby camps or clear it to start with wilderness. A miniature map previews each seed before you commit. The six earlier terrain choices retain their generation rules.

- **Follow a founder.** Open **Menu → Find & follow**, choose Brial Briar and let the camera move with them. Bookmark a resident to find them again when you reopen that save.
- **Watch the valley.** Pinch from a continental view down to a handful of tiles. Drag to coast across the map. Tap **World** to fit or hold it to enter observation mode. Tap again to restore the interface.
- **Read the consequences.** The Chronicle gathers the opening and recent annals, town records, people and population samples. The detailed event log remains available.
- **Leave a town alone.** Watershed settlers can spend two food to sow a plot. Only a worker who reaches a mature crop can deliver a harvest. Keep an eye on the pantry when another house goes up.

## The land and its inhabitants

The new generator uses warped landforms, relief, rainfall, cold regions and a drainage pass to build connected waterways. Ocean depth, shore exposure, reflected light, shoals, coral and bioluminescent details give the coast motion. Trees and their shadows frame the moving residents.

First Light introduces neighboring Verdant, Stonekin and Emberborn camps to this landscape. Up to 24 animals from six existing families start where the habitat suits them. The new feature is how the populations meet in a watershed. This release uses the existing species and civilization types.

## Three reproducible discoveries

1. **The pact.** In a prepared 32 × 32 valley on seed 7433, two settlements opened trade relations at tick 8. A shortage led to war at 704. One alliance decree at 688 prevented the war. At tick 1100, Cairnwatch had eight people and 247 food instead of empty houses. Willowhollow starved in both histories.
2. **The channel.** Lowering eight tiles on row 22 of an empty Watershed 9181 let water enter from both ends. By tick 12 all eight tiles were wet. At tick 48, the channel held 2,467 water units. The same unedited bank held zero.
3. **The long watch.** After 8,192 ticks, six houses still marked two empty settlements in the valley. In a separate fertile Watershed, Sunwash had four residents, three recorded harvests and 59 food. Both histories reproduced after a cold reopen.

Use the [field guide](../../docs/first-light/GUIDE.md) to try the same decisions. In **World → Import world backup as new slot**, select an extracted `.abj` file, then **World → Load saved world**. Try **valley-0688.abj** first.

## Compatibility and engineering

- The official package remains `com.shamelessabyss.aetherbox`. Install the signed ARM64 release over the existing installation. Export important worlds first. Never remove a working installation to bypass a certificate error.
- The internal preview is a separate app. Use the backup importer for that app's worlds. A bookmark belongs to the original local slot. Older versions cannot read the new Watershed preset.
- The Android file picker now waits for window focus and a ready surface before completing an import. Camera bounds were revised for wider and closer views. The game retains the EIDOLITH v0.8.0 engine and native SDK, with 16 KiB ELF and APK alignment.
- The release includes a Windows ARM64 build recipe with fixed archive timestamps and a separate x86_64 test target. Two clean Windows builds produced identical unsigned APKs. The original six terrain recipes matched across 144 comparisons. The 64 × 64 terrain generator took a median 3.145 ms across 100 host seeds in the release run, excluding atlas creation and rendering.
- [PR #5](https://github.com/ShamelesAbyss/AETHERB0X/pull/5) records the integration and hosted checks. See the [chronicle](../../docs/first-light/CHRONICLE.md) for the development branches and [qualification record](OMNIGENESIS.md) for the test methods.

## Limits

One civic year is 32 simulation ticks. Residents do not yet age through generations. The Chronicle retains bounded history. A 64-cell world permits up to 16,384 journal ticks, a 96-cell world 7,281, and a 128-cell world 4,096. Larger histories can take longer to reload.

Emulator gameplay uses Android 15 x86_64 and software Vulkan. The upgrade exercise uses both versions built from source with the same temporary QA certificate. The desktop film is an offscreen Vulkan render of game draw packets. Physical ARM64 runtime, GrapheneOS, fold transitions, sustained frame rates, battery and thermal measurements remain unverified.
