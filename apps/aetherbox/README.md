# AETHERB0X

A standalone, original god-sandbox prototype on EIDOLITH v0.8.0 ETHELIA. This checkout adds only the opt-in app. No existing engine workspaces, native targets, save codecs or release tags are changed.

## Android v0.2.1: World Creation Fix

The signed ARM64 release requires Android 8.0 (API 26) or newer and Vulkan.
Get it from the [v0.2.1 release on GitHub](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.2.1).

Choose **World → New World → Create** to start a normal playable world. Tap
**World** to fit the entire map, pinch to zoom in, and tap **Play** to advance
the simulation. **World** also offers portable world backups. Import adds a
separate slot and never opens or replaces your current world.

See [the v0.2.1 fix notes](RELEASE_NOTES_v0.2.1.md) and
[the Living Kingdoms notes](RELEASE_NOTES_v0.2.0.md) for release details.

## Development checkpoint (not in v0.2.1)

- Drag **Rain** or **Snow** to preview and steer a weather front before casting.
- **Walking Grove** in **Life** places a mobile mature woodland organism.
  **Rooted Sprout** places its stationary dormant form. While paused, **Awaken
  Grove** can mature an eligible rooted sprout in place, using 40 vegetation.
  Only a successful awakening changes that world's save journal to ABJ9.
- Paid houses show their foundation, frame, and roof in progress up close.
  Forts visibly crack as they lose health.
- Drag with **Inspect** to pan even when Brush drag is enabled.
  **Menu → Sound level** changes game volume without changing Android media volume.

The 1,000-tick deterministic terrain replay, 10 civilization integration
tests, and 9 god-tool integration tests passed on the host. The Android host
qualifies all six standard presets for creation and exact save/reopen. These
checks do not establish Fold performance. Component-level save experiments
are not yet a live long-session save format, and playable 256×256 worlds
are not yet qualified.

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
