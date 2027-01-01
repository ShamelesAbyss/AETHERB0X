# AETHERB0X qualification ledger (internal, not released)

EIDOLITH input: immutable v0.8.0 ETHELIA, `e35589df9d6f43b42ec987c7b088bde65bf0afd4`.
The application lives under this opt-in directory; existing engine sources,
public C headers, native targets, Android sample scripts, and existing save
codecs have not changed. The Android application's own host archive links opt-in
modules; it is distinct from the stock Android SDK archive.

| Scope | Current evidence | Still not established |
|---|---|---|
| 1 • Foundation/world | Six alternate top-down layouts based on WorldForge lattice; NEXUS/CHRONOS tick ownership; closed ENTROPY grid; ATLAS edits; CHROMA-seeded conservative canopy substrate changes; actual VI strata survey and VII strip cache; identical repeated 1,000-tick host outputs. | Visible window and physical device WSI, cross-platform float bake parity, world-scale reactive hydrology and parity across all reactive terrain channels. Aethermire is a bounded fantasy corrosion mechanic. |
| 2 • Bestiary/visuals | Original model-derived atlas, actual LUMEN draw/readback and texture ablation on software Vulkan; real ETHELIA spawns, offspring, life stages, actual wetland disruption and extinction, portable cards. There are 12 live creature types. An alternate real 10,000-actor game mode reproduces whole-world bytes, including LOD commands. Specimen Studio authors all 51 engine-preferred kingdom/plan pairs and exports exact ETH1 v2 cards and procedural portraits. | Studio cards are not arbitrary playable spawns. Full live taxonomy, cross-registry ecology, thermal budgets and visual LOD on hardware remain unverified. |
| 3 • Kingdoms/combat | Four baselines plus eligible Lantern Kin charters; actual finite harvest and paid workshop upgrades; real treaty/war and contact checks; naval migration and hostile raids preserve the same existing resident through real channel movement; a truce or flood can send the resident home. Native articulated calamities use EIDOLITH projectile contacts. | Full naval warfare, broader culture/technology tree and identity/animation polish. |
| 4 • Powers/UI | Ten independently configured environmental ages, functional procedural six-tab HUD, real brushes/directions/shapes, real selective destruction, typed trait edits and magical states, native boss possession, gale movement, bounded cellular runes and two-tap naval orders. | Every long-tail power in the master directive and consistent interaction parity across hosts. |
| 5 • Audio/reporting | Original procedural SONORA and trust-weighted Ethelia audio; actual cues are generated from accepted world events; CPU PNG output verified independently; bounded read-only ORACLE reports with honest missing values. | Physical-device playback and graceful long sustained use on-device. |
| 6 • Integrated verification | Six upstream crate default test suites previously passed (297 tests); stock ARM64 archive binaries verified no 3D/Prometheus/ETHELIA symbols; app tests and independent replay; arm64 package static checks (JDK/NDK/AAPT2/16 KiB). | A single exact-source pass of all mandatory gates plus final live device proof, distribution/signing, and a qualified release. |

## Current post-release checkpoint

The development branch is separate from the published v0.2.1 Android APK.
Verification includes software Vulkan and host tests, not an on-device Fold run. App all-target Cargo
check and strict all-target Clippy passed; Clippy also passed with the private
durable preview feature enabled. The full workspace test matrix is still open.

| Lane | Evidence from the current app development branch |
|---|---|
| Terrain and controls | The exact 1,000-tick world replay and six ordinary Android world preset creation/save/reopen checks passed. Terrain, climate, and rendering bind to pinned eidolith::entropy, eidolith::chronos, and eidolith::lumen. Native Rain/Snow drags, aim preview, and read-only panning were qualified. |
| Bestiary and life | field_specimens::awakening uses ETHELIA expression on the same live individual. A successful Life action debits vegetation once and encodes the command in ABJ9; other worlds keep their existing format. Native HUD, exact cold continuation, Java shelf byte pass-through, and offscreen Vulkan appearance passed. This deliberate player action does not imply automatic multi-stage life cycles. |
| Civilizations and powers | Nine integrated god-tool and ten integrated civilization regressions passed. Additional checks cover visible paid town projects, damageable forts, paid naval siege, and actual food deliveries. Civilizations owns the receipt; the harbor effect is presentation-only. [The god-tool coverage ledger](docs/god-tool-test-coverage.tsv) distinguishes true end-to-end evidence from native, helper-only, and untested actions. Full palette and civilization coverage remains open. |
| Audio and export | The native living score reacts to live mass-ecology count and maintains phase with finite bounded samples. A real Android ABI map export decodes independently through eidolith-ethelia without changing world or save state. The Android inspector also exported distinct transparent portraits for two live individuals, independently decoded without mutating state. Device audio playback is a separate qualification. |
| Long-session recovery | Host tests on a real 128×128 world continued from tick 4,096 through 4,102. The actual Java A/B class and Rust private preview rejected wrong or unauthenticated newest candidates and recovered a verified prior generation at 4,099. One durable test owner also handled real HUD paint/step through rollover. This does not enable durable Android save slots, raise the world-size limit, or qualify every active owner. |

### Representative atlas and mass ecology gates

The pinned PROMETHEUS ARGUS silhouette evaluator passed **205/205** baked
selector-4 frames, with no orphan pixels, low-contrast or sparse frames, gutter
alpha, slot collision, or out-of-range pivot. [Per-frame measurements](docs/representative-argus-atlas.tsv)
are generated by the argus_species_page example. Measured shared-opaque walk
pair churn ranged from 0.141 to 0.936; this is an observation, not an animation
quality threshold. These are representative CPU-baked assets, not per-individual
or seven-stage live rendering, or a complete DAEDALUS placement qualification.

All three mass-living-realm integration tests passed. In the real 128×128
V020 run, 10,000 assigned identities were tracked for 120 ticks through
every LOD and a cold resume. There were 5,300 moves and 39 recorded deaths;
9,961 remained alive with exact replay parity. This is host simulation evidence,
not a sustained phone FPS, thermal, or larger selectable realm claim.

### Measured host stress, not a device-performance claim

The stress_world_aegis example uses seed 4507, one actual 128×128 V020
world with 10,000 admitted actors, and 120 measured world advances. One
unoptimized host run measured tick p50/p95 of 18.0/35.8 ms and CPU-only
frame-construction p50/p95 of 16.1/22.1 ms. Cold restore matched the next
48 ticks exactly. LOD changes in this test are explicit journal commands.

The same example applied a synthetic memory-pressure input to the real
Balanced AEGIS governor on a separate pair of identical worlds. The normal
packet emitted all five shadow rows of an actual journaled rain front; the
pressured packet emitted none, and authoritative bytes stayed equal.
[Full measured output](docs/host-aegis-stress-measurement.txt). No GPU submit,
window-system present, panel timing, mobile thermal result or FPS is implied.

## Repeat the checks

See [the native host guide](native/README.md) and [Android host guide](android/README.md)
for the currently supported entry points. Run the opt-in app gates from an existing
EIDOLITH checkout with a matching offline Rust toolchain. Do not claim physical
Fold, panel scanout or GPU performance from a headless benchmark.

```sh
cargo check --manifest-path apps/aetherbox/Cargo.toml --locked --offline
cargo test --manifest-path apps/aetherbox/Cargo.toml --locked --offline
cargo clippy --manifest-path apps/aetherbox/Cargo.toml --locked --offline --all-targets -- -D warnings
bash apps/aetherbox/tools/qualify.sh --help
```

The actual host protocol smoke test drives the real app process: atlas, HUD draw
packets, two civilizations, creature spawn/trait/affliction, native Ward hit,
climate change, audio, ORACLE, and cold rejection/reopen. The independent replay
case compares complete files, not a displayed FPS/clock or a single state hash.

## Evidence by revision

- Engine e35589df9d6f: 297 default regression tests across six pinned crate
  suites. Stock Android archive symbol guard proved all three exclusion
  flags, independent of the opt-in app.
- App cd6f313: frozen release qualification, 25 paired replay trials with
  byte-equal state, map and quad files; stock Ethelia and Prometheus
  reconstruction gates; Vulkan software texture ablation. Live window and
  Android runtime were skipped rather than counted as passes.
- App afdb213: immutable-source 117 unit and 3 replay tests, six Android
  ABI tests and Java save-slot test passed. SDK35/NDK27 ARM64 package built
  unsigned, 17 JNI exports, 16 KiB ELF and package alignment. Offscreen
  software Vulkan drew 5,205 quads, 4,183 textured; removing the atlas
  changed 238,199 pixels. This does not establish phone FPS.
- Later interactive checkpoints retain the same scope distinction:
  protocol smoke proves authoritative events, never display delivery.

This ledger is not release authorization. Exact source evidence and the
mandatory milestone gates must pass before the first Android delivery.

## Later evidence and known gaps

- The native representative gallery contains 51 preferred designs and 204
  mature frames. Two whole atlas bakes matched byte-for-byte. Stock Vulkan
  binding 3/selector 4 proved pose changes and transparent pixels while the
  journal and inspected terrain were unchanged.
- Three actual field deployments passed a mixed-texture GPU check: woodland
  hexapod, mineral octopod and pelagic swimmer. Disabling the species
  descriptor changed zero pixels outside each actor. These are representative
  rig sprites, not exact phenotype portraits. Public journal tests keep
  exact cards, reject cross-registry occupation, and cold-replay gameplay
  without enabling arbitrary taxa.
- Aethermire and Tide Call use the authoritative game terrain; reactive
  durability and conserved liquid move are independently journal-tested.
- Android specimen preview/inspector compiled in the SDK35/NDK27 lane with
  19 exports, ELF/ZIP 16 KiB alignment and nine passing host ABI tests.
  No physical device was used, including the new surface/renderer recovery
  path. Desktop mixed Vulkan evidence does not substitute for Android.

Frozen 4045523 passed 154 host tests, all 25 paired CLI cases
(75 complete outputs), paired rehearsal, independent upstream Prometheus
and ETHELIA reconstruction, software Vulkan texture ablation, and exact
source stability. Interactive window and Android hardware gates were
explicitly skipped. Later internal work adds actual traveling charters,
non-instant founding and verified different settlement art by culture.

The opt-in native headless WSI gate now uses VK_EXT_headless_surface. On
Lavapipe it acquired and accepted eight real presents across 512×384 and
384×512 swapchains. The actual rendered source changed on every transition;
this is neither a visible Linux display nor Android scanout. Reproduce with
the native --headless-wsi mode or qualification --require-headless-wsi.
Physical Android, thermal and panel outcomes remain unmeasured.

The newer game checkpoint also verifies the exact saved route for traveling
rain/snow, optional 96-tick automatic ages, real Stonekin gathering followed
by a correctly paid fort, and seven qualified isolated field-specimen
profiles. The Android Chronicle and its separate CSV export have host ABI
and package checks but no device/SAF-provider validation. Full native
snapshots for long-running large worlds remain a durability requirement:
stock 256×256 terrain fits, but the current bounded replay envelope is not
a production-quality 256×256 game.

The exact combined live test adds two functioning cultures and a real moving
rain front to a 10,000-actor world, keeps all 10,000 through seven ticks, and
checks the next three ticks after cold restoration. The budget advances a
subset of actors per tick; it is not 10,000 actor updates per render or FPS.

The replay-only journal deliberately exposes its remaining tick budget in
the developer host. A normal 64² world can record 16,384 ticks; a proposed
256² world would record only 1,024 at the same safe command-replay bound.
Do not promote a large-world selector as unlimited play until whole-world
versioned checkpoints and exact continuation tests exist.

Long-world checkpoint work is experimental and not connected to normal
world restore. The AGC1 ground checkpoint binds canonical native ENT1 and
CHR1 and has exact wet-world continuation tests plus a codec-only 256²
round trip. It does not preserve stock buffers, custom observers, or game
authorities on its own. CIV1 preserves a bounded dense native worker pool,
brain and memory snapshots, civic resources and a mid-voyage state. It
rejects recycled native controller slots rather than claiming exact
general restoration. The public ABJ1/ABJ2 save UI remains unchanged.

The staged CIV2 experiment additionally mirrors native Cortex slot
allocation. A test loses two real workers to a flood, reloads the free-slot
order, and verifies that later real births reuse the same indices and
generations with equal checkpoint bytes and state hashes. This qualifies
the enabled frozen controller continuation, not arbitrary native training
or full historical telemetry. CIV1/CIV2 remain separate from ABJ.

The Android host now shows the actual remaining replay budget and stops
play and either Step control at the boundary without advancing or
discarding the world. Inspection, saving, and local exports remain
available. The budget was not silently increased.

New internal staged capture can collect actual ground, town, era, atlas,
biome, crop, society, creature, weather, and industry owners into a
bounded container without mutating the source World. The test reopens
the ground/civic/age sections and checks exact native hashes; no complete
World restore is enabled. A separate optional CAL1 native transcript
prototype replays two actual calamities and continues for 200 exact
post-restore ticks. Staged World capture still deliberately rejects
calamity histories until that transcript is wired and safely bound.

The separate actual 10,000-actor headless WSI gate admits and observes
10,000 live actors on each of eight presents across the two extents, with
192 actors advanced per tick (1,536 summed budgeted steps). It is not
10,000 drawn actors, not measured Android FPS, and not a panel timestamp.

Frozen `4af9342` passed 217 app tests, real command protocol, 25 paired
replays (75 byte-identical output pairs), cold rehearsal, both upstream
reconstruction suites, software Vulkan readback, and both native
headless present gates. The exact-source run failed the warnings-as-errors
gate on a collapsible match in age history validation. `a303637` addresses
that diagnostic without changing the validation policy. The earlier run
is not a complete qualification of the corrected revision. Visible desktop
WSI and physical Android were skipped.

The staged core reader now reopens selected native owners and reproduces an
actual next civic/terrain/clock tick. It rejects altered nested atlas data,
discordant era state, and calamity transcripts it cannot yet restore. A
real quarry-and-forestry workshop must have its existing debit verified;
the staged read never debits the restored stock again. These are component
proofs, not a general save upgrade.

The continuous procedural score core renders original 48 kHz stereo in
bounded blocks. Its tests confirm deterministic output across different
block splits, a smooth actual Frostveil transition and muting. It uses
ETHELIA-generated timbres; Android playback is a separate gate.

Frozen app `2e75bfc` passed all 15 attempted host gates with **221 tests**,
strict Clippy, 25 paired cases, and both headless present modes. The visible
desktop and physical device gates remained skipped. The subsequent Android
score host at `0d39bd9` passed 13 ABI tests and SDK35/NDK27 ARM64 static
verification with 23 JNI exports and 16 KiB alignment. Its playback
worker now accepts continuous procedural score blocks; focus, mute, and
host transitions cancel playback. Actual device audio remains unmeasured.

New staged readers recognize native weather, mire, runes, settlers, crops,
and the separate life registries, with typed cross-binding validation.
Live terrain captures reopen an active rain front, mire and rune; adjacent
native owner tests verify exact next rain and mire edits. The private AXC1
cursor reopens NEXUS at the correct owner tick, including when same-tick
terrain changes occurred after its last consumed digest. It rejects
unbounded catch-up and mismatched inputs. These readers are not public
save slots; a complete lossless World install is still a separate gate.

Active native rain/snow fronts now project bounded drifting soft shadows
even at a world-fit tile pitch below the cloud-body cutoff. Two app tests
cover edge clipping, bounded whole-front emission, and no simulation
mutation. At ticks 0 and 4, offscreen software Vulkan shadow-only ablation
changed 262 pixels each, with no changes outside the projected shadows.
The compared packets held camera, world state, and all other layers fixed.

Internal staged captures now carry three additional independently bound
sections: AXC1 owner clock, ARH1 farm/settler/weather receipt history,
and CFH1 bounded native civic flight history. ARH1 preserves actual
expired receipts rather than requiring historical actor IDs to still
exist. CFH1 keeps the last 128 observations and its verified observed
count; it does not recreate an inaccessible stock lifetime counter.
An integrated live rain capture restored its actual receipts and matched
the native NEXUS and civic observation records. Strict all-target Clippy,
12 focused staged tests and the two civic flight tests passed. These
sections are still not wired to public Android save slots.

The first restricted cold World installation is now verified, not merely
owner decoding. A real 32×32 world with a settlement, a stag, terrain edits,
active rain, and a scheduled age cycle closed and reconstructed without
replaying past gameplay. Canonical game bytes and complete staged capture
bytes matched at restore and through the next 12 native ticks. A separate
paid-workshop case checks the original authoritative debit, restores the
world with its exact receipt, and refuses an absent witness. The staged
presentation cursor retains real queued sound IDs and extinction receipts
without consuming or replaying sound while decoding.

This internal path intentionally rejects mass mode and calamity histories
and requires a separately established world preset. Transient render
interpolation, one-shot visual marks and host governor telemetry start
fresh. No public ABJ format, Android save slot, or APK behavior is changed
by this proof. The last complete frozen host qualification was `e980dce`
with 229 app tests and 15 attempted gates passing; the newer cold path has
18 focused staged tests, not a new hardware qualification.

A later internal cold-resume pass lifts both test exclusions above. With
10,000 real live actors, APR1 preserves the last measured scheduler report
independently of later LOD edits and refuses a missing or mismatched report.
The reconstructed world matched exact complete checkpoints, canonical state
and scheduler reports for six further ticks. CAL1 records the real native
calamity actions and terrain queries: two live encounters matched the
original for 40 further native ticks after reopening. A separate active
native attack fixture verifies a nonzero attack pattern, projectiles,
receipts and terrain reactions rather than merely two retained actor IDs.
Calamity capture is bounded, and oversized or incomplete combat history
fails instead of silently omitting it; a legacy staged core without the
explicit tape can be examined but cannot be installed. This is still a
host test path, not Android save-slot migration or a released build.

Android named local fast-resume integration at `7cd83be` passed all
244 app workspace tests, 14 Android Rust host ABI tests, JVM cache
authentication/framing tests, and exact static SDK 35 Java/D8/AAPT2 and
ARM64/C++17 package checks (27 JNI exports, 16 KiB alignment). Its optional
private HMAC cache is bound to the exact ABJ slot. Authenticated-cache and
ordinary ABJ fallback both stage an isolated candidate before claiming a
lifecycle-generation ticket and replacing a world. No prior save format
is replaced. The AndroidKeyStore provider, process death, fold/unfold and
playback are not device-tested; no APK has been delivered.

World-fit terrain relief adds restrained sunward crests, shaded escarpments,
and dry land-side coast lips from adjacent native ENTROPY tiles. It culls
before close shore treatment and disables under higher AEGIS pressure. In
an offscreen Vulkan full-map test, removing only 96 relief records changed
1,100 pixels, all inside their footprints, and did not change the save.
This is a shading refinement, not new geometry or device performance.

The experimental 256×256 ground lane now builds all six actual terrain
presets as distinct 65,536-cell stock ENTROPY grids, with real boundary
ownership at tile (255,255). A repeat seeded wet edit and native four-tick
ENTROPY/CHRONOS scenario matched AGC1 bytes before and after a cold reopen.
Existing playable World, ABJ bounds and Android selectors are unchanged.
256² is the pinned single ENTROPY domain ceiling, not a proof of large-world
civilizations, ecology, Android frame timing, or portable save duration.

The same experimental 256 lane also reopens native ATLAS paint at
(255,255) and across adjacent chunk edges. ABAP retains the original
record layout and exact old sizes; its u32 count was verified with all
65,536 distinct palette records. Five integrated ATLAS tests passed.
Neither existing ACS1/ABJ limits nor the Android world sizes were changed.

Three more native ground mechanics qualified at the 256 edge: Aethermire
expires after real neighboring changes, a rain front clips without wrapping,
and a runic pattern reaches the last tile. Each preserves warm/cold owner
and terrain bytes. A separate live civic fixture traversed actual edge water,
retained flood memory, reopened mid-voyage, and matched the later supply
delivery/crew return in CIV/CFH records. Existing codec layouts and <=128
behavior remain; this is still isolated domain qualification.

Frozen `55c7295` passed 246 application tests and all 15 attempted host
gates, including 25 paired replay cases and both headless WSI modes.
Window-composited display and physical Android remained skipped. This
frozen gate predates the experimental 256 owner changes.

A private exact-256 integrated world profile is now tested end to end.
One 65,536-cell realm contains a real settlement, live rain, and a painted
far corner: its staged native save reopens and matches the next terrain,
civic, and weather state. A separate exact-256 realm admits 10,000 live
actors, changes LOD at the last region, reopens the actual scheduler report,
and matches the next native world state. Scoped owner tests cover the final
row of settlements and crops, region/cursor 255, and cold wildlife/boss
coordinates. That does not mean each renderer tick advances all 10,000.
Public World creation, Android size selection and portable ABJ continue to
reject 256: the large profile has no qualified public journal or mobile
performance claim and is not shipped. The exact-256 path uses the existing
stock ENTROPY upper bound without changing any stock source.

Following the exact-256 cold proof, a test-only in-memory segment uses a
verified authoritative snapshot and a bounded suffix of real commands.
Two sequential rollovers preserve ordered same-tick edits at (255,255) and
match the live World under cold reopening. Invalid commands, capacity
limits and forged receipts cannot replace or advance that timeline.
There is no serializer, Android integration, arbitrary anchor import or
unlimited-history claim for this segment. A separate edge tide test moves
only existing water, without wrapping or creation; close shore shading
uses the original maximum lookup footprint on a large map.

At close zoom, real wild swimmers leave a brief wake and grounded wildlife
can trail dust only when both endpoints are live dry sand. This layer reads
actual recent cardinal moves and terrain without changing the game state;
it caps at 48 quads, culls invalid contact and disables under higher AEGIS
pressure. Offscreen Vulkan on a genuine live Abyss Shoal movement changed
only 96 pixels after removing its three wake quads; the save was identical.
The integrated Android size picker separately passed 15 host ABI tests
and 27-export ARM64/SDK 35 static checks; it offers 64, 96, and 128 only.

The towns menu now launches and recalls real land caravans. Selection of
an origin is read-only; an invalid trade keeps that selection without
charging or logging the attempted command. A launched original worker
walks a bounded native route carrying paid timber, trades once for stone,
and returns; a blocked outbound return refunds only the undelivered
parcel, not spent provisions. New fixed ABJ tags record accepted launches
and recalls without changing prior records. An actual mid-journey ABJ
reopen matched the entire subsequent exchange, cargo and crew return.
All seven real caravan receipts enter the bounded Chronicle and exports.
The internal CVC1 independent-witness prototype matched both directions
in focused tests. It is not activated in cache capture: old CIV1/2 fails
closed if a caravan has existed, and Android uses the intact ABJ replay
fallback for those worlds. Cargo render packets distinguish actual timber
and stone, with no authored phantom route or duplicate worker.

Life now offers the fungal hexapod, crystal shellback, and ember serpent:
their native mature cards require respectively damp forest floor, mineral
shelf, and cooled volcanic ground. These bring the live field catalog to
ten preferred pairs; the remaining preferred pairs still have studio cards,
not all-field deployment. Towns exposes Found Lantern Kin. It selects a
qualified adult Mycelith on its current tile and journals the existing
native Uplift command. Repeated charters fail, and the founder is unchanged.

Weather's two tornado powers use an authoritative bounded storm clock and
drift one tile per tick in the selected direction, ending at the edge or
on their final pulse. They reuse KINETICS wildlife collision and live
ENTROPY vegetation/fuel; overlapping funnels do not move an individual or
strip a tile twice in one tick. They do not claim to move civilians, field
specimens, aggregate populations, or water. CLI syntax is
`TORNADO x y direction cw|ccw radius steps` and `TORNADO_LOG` reports
measured outcomes. The optional fast snapshot refuses tornado histories;
portable ABJ remains authoritative and resumes a live storm exactly.
Funnel bands use a separate capped procedural LUMEN presentation layer.

Android town inspection now shows the next culture-specific workshop,
actual recipe cost, food reserves that must remain, shortfall, and the
current terrain or hunger condition that blocks construction. The preview
is read-only and shares the native evaluator used at the automatic check.
Host tests matched a real debit and the Android inspector's named recipe;
this is not a claim that an eligible upgrade is guaranteed at the next check.

Field expansion adds three more kingdoms to live placement: Glade Mite
(Microfauna), Umbral Walker (Corrupted), and Umbral Jelly (Xenomorphic).
Whisper Glade and Umbral Shelf are verified player-painted habitats.
The thirteen live field pairs span eight of eleven kingdoms; the catalog
still has fifty-one authored engine pairings. The jelly's two native moving
frames vary in actual opacity silhouette; its simulation stays on adjacent
legal ground rather than jumping gaps. Existing Towns diplomacy remains
on its former pages; Found Lantern Kin follows the existing tools.

Town inspection now includes read-only migration, raid, and supply checks
against the nearest live town. The checks share the actual launch validator
and report the first real blocker, reserve-inclusive shortages, or selected
crew and route length without spending. Desktop diagnostics can query an
explicit pair with `VOYAGE_PREVIEW origin destination migration|raid|supply`
instead of assuming that the nearest town is the intended destination.

Boats now leave a bounded V of foam along their most recent real crossing
between two navigable wet cells; no foam appears on land contact, arrival,
or ice. A paid native supply trip delivered twelve food and returned the
same crew. Actual offscreen Vulkan changed 175 pixels when ablating only
the eight wake quads, with no changes outside those bounds or to the save.

Roads emerge from committed caravan footsteps, not plotted destinations.
The outbound journey leaves an unseen one-pass record; retracing an edge
forms a dirt trail. The terminal return step is counted, and a blocked
or merely planned edge is not. The portable journal reconstructs the
ordered traffic history exactly, with a deterministic cap of 256 edges.
Drawn edges recheck live dry ground, heat, ice, and slope. Roads do not
yet change pathfinding, travel speed, reserves, or private-cache support.

Towns offers an east–west or north–south timber footbridge over a single
shallow tile. A live town with a bank in its territory pays two real timber;
the tile keeps its water. A separate Bridge Caravan tool selects a live
bridge, the origin, and the destination before launching the original
crew and paid cargo. The legacy land route does not use new bridges.
The span closes with flooding, ice, fire, or unsafe banks. Existing sea
and routine worker routes still see the unmodified terrain. The portable
journal preserves construction and the selected crossing; bridge histories
use journal replay rather than the optional private fast cache.

Optional Android starter: New → Harbor Pact. It opens paused, before any
voyage, with two allied towns, a real sea lane, and a healthy resident at
the Verdant dock. All setup uses accepted public journal actions, including
simulated gathering; the app does not gift stores or launch a boat. To try
it: Towns → Supply voyage, select Verdant then Emberborn, then Play. The
portable save is ordinary seed-3 Box World; the menu shortcut is not a new
save format. Choosing the scenario never overwrites a previously saved slot.

Land's optional Starfall Scatter moves standard live wildlife only from
tiles the existing Starfall crater actually cut. One cardinal move uses
native collision, occupancy and habitat checks, preserves each individual,
and does not deal damage. Unstruck animals, other populations and town
workers are not moved. Original Starfall remains terrain-only; its
terrain and terrain receipt remain byte-identical when the new power reuses that
same crater logic. The opt-in journal action replays exactly.

New → Starter worlds also offers Wildsong. This paused 64×64 Ring World
has five live animals (stags, a stalker, and shoals) and two field
specimens in their native painted habitats. It uses only public journal
actions and opens at tick zero; no hunting, birth, or movement is scripted.
The native scenario test observes real movement, including a shoal in
water, while an independently reopened world matches every subsequent
tick. Starting either scenario never replaces a previously saved slot.

Citizen walks use actual adjacent positions from consecutive native ticks.
Humans, dwarves, elves, and orcs each have an original angled-limb step
pose at the existing foot pivot; Lantern Kin reuse their native walk
sprite. The render interpolates a valid segment, snaps discontinuities,
and rests at the authoritative tile when paused. This is two-pose art,
not a physical foot solver. Four atlas cells are appended (216×324);
previous slot rectangles and original sprite pixels remain registered.

The Android inspector refreshes while its sheet remains open. When a tap
selects one unambiguous standard wildlife individual, it keeps that ID as
the animal moves; a vanished individual is explicitly marked absent and
never replaced with the next occupant. Original tile tokens still govern
imports. The owner thread computes each read-only report, with one refresh
in flight and cancellation on dismissal, surface/world changes, and pause.
Other tile and field reports remain anchored to the selected tile.

Android More → Brush drag is off by default. Turn it on to paint terrain
or biomes with a single-finger stroke; pinch still zooms and cancels
pending paint. Only a valid release submits the existing individual
journal commands, in unique first-visit order, up to 24 tiles from 32
samples. Oversize or canceled strokes, HUD crossings, and stale touch
contexts submit nothing. A live terrain rejection can still leave a
reported partial set of otherwise accepted tiles; there is no batch
transaction or new save format. Single-shot powers remain tap-only.

## Wardglint and portable lineage

Frozen `703b1f3` passed 343 host tests, 25 paired three-file replays, and
15 host/headless gates. A real Vulkan surface accepted eight presents across
two extents while the ecology test kept 10,000 live actors admitted. The
scheduler advances a bounded subset per tick. This is not a phone frame-rate
result. The visible desktop and physical Android rows were skipped.

Wardglint is an opt-in targeted spell under Inspect. The confirmed native
hit uses a real defender at a paid fort and one unambiguous hostile; a
cancel or invalid target never spends resources. The short lilac render cue
depends only on the successful hit receipt. ABJ3 preserves the spell on
ordinary cold replay; the optional Android local cache deliberately falls
back to portable replay for ABJ3. ABJ1 and ABJ2 remain readable.

A public journal regression now follows a Mycelith from two native parents
through birth and maturity, then uses explicit player Uplift to charter a
settlement. The founder retains the same individual and parent lineage
after reopening. This does not imply autonomous town founding.

A separate Android host regression exports a genuinely bred Aether Drift
hatchling to ETH1 v2 and imports it into an occupied destination realm.
The source blueprint, developmental stage and both biological lineage
references survive an exact byte-for-byte re-export despite a local ID
collision. The receiver gives the hatchling a new local ID. The parents'
living actors, geography and civic or social state do not travel with the
card; existing residents and towns are unchanged. The Android host suite
passed all 28 tests. Physical Fold behavior and media-volume routing still
need device validation.

## Optional farmhand orders

Towns → Assign farmhand targets one exact owned crop. The order binds an
actual resident, who walks along currently safe cardinal tiles within
their district and harvests through the existing Forage action if the
crop matures. Existing hazard caution takes precedence. Towns → Clear
farmhand targets the exact town center; changing or clearing an order
does not finish a harvest. The HUD distinguishes a worker at the plot
from one who is away and does not predict harvest timing.

The opt-in ABJ4 envelope records assign and clear actions. Worlds that
never accept one retain the existing ABJ1–3 selection and record bytes.
An ABJ4 world uses ordinary portable replay, not the optional local
cache. Native tests checked an obstruction detour, paid crop harvest,
same-byte cold replay, invalid versions, and actual HUD picks. This is
not a replacement for live Android touch and lifecycle testing.

## Fixed visual QA references

Reuse the native Wildsong habitat capture (Ring 64, seed 4507) and the
same-camera Aether Drift family comparison (seed 9181). The point is to
check readability at normal play scale before inspecting a close-up: a new
species should have a distinct silhouette without borrowing a different
game's palette or obscuring its tile and water boundaries. Compare paused
same-seed, same-camera native frames when evaluating a single visual change;
preserve unrelated actors, state bytes and palette. These are internal
comparison candidates, not approval of an art direction from the player.

The joined shallow-water foam was checked against the previous renderer
on real seed 9181 terrain at fixed tick, camera and phase. Five internal
seams joined across six adjacent wet cells at a dry sand bank. Only the
foam layer changed: 696 offscreen pixels fell entirely within affected
wave quads, with identical terrain, atlas, draw count and saved world.
This improves the contact animation at close zoom; it does not smooth
terrain outlines or imply fluid-velocity modeling or phone frame pacing.

## Named resident migration

In the paused Towns menu, choose the exact town center, explicitly lock a
resident ID, inspect an unclaimed destination, then confirm the native
preview. This is a player-initiated order, not autonomous expansion. It
reserves eight food and four wood from the actual town. The same resident
walks the bounded cardinal route; no town is founded early, and no extra
person or supply is created on arrival. The resident keeps their existing
identity and native brain when their new settlement opens.

Recall requests a return; it does not refund immediately. An unsafe
return edge can hold the resident and the kit. The game releases the
whole kit only when the resident returns to the dry origin and the
town has room for it. An invalid or lost resident can leave the charter
held; this checkpoint does not invent a replacement or a loss payout.

ABJ5 is selected only after a real accepted migration action. Prior
ABJ1–4 world histories retain their previous envelopes. Migration saves
use full portable replay, not the local accelerator. A real native
Stonekin fixture with a bounded seed list was checked through departure, six physical edges, original resident
founding, exact cold replay, and a software Vulkan mid-stride render.
Native Android host validation is not proof of physical device touch.

### Named migrant checkpoint

Frozen app revision `16622fd97964` passed **361 host tests**, all 15
eligible gates, and 25 paired CLI scenarios (75 whole outputs matched).
The existing stock EIDOLITH boundary is unchanged. In-game named migration
requires an actual resident at home, a valid route, and an 8 food / 4 wood
kit from the sponsoring town. Compact and large native HUD verification at
`ae6c94a` also exercised confirmation and recall from the moved worker's
position, rather than the charter's starting tile. Active and terminal
portable replays reproduced the worker's identity, movement and settlement
exactly; a blocked recall could not refund early or twice.

The exact migration checkpoint passed 30 Android host tests and Android
ARM64 compile/static verification (28 JNI exports, 16 KiB-aligned load
segments). The three Vulkan gates were software Vulkan, including eight real
headless swapchain accepts with 10,000 admitted/live actors. No visible
desktop window or physical Android device ran this checkpoint. These are
internal qualification results, not an APK or proof that all milestones
are complete.

### Optional Civic Expansion (bounded first rule)

Towns has an explicitly opt-in Civic Expansion toggle, off by default. A
fed, peaceful sponsor can fund one real nonleader at the town center with
the same 8 food / 4 wood kit as a player charter. A bounded terrain survey
at each council meeting chooses an unclaimed site; the existing migration
owner must authorize the route and move the same worker before any daughter
can appear. Toggling off prevents new proposals, not the physical completion
of a previously paid trip. Existing unopted saves retain their journal
encoding. Accepted policy changes select ABJ6 and intentionally require
portable replay instead of the private fast snapshot.

A paired native scenario from public terrain and founding commands shows a
real birth at tick 32, the correct treasury debit and same-worker travel and
founding only when the council is enabled. In-progress and terminal saves
cold-replayed exactly without a manual launch command. This first rule can
miss healthy residents that are away from the center on the council tick;
it does not establish unrestricted autonomous expansion.


### Combined Civilizations and God Tools checkpoint (post-v0.1.0)

At `92509fc`, the real three-town scenario qualified paid naval siege,
Flintskitter burst, and Magma Vent with exact mixed-save reopen, plus the
legacy v0.1.0 replay cases. The supported new-world ruleset records `ABJ8`;
legacy worlds retain their existing rules. The new procedural siege cue
plays once on accepted departure; rejected orders and cold reopen are
silent. Host audio checks are not speaker tests.

The 64×64 live ecology test now exercises both rulesets: two cultures and
a moving rain front with 10,000 live actor identities at creation,
checkpoint, and through three more ticks after cold reopen. Both runs
check budgeted work and exact state and journal continuation. This is a
short headless replay gate, not a throughput, thermal, FPS, or long-soak
benchmark.

The `92509fc` Android ARM64 compile-only package passed the JNI export
and 16 KiB ELF/ZIP alignment gates. It is unsigned, not for distribution,
and did not run on a device. Physical Fold, panel and audio claims remain
unmeasured. Long-world persistence and full milestone coverage are separate
gates.

A separate 128×128 ABJ8 test cycles one populated region through Detail,
Local, Broad, Dormant, and back to Detail over 120 ticks. It reopens at
tick 72, then compares the original and reopened worlds across the
remaining two scheduling transitions. All 10,000 row IDs remain assigned;
the observed 39 deaths reduce the live count to 9,961, and reported work
stays within per-tick limits. This strengthens cold replay coverage at
the current Android size limit, not real-time device performance.

At the 128×128 V020 replay boundary, the opt-in `wide_v020_replay_cap`
test really steps to 4,095, cold-reopens, consumes the last allowed tick,
then checks that refusal leaves both the journal and canonical state
unchanged. The capped world can still be inspected and cold-reopened.
The Android Rust host ABI and Java shelf independently accepted the real
generated files and preserved their bytes. These are debug-host tests, not
device timings. Saving does not extend the cap: 64×64 allows 16,384 replay
ticks versus 4,096 on 128×128.

```sh
cargo test --manifest-path apps/aetherbox/Cargo.toml --locked --offline \
  --test wide_v020_replay_cap -- --ignored --nocapture
```

### Mixed-depth shore break (post-v0.2.0)

At close zoom, a dry bank with adjacent shallow and deeper water now shares
the traveling breaker across that depth boundary. Ice, lava or a missing
dry contact still breaks the join. This is presentation: it does not move
water or use a velocity measurement.

Six wave tests cover geometry, frozen gaps, fractional camera pan, and
quad limits. Offscreen LUMEN software Vulkan rendered a real Ring seed 1
coast with a 100-to-140 water-depth transition. The before/after showed
changed pixels with 140 identical ground quads, and the new frames
continued to move at different display phases with unchanged canonical
world bytes. No Android panel or device measurement was involved.

### Wet-step cascade (development)

At close zoom a steep drop between two liquid cells now draws a short
fall and moving foam at its foot. It uses native elevation and liquid
head only as a visual cue. Dry, frozen, lava-covered and counter-head
neighbors do not receive cascade marks. The bounded LUMEN pass fits
within the existing wave budget, leaving simulation and saves unchanged.

### Parallel milestone slices (post-v0.2.1)

- **World creation:** separate native-candidate rejection, renderer staging
  failure, and renderer recovery messages. Failed replacement leaves the
  current world and shelf slot intact. The JNI host contract and Java mapping
  have targeted regression checks.
- **Living visuals:** native Pelagic moves now use a fin stroke, glide and
  bounded wake derived from real movement, with no added saved state. A real
  Life-menu spawn, movement, frame difference, and cold replay passed.
- **Visible town growth:** completed third/fourth houses can add culture-
  specific annexes at valid owned sites. In-progress construction does not
  show a completed annex. Atlas guards, visual eligibility and budget tests
  pass; the paid housing simulation remains separate and unchanged.
- **God powers:** dragging a Rain/Snow front sets its origin and cardinal
  direction, with length bounded by the selected force. One drag records one
  existing native command. Taps keep their previous direction and range.
  Native input, cancellation, rainfall/chill and exact continuation passed.
- **Audio:** accepted Flintskitter and Cindercoil bursts use different SONORA
  effects positioned at the acting boss; rejected or empty bursts stay
  silent. Native integration and bounded deterministic PCM checks passed.
  Accepted procedural event effects can also play over the live score
  on the same Android track. One bounded clip at a time preserves score
  phase; mute, pause, focus loss and world switch clear any pending clip.
  Host tests passed split-block PCM and native-cue checks.
  Hardware playback is not established.
- **Durability:** detached CVX1 fixture round-trips V020 fort damage, pending
  construction, typed disputes and decisions, including 12 more native
  steps and pre-install rejection checks. This test-only section is not a
  complete save or a way past the live replay cap. Staged restore remains
  disabled for V020 until its other authoritative owners are preserved.

The separate test-only SVX1 fixture preserves an actual paid Siege voyage
and its maritime outcomes without charging the town again. A detached
owner was restored during transit and at the terminal state; it matched
the original route, crew, fort damage, stock and continuation. Invalid
binding/route/phase data is rejected without mutating the detached owner.
This is a typed component proof alongside CVX1, not a production import,
new supported ABJ format, or complete V020 world restore.

A separate closed-file fixture on a generated 128×128 V020 Box World
bakes the same native grove into a post-rollover anchor. After reopening,
Awaken Grove matures the same ID and spends 40 vegetation exactly once.
The fixture replays that receipt, compacts the paid state into another
anchor, rejects a truncated candidate, and preserves exact continuation
for three more ticks. This proof uses an early forced rollover, not the
4,096-tick boundary or live Android storage. Compatible detached profiles
001 and 002 reject the test receipt format.

A second early-rollover test retains a driven Flintskitter and its three
real shots across a closed-file generation change. Reopen preserves the
boss, controls, cooldown and exact authoritative state for three more
ticks; a torn candidate does not replace the known-good file. This
opt-in test uses a CAL2 proof tape with no defender inputs. Existing
reader profiles still reject active anchors. Settlement-defender combat
was not qualified and remains blocked for durable Android adoption.
