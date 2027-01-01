# AETHERB0X v0.6.0 — Rise of Empires

**Android · ARM64 · Vulkan · Build 7 · Development notes**

[Living History](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.5.0) is the published Android build. These notes track the next player while its save and restore changes undergo qualification.

Twenty founders arrive beside a river. Follow a worker bringing timber home, then watch that same town send settlers across the hills. When two governments contest the border, residents can leave their jobs, take provisions and march under their own standards.

## What changed

- **Living World** starts four independent communities on suitable terrain. Leave it off to shape an empty sandbox. Wasteland starts empty.
- **Growing cities** extend beyond the earlier twelve-town, 192-worker and four-house limits. Watch builders deliver supplies to individual sites, farms spread and paths form along busy routes.
- **Trade and exploration** put caravans, settlers and supply voyages on the map at the same time. Altering a riverbank can turn a delivery around.
- **Government and warfare** bring grievances, mustering, combat, truces and protectorates. Choose **Peaceful councils** for a world without declarations of war.
- **Watch mode** leaves the map open while you control time and zoom. Find a worker, follow a family and revisit the history of a town. Look for pennants, coastal shallows, animated water and wildlife.

## At the riverbank

Zoom in near the first halls. The founders have different proportions, faces, hairstyles, clothing and walking poses. A resident’s human, elven, dwarven or orc identity travels with them across borders. **Find & follow** lists people, and inspecting a town shows its living population by lineage. A crowded diplomatic report now tells you how many entries it left out instead of closing the entire inspector.

Look for flowers in damp grass and woodland clearings. Butterflies move near flowering patches in daylight. Fungal lights and fireflies appear at dusk. Weather, available space and camera distance limit these details. Jobs and military assignments influence the tools and clothes you see. Lineage currently affects appearance and identification. It does not change lifespan or confer combat bonuses.

Watch the building site as a worker delivers the first timber. Roads now join at paved crossings. Hall silhouettes, roofs and materials vary with the settlement. A workshop expands its parent hall. A town that pays for fortifications gains a visible stone gate and towers in the same place.

## Awaken the Pantheon

In a standard Frontier world, choose **Menu → The Pantheon → Awaken**. Let time run, then return to see who is gathering witnesses. An individual’s memories of fire or flooding, a shortage, a death or a war can change their appeal. A circle can find silence, receive an answer or attempt a dangerous rite. Well-stocked defenses can help avert it. Choose **Quiet the gods** to stop future interventions. A creature already on the map stays there.

In the Android emulator on Watershed 9181, Garrin Millwright’s request resulted in a Seed Blessing at Sunford on tick 32. Two other prayers went unanswered. We quieted the gods, exported the world and reopened it. All 20 census values matched at tick 63, and the blessing survived as a recorded world action.

This early Pantheon feature is optional. The world records actual blessings and summons as ordinary commands. The circles and their account of petitions last for the session. Loading starts with the gods quiet. Peaceful councils and older saves remain outside the experiment.

## Fight beyond the last save

A guardian’s counterattack and a monster’s last volley can survive a save. Reopen the world while the creature is turning or after its defeat and the remaining projectiles still have their original trajectories. A fort must still pay for its defenses. You can also let the gods fall silent and see how a town copes on its own.

Soldiers use less temporary storage to look for a route. Towns reuse their harvest surveys from one district to another. These changes preserve which path wins a tie, how far a force may search and who gets each resource.

## Keep a world growing

Save the current Frontier world, then select **World → Private worlds → Create copy**. The original portable world remains on the Realm Shelf. Choose **Save private world** to keep subsequent progress in the copy. The private shelf stores two recoverable generations and periodically replaces the replay history with a complete snapshot and a short list of more recent actions.

**Private progress stays on this installation.** You cannot transfer or export it. Uninstalling or clearing app storage removes it. Keep the original portable backup. Use **World → Private worlds → Load private** to return.

## Follow the first campaign

Start **Watershed**, seed **9181**, **64 × 64**, with Living World on and Peaceful councils off. Zoom twice, tap **Watch** or hold **World**, then press **Play** at 1×. Watch the red roofs west of the river. Tap the map once to restore the controls. Hold **−** to fit the island.


The 30-minute recording uses an earlier Android development build, `68c0846`. At about 0:25 Ashstead calls four workers to the border. A truce follows. The release includes subsequent shoreline, event-counting and return-cargo fixes. The [qualification run](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53122262226) separates the evidence by build and platform.

## Install and keep your worlds

Use an ARM64 device with Android 8.0 or later and Vulkan support. Export important saves first. Open the signed APK over the original AETHERB0X installation and choose **Update**. If Android reports a signature conflict, keep your existing app and data intact. Separate test installations have their own storage.

Earlier journals keep their original rules. To use the demonstration worlds, extract the ZIP, choose **World → Import world backup as new slot** and then **Load saved world**. Keep the original backup. Experimental development files can replay differently across builds.

## Returning to an empire

Saving an eligible Frontier world now pairs the original portable journal with a private checkpoint. A repeat visit can restore roads, travelers, cargo, family records, controller memories, workshop payments and armies in place. A bad or missing checkpoint sends the load back through the journal. Importing a file still requires full validation by replay. If the resulting Frontier journal matches byte for byte, the game can keep a private checkpoint in the newly created slot and skip the second replay when you open it. Storage writes run on a separate worker and the previous save stays available during replacement.

The first wide-screen layout now reserves room for all six toolbar controls. Camera and time controls stay accessible after reopening the world. Rendering can also reuse the live artwork for another world with the same seed. Worlds and their simulation state remain separate.

### What we measured

- On the [Android 15 emulator](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53124858120), a fresh world at tick 8 retained all 20 residents, four towns and 30 roads across four app processes. From confirmation to the next observed Vulkan submission took 1.383 seconds with the checkpoint, 1.131 seconds by replay after intentionally damaging the private cache, and 1.450 seconds with the repaired checkpoint. This small world checks recovery. It shows no speed advantage at eight ticks.
- With the Android native code running on Windows, a tick 1,280 world with 4,119 residents loaded in 29.94 seconds by replay. Restoring from a checkpoint took 1.67 seconds including an art rebuild or 0.112 seconds when matching art was still live. The journal and world matched through four more ticks. These measurements exclude Android storage and display.
- [Private rolling saves](docs/frontier-rollover.md) matched through four separate host process restarts. A separate empty 64 × 64 Wasteland continued past the old tick ceiling to tick 65,541. The portable backup format retains its existing limits.
- On the same Windows host, the Android native player took 442.37 seconds to replay a 10,802-tick backup exported by the Android emulator. Its 3,054,119-byte checkpoint took 0.172 seconds to capture and 1.741 seconds to restore including rebuilding artwork. With the artwork still live, restoration took 0.161 seconds. Continuing for four ticks matched the original simulation.
- In a controlled fort defense, a paid fort returned fire and the test recovered 24 hit records. Another test kept the previous creature’s shots alive after its replacement. Host tests compared 288 routes with the previous search and grew 100 towns to 3,080 individual workers in a separate population fixture.

## Known limitations

- A first import or fallback can still take minutes. The previous full-replay path took 5 minutes 41 seconds to 5 minutes 57 seconds for a 10,802-tick Android emulator world. This case needs a new long-world Android measurement.
- Portable journals allow up to 8,192 commands. Tick ceilings are 65,536 at side 64 or 96, 32,768 at 128 and 8,192 at 256. Importing a backup retains its elapsed history.
- A private copy can now keep active summoned creatures and shots in flight. Keep the original portable backup as well. A private copy cannot be used to move a world between installations.
- The largest continuous map is 256 × 256. Dense settlements and large battles can slow time. Conflict is frequent under ordinary rules.
- Upgrade and startup tests use temporary QA signatures on Android x86_64 with software Vulkan. The production APK targets ARM64. Physical Fold behavior, frame rates, heat and battery use remain unmeasured.


**AETHERB0X · EIDOLITH · Shameless Abyss**
