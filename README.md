<h1 align="center">AETHERB0X</h1>
<p align="center"><b>Rise of Empires · v0.6.0</b><br>Shape a river. Watch cities rise along its banks.</p>
<p align="center">
  <a href="https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/AETHERB0X-v0.6.0-arm64.apk"><b>Download for Android · ARM64</b></a> &nbsp; · &nbsp;
  <a href="https://github.com/ShamelesAbyss/AETHERB0X/releases/latest">Latest release</a> &nbsp; · &nbsp;
  <a href="https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/AETHERB0X-v0.6.0-Player-Guide.html">Interactive player guide</a> &nbsp; · &nbsp;
  <a href="apps/aetherbox/RELEASE_NOTES_v0.6.0.md">Release notes</a>
</p>

## Four halls beside a river

<p align="center"><img src="docs/rise-of-empires/first-minute.png" width="100%" alt="The same river bend at ticks 0, 65, 248 and 464. Fields, houses and roads spread from the four founding halls."></p>

At dawn, two workers carry timber back to Ashstead. Across the water, Willowwash builds its first house. The towns meet and trade. Then their claims overlap, and the ruler of Ashstead sends four of those residents to the border.

In this Android 15 emulator recording, Ashstead grew from five people to 56 in a minute. A replay of the same world identified the residents and the reason for their march. The camera stayed still. No orders were issued after Play. [Watch the continuous Android recording](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Android-gameplay.mp4) from the earlier development build `68c0846`. Look west of the river around 0:25. Timing and routes can differ in the release.

**Try it yourself.** Choose **Living World → Watershed**, seed **9181**, size **64 × 64**. Zoom twice and tap **Watch**, or hold **World** on a narrow screen. Press **Play** at 1×. Pause and tap the map once to leave Watch, then inspect a worker. Start again with **Peaceful councils** to see how trade changes when nobody can declare war.

| The river valley | A march through town | A crowded coast |
| :---: | :---: | :---: |
| [![A saved valley reopened on a wide Android emulator](docs/rise-of-empires/valley.png)](docs/rise-of-empires/valley.png) | [![A column carries standards down the road](docs/rise-of-empires/march.png)](docs/rise-of-empires/march.png) | [![Settlements and roads cover the island at tick 1856](docs/rise-of-empires/cities.png)](docs/rise-of-empires/cities.png) |

Left is Android 15 with SwiftShader in a wide emulator window. Center and right show the same game code on desktop Vulkan. At tick 1,856 the island supported 4,007 residents across 65 towns. Workers supplied construction sites, tended fields, carried goods and crewed two ships. The simulation counted 15 active armies.

## A change of allegiance

| Before · tick 555 | After · tick 564 |
| :---: | :---: |
| [![Five patrols near the hall before submission](docs/rise-of-empires/hall-before.png)](docs/rise-of-empires/hall-before.png) | [![The pennant changes at the submitted hall](docs/rise-of-empires/hall-after.png)](docs/rise-of-empires/hall-after.png) |

Town 49 brought five patrolling workers to the unfortified hall of Town 27. Only one local resident stood nearby. The hall submitted at tick 556. All 36 residents remained. These two desktop Vulkan frames use the same camera.

[Try a saved world](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Playable-worlds.zip) · [Open the screenshot gallery](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Screenshots.zip) · [Watch the desktop film](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Desktop-Vulkan.mp4) · [Read the test evidence](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Qualification.zip)

## What to know before starting a long world

The largest continuous map is 256 × 256. Living World saves replay from founding and have finite command and tick budgets. Restoring an older 30-minute world took nearly six minutes on a software-rendered emulator. Physical Fold performance, thermals and battery life remain unmeasured. [Read the limits and upgrade instructions](apps/aetherbox/RELEASE_NOTES_v0.6.0.md).

## Living History · 0.5.0

At tick 679, Erik Slate founded Cairnreach. One tick later his sibling Krag welcomed Thorn into the family. Their stories started in the same valley. You can now trace the journey between them.

Open **Chronicle → People → Explore families**. Follow a living resident, tap **Family trail** and choose **Weave**. Each visit adds a personal stitch and any patterns passed down by guardians. Can you recover a whole family’s cloth in three visits?

| Two towns, one history | Thorn’s first three stitches | Erik in Cairnreach |
| :---: | :---: | :---: |
| [![Town history in Year 22](docs/living-history/towns.png)](docs/living-history/towns.png) | [![Embroidered diamonds on the family loom](docs/living-history/loom.png)](docs/living-history/loom.png) | [![Erik’s marker at his new home](docs/living-history/erik.png)](docs/living-history/erik.png) |

These Android 15 screenshots show the earlier Living History development player. [Replay the two histories](apps/aetherbox/docs/kinship.md) · [Read the chronicle](docs/first-light/CHRONICLE.md) · [Development checkpoint](docs/OMNIGENESIS-STATE.md)

## From the archive · First Light

<img src="docs/first-light/gameplay.gif" width="39%" align="right" alt="A village and its residents in motion, recorded on an Android emulator">

**First Light · v0.4.0** introduces Watershed. Snow settles above the tree line, streams flow down from the mountains, and three small camps share a fertile valley. What happens next depends on where the workers can walk, what they find and how much food their neighbors have left.

Start **Watershed** at **64 × 64** with seed **9181**. Tap **Play**, then choose **Menu → Find &amp; follow → Brial Briar**. Stay with Brial for the first harvest or follow the river to another settlement. Hold **World** to watch without controls.

Want to build the first settlement yourself? Clear **First Light** in the new world preview. Try a few seeds, cut a channel and settle near its banks.

[Choose an experiment →](docs/first-light/GUIDE.md) &nbsp; [Open the development chronicle →](docs/first-light/CHRONICLE.md)

<br clear="all">

### From a continent to a single life

| Find a home | Follow a founder | Read the annals |
| :---: | :---: | :---: |
| [![A reopened Watershed world](docs/first-light/watershed.png)](docs/first-light/watershed.png) | [![Following Brial Briar](docs/first-light/follow.png)](docs/first-light/follow.png) | [![The first harvests and births](docs/first-light/annals.png)](docs/first-light/annals.png) |

*The animation and gallery show First Light gameplay captured on a disposable Android 15 emulator using SwiftShader Vulkan.*

[Android recording](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.4.0/Android-gameplay.mp4) · [Unfolded view](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.4.0/Android-unfolded.mp4) · [Desktop Vulkan film](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.4.0/Desktop-Vulkan.mp4) · [11 playable worlds](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.4.0/Playable-worlds.zip)

## A world with consequences

**Geography.** Watershed builds an uneven landscape from overlapping landforms and ridges. A drainage pass directs runoff through basins. On the coast, depth changes the color of the water. Wind, foam and glints move over the shallows. An eight-tile cut can join two streams.

**Settlements.** Verdant, Stonekin, Emberborn and Dawnfolk settlers start with real stores. A town pays for seed and a worker must reach a mature plot to collect its harvest. Watch foundations become houses, follow supply voyages or intervene when a dispute threatens a neighboring camp.

**Life.** Look for Abyss Shoals in the water, Crystal Grazers on rock and Cinder Shells on hot ground. Try guiding wildlife to suitable terrain. Awaken a Rooted Sprout when there is enough vegetation for the transformation. The living creature keeps its identity.

**Divine powers.** Raise and lower land, paint materials, aim weather with a drag, shape a forest or bring two settlements into an alliance. Pan with Inspect to explore safely. Use separate world slots to compare interventions.

**History.** Read births, shortages, settlement milestones and wars in **Menu → Chronicle**. Bookmark one inhabitant per local save. An exported world carries its simulation journal. The favorite stays on the original installation.

> In one valley, a single alliance saved eight Stonekin. All sixteen of their neighbors still died of hunger. [Revisit the decision at tick 688.](docs/first-light/GUIDE.md#the-last-meal)

## Install or update

1. Use an ARM64 Android device running Android 8.0 or later with Vulkan support. Get the APK and checksum file from the [latest stable release](https://github.com/ShamelesAbyss/AETHERB0X/releases/latest).
2. Before upgrading, export your favorite worlds and keep the original backups. Open the signed APK over the existing app. Android should offer an update. If Android reports a signature conflict, leave the existing installation intact.
3. To try a demonstration save, extract the archive and use **World → Import world backup as new slot**, then **World → Load saved world**. Use v0.6.0 for the Rise of Empires demonstration worlds.

[Release manifest](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/release-manifest.json) · [SHA-256 checksums](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/SHA256SUMS.txt) · [Verification evidence](https://github.com/ShamelesAbyss/AETHERB0X/releases/download/v0.6.0/Qualification.zip)

The official Android application ID is `com.shamelessabyss.aetherbox`. The internal side-by-side test app has its own storage and signing key. Never uninstall the original game to resolve an installation problem.

## How it is made

The Rust simulation produces reproducible worlds from seeds and player actions. **EIDOLITH v0.8.0** provides the foundation. **ETHELIA** supplies procedural creature blueprints, **PROMETHEUS** supplies mathematical image tools and **Lumen** draws the game through Vulkan. The game builds its own atlas from code, then layers terrain, vegetation, waves, creatures, workers and shadows. Its Android host connects Java touch input to Rust and the native renderer.

- [Build, test and replay First Light](apps/aetherbox/OMNIGENESIS.md) · [Android host](apps/aetherbox/android/README.md) · [Architecture](apps/aetherbox/ARCHITECTURE.md)
- [Version history](CHANGELOG.md) · [Development chronicle](docs/first-light/CHRONICLE.md) · [Verification runs](https://github.com/ShamelesAbyss/AETHERB0X/actions)
- [EIDOLITH engine and SDK](https://github.com/ShamelesAbyss/EIDOLITH/releases/tag/v0.8.0) · [ETHELIA](docs/ethelia/README.md) · [PROMETHEUS](docs/prometheus/DOWNSTREAM_ADOPTION_GUIDE.md) · [Apache 2.0 license](LICENSE)

**AETHERB0X · EIDOLITH · Shameless Abyss**
