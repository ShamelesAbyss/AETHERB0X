# AETHERB0X

A standalone, original god-sandbox prototype on EIDOLITH v0.8.0 ETHELIA. This checkout adds only the opt-in app. No existing engine workspaces, native targets, save codecs or release tags are changed.

## Dominion · Android 0.8.0

Open the [map and campaign guide](docs/dominion.md) for four pairs of playable worlds. [Read the full notes](RELEASE_NOTES_v0.8.0.md) for independent founding peoples, the Rivetkin, provincial borders, Everbloom and save compatibility.

## Pandæmonium · Android 0.7.0

Start with [World tour](docs/world-tour.md). The first chapter brings forbidden rites, visible monster injuries, defensive alliances, paid recovery and earned titles into the Android player. [Read the full notes and upgrade guidance](RELEASE_NOTES_v0.7.0.md).

## Rise of Empires · Android 0.6.0

Shameless Abyss builds AETHERB0X on EIDOLITH. Start with Watershed 9181 at 64 × 64. Zoom in on the river and press Play in Watch mode. Follow a carrier to the storehouse, find a new colony or track an army to its destination. See the [release notes](RELEASE_NOTES_v0.6.0.md) for the save limits and upgrade instructions.

## Living History · Android 0.5.0

[Download build 6](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.5.0) · [Read the release notes](RELEASE_NOTES_v0.5.0.md)

Follow a family across two settlements, compare two versions of the same valley and recover its five stitches. The upgrade from First Light retained the exact saved journal at tick 28 in the Android 15 emulator. The new world reopened at tick 21 on the wide display. Export your favorite worlds before updating.

## First Light · Android 0.4.0

Begin on Watershed seed 9181, press **Play** and use **Menu → Find & follow** to travel with a founder. Hold **World** for fullscreen observation. Visit **Menu → Chronicle** to see who arrived, which settlements grew and who ran out of food. Clear **First Light** in the new-world preview to begin with empty land.

See the [Omnigenesis checkpoint](OMNIGENESIS.md) for replayable experiments, Android testing, build instructions and release boundaries. See [First Light release notes](RELEASE_NOTES_v0.4.0.md) for changes since Living Worlds.

## Android v0.3.0: Living Worlds

Build 4 is the ARM64 release for Android 8.0 (API 26) or newer with Vulkan.
See the [GitHub release](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.3.0)
and [full notes](RELEASE_NOTES_v0.3.0.md). The EIDOLITH v0.8.0 ETHELIA pin is unchanged.

Choose **World → New World → Create** for a normal world. Tap **World** to
fit it, pinch to zoom, and tap **Play** to advance. The **Life** tools place
creatures on suitable ground: Shale Step makes rock for Crystal Grazers,
and Cinderwash prepares hot, dry rocks for Cinder Shells. Rooted Sprouts
can mature into Walking Groves with **Awaken Grove** when eligible.

Drag Rain or Snow to aim a front. Zoom in to see structures progress from
foundation to roof, damaged forts, and supplies after real harbor deliveries.
Game effects remain audible over the optional live score.

Existing portable backups stay separate from the current slot on import.
Successful grove awakening uses ABJ9; older builds cannot necessarily reopen
those newly saved worlds. This version does not raise the map-size or live
replay limits. See [the previous world-creation fix](RELEASE_NOTES_v0.2.1.md)
and [qualification ledger](AETHERBOX_HANDOFF.md) for scope and evidence.

## Run the internal qualification checkpoint

From this directory, using a toolchain with Cargo, Rustfmt and Clippy:

```sh
cargo check --locked --offline
cargo test --locked --offline
cargo clippy --all-targets --locked --offline -- -D warnings
cargo run --locked --offline -- run.abr1 4507 map.png frame.abq1
```

The first mode runs a 1,000-tick trial and optionally exports a reference image and a native presentation packet. Outputs are created only if they do not already exist. PNG preview uses the engine's LUMEN CPU reference and seeded CHROMA pigment; it is not a screenshot of a physical Android display.

To drive your own world, make a plain text file with one `tick x y tool` per line, for example:

```text
# Same tick inputs execute in file order.
0 16 16 forest
1 16 16 blight
20 17 16 rain
25 17 16 lower
```

```sh
cargo run --locked --offline -- script box 32 4507 60 powers.txt custom.abr1 custom.png custom.abq1
```

Presets: `continents`, `archipelago`, `ring`, `box`, `wasteland`, `custom`. Current brushes: `raise`, `lower`, `rain`, `quench`, `ignite`, `lava`, `soil`, `sand`, `forest`, `stone`, `bloom`, `blight`. Terrain and powers use simulation units, not metric volume. Bloom and blight are opposing influences on suitable land; the real ENTROPY solver diffuses both and reduces growth under blight. Not every click is applicable to every terrain. World side is bounded to 16–128 tiles. Desktop and Android hosts include a game UI and camera gestures.

[Architecture and exact engine bindings](ARCHITECTURE.md).

## Development qualification

The desktop host consumes the same journal and procedural RGBA atlas through a bounded protocol. Rust owns every accepted state change; SDL owns window/input; EIDOLITH's checked-in SPIR-V renders the actual 68-byte packet stream. See [the native host guide](native/README.md) for the live path and a genuine offscreen texture-ablation proof. A successful headless proof is not proof of swapchain/panel behavior.

The separate [Android host](android/README.md) owns the SurfaceView, activity lifecycle and app-private world shelf with separate slots for worlds with the same seed. It links stock EIDOLITH Android LUMEN without changing the upstream SDK build. The app's dedicated Rust host deliberately links opt-in gameplay crates; the existing stock Android archive stays free of those dependencies.

Current source coverage includes distinct world presets; real terrain, water and seasonal-age effects; a procedural atlas and six-tab HUD; actual ETHELIA creatures, genetics, trait cards and timed magic; four civilizations, territorial ownership, land trade and war/truce logic; voyages carry the same individual in and out of ports; articulated calamities and native projectile contacts; profile-aware synthesized audio and bounded ORACLE reports. Availability differs between CLI, Linux host and Android UI. A separate gameplay test admitted 10,000 real colony actors, advanced them under bounded scheduler budgets and matched exact cold-replay state. Neither this nor the independent aggregate ecosystem run proves Android frame pacing. Development continues; unsigned packages are not releases.

Before delivery, execute a clean integrated build, verify the intended platform and player path, and record all runner limitations without replacing failures with a success label.

## Interactive host checkpoints

**Weather → Siltweave** settles suspended sediment from shallow water onto
adjacent dry soil or sand. It never adds water, sculpts terrain, or creates
sediment. The Size control sets a circular radius up to three tiles, and
Force limits the amount moved from each source. If the area has no suitable
bank or no suspended sediment, the tool changes nothing. Zoom in with terrain
relief enabled to see the deposit along the water's edge.

Only a successful cast introduces the app-local ABJ7 journal format. Earlier
journals remain unchanged; an older app shows ABJ7 journals as newer rather
than attempting to load or replace them. The engine and other applications
do not use this format.

The Towns menu uses two-tap orders for navigation and diplomacy. Tap a
populated origin, then a different live settlement. Cancel by changing tools.
A rejected order preserves the selection for retry and never debits the origin.
Migration needs housing at the destination; a raid additionally needs war,
fresh supplies, a resident at the harbor, and a traversable liquid connection.
A truce or an unusable landing may send the same resident home.

Standard and exotic organisms can coexist in their own habitats. The collection
has 12 live creature templates. Specimen Studio is separate: its 51 preferred
kingdom/body-plan pairings use native Ethelia expression and can export exact
ETH1 v2 cards and procedural still portraits, but this authoring path does
not spawn arbitrary live units.

The developer-only host protocol supports:

| Request | Result |
|---|---|
| BESTIARY_CATALOG | All preferred pairings and their card-only status |
| AUTHOR_ETH1 kingdom plan stage design | Exact 228-byte portable blueprint |
| AUTHOR_PNG kingdom plan stage design size | Transparent portrait of that exact blueprint |
| HISTORY_CSV | Bounded chronology of actual world receipts |
| ORACLE_CSV | A separate bounded sample series; no invented GPU or panel metrics |

See [the qualification ledger](AETHERBOX_HANDOFF.md) for revision-specific
verification and outstanding goals. A passed software Vulkan proof is not
a physical-device performance measurement.

The field-validation path is narrower than authoring. It qualifies woodland
hexapods, botanical walkers (or dormant rooted forms), a surface-mineral
octopod and a pelagic swimmer. They keep exact ETH1 blueprints and distinct
game IDs, move only onto suitable unoccupied tiles, and can die from
habitat loss. Their world draw uses the tested, representative sprite page,
not the exact unique phenotype shown by the portrait export. Developer
host checks use FIELD, FIELD_CARD, FIELD_PNG and FIELD_FRAME; this does not
imply that arbitrary designs can be placed via Android.

Tide Call redirects existing surface water without creating any. Native
water, lava and ice remain authoritative. Aethermire is an original bounded
fictional overlay: it can lower native terrain durability, dissipates and
is neutralized by water. Neither affects the stock engine's formats.

Towns offers immediate founding and a distinct traveling charter. A charter
moves over the actual map, avoids cliffs and hazards, and waits for a
fertile, resource-adjacent destination. It is not a counted resident or
settlement until the native civilization registration succeeds. Alliance,
truce, trade and war marks reflect their actual distinct states.

The optional scene page includes five different cultural architecture
families. Living towns use the build stage they really reached. Fort artwork
in the library does not itself upgrade a town. On Android the expanded
world artwork is enabled only after current-surface Vulkan proof for the
Specimen Studio; loss of that renderer clears the proof.

In Towns, Plant Crop leases exact owned soil and spends two in-game food.
Growth follows real moisture, temperature and authored age daylight; a dry,
flooded or burned plot can fail. Harvest credits a finite ripe plot once.
An actual forager can also harvest when standing on its town's ripe plot.
Fortify needs a safe inhabited settlement with a resident at its approach
and pays 12 wood and 16 stone; protection reduces close contact damage but
does not make residents invulnerable or change outside fights.

Supply is a distinct two-tap allied voyage. It carries 12 real food on top
of the transport cost, lands only on a valid dock and returns the same
resident. Broken pacts and blocked landings do not credit the destination.
The Android living ambience preview is original procedural sound triggered
by the user; it is not yet a continuous device soundtrack.
