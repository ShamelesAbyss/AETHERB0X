# Dominion · A map of living kingdoms

**Development preview.** These worlds require Dominion. The signed Pandæmonium v0.7.0 release predates this world law.

## From four courts to eight towns

Open **World → New world**, choose **Watershed**, 64 tiles, seed **9181**, and leave **Living World** and **Independent civilizations** checked. Hold **−** to fit the island. Open **Map → Kingdoms**. Look for the four crowns. Willowwash starts with five elves in the northwest. Across the river, Ashstead starts with five orcs. The southern courts are human Sunford and dwarven Cairnwick.

![Android map with four distinct founding populations and heraldic shields](dominion/founders.png)

Tap a nameplate to read about its ruler, settlements, food and people. **Visit** takes you to the hall. **Diplomacy** shows that court's relationships. If a flag is hidden by a larger neighbor, use **Map → Royal courts**. **Map → Display** changes the tint, palette, outlines, population, rulers and marching orders. **Natural world** clears the political map.

- A crown marks the seat. Its population includes the realm's other towns. **Cities** shows individual town totals.
- Heavy borders separate kingdoms. Fine lines divide provinces. Gold hatching marks disputes and violet hatching marks occupation. Water influence is lighter than land.
- **Military** tracks live formations. The count covers living troops. In the latest development code, a return line ends at home and the crossed swords mark a recorded exchange of blows. Tap the standard for orders, supplies and the cause of the dispute.
- **Independent civilizations** keeps permanent settlement within each people. The setting permits separate kingdoms of the same people. Uncheck it during creation to allow mixed settlements. A child's recorded lineage is distinct from adoptive ties and local culture. Historical worlds retain their original rules.

The Android run below reached 114 residents in eight towns under four crowns at tick 346. There were 31 homes, 13 fields, 210 roads and two caravans on the move. No war broke out in this run. Look at the woods left between the settlements along the central river.

![Android natural terrain at tick 346, with settlements in the four corners and wilderness in the middle](dominion/rivers.png)

## See a war start

Download one of the backups below on a Dominion build. Choose **World → Import world backup as new slot…**, then **Load saved world**. Choose **Map → Military** before pressing **Play**. All orders after the founding day come from the simulation.

| World | From founding | Before conflict | Where to look |
| --- | --- | --- | --- |
| Iron Coast | [148](dominion/worlds/Iron-Coast-fresh.abj) | [Tick 640](dominion/worlds/Iron-Coast-t640.abj) | The eastern hills, where orc and dwarf territory meet |
| River Feud | [2027](dominion/worlds/River-Feud-fresh.abj) | [Tick 896](dominion/worlds/River-Feud-t896.abj) | Human and elven settlements near the western river |
| Copper Pass | [1620](dominion/worlds/Copper-Pass-fresh.abj) | [Tick 512](dominion/worlds/Copper-Pass-t512.abj) | Three columns in the crowded center, including rival kingdoms of the same people |
| Four Courts | [64](dominion/worlds/Four-Courts-fresh.abj) | [Tick 256](dominion/worlds/Four-Courts-t256.abj) | Two expeditions approaching the same dwarven town |

Iron Coast and River Feud use the ordinary four-kingdom opening. Copper Pass adds eight halls on day one. Four Courts places four nearby founders on bare terrain.

![Android Military map on Copper Pass with three deployed columns and color-coded borders](dominion/copper-pass.png)

## How these examples were checked

The unedited images are from an isolated Android 15 x86_64 emulator using SwiftShader at 1024 × 1000, QA build `c36d0ea`. Copper Pass at tick 512 had 344 inhabitants, 17 towns, 12 realms, two wars and three formations. This early map marked first contact and could repeat town names. Its banner colors and labels may differ from later builds.

The [eight journal files](dominion/worlds/Guide.md) were checked separately with the desktop simulation at `a0e85bf` after the new harvest rules. [Cold replay, rolling restoration and continued play](dominion/worlds/tested.csv) agreed for each pair. Different crops can change the course of a campaign. No physical handset measurements are implied.

An early development cache could reproduce an obsolete crop and settlement model. The current reader requests a fresh replay for those disposable caches. Original journals and private rolling anchors are preserved. Large replays can take time. The automatic map, court and army panels are in development. The full inspector redesign and further thematic layers remain open.
