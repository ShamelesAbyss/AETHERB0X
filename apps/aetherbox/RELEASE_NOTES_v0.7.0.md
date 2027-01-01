# AETHERB0X v0.7.0 — Pandæmonium

**The first chapter · Android ARM64 · Vulkan · Build 8**

A warning reaches the ruler of Cairnhold. A resident named Thorn Irondelve has found a name hidden beneath a prayer. Four people have gathered. The ruler can listen to the witness, dismiss the warning or leave the townspeople to change their own minds. In our Android game, Krag dismissed it. Sixteen ticks after the gathering, Flintskitter walked between the houses.

## Start with a world

Choose **World → New world**. Select **Watershed**, side **64**, seed **584**, and **Living World**. Leave **Peaceful councils** off for this experiment. While still paused, open **Menu → The Pantheon → Awaken**. Press **Play** at 1×.

- **Watch the warning.** Open the Pantheon periodically. If someone has begun studying a forbidden name, use **Speakers** to find them. The earliest possible meeting can arrive before the circle actually meets.
- **Intervene.** Ease the pressure before a rite. Food, peace or a stocked fort can help. A speaker can lose support, a witness can stop a gathering, or a ruler can ignore them.
- **Follow the consequences.** Choose **Menu → World tour → Armies & monsters** once a threat appears. Drag to take over the camera. Tap once to restore the controls.
- **Try a different history.** In an earlier development build, seed **1003** saw a circle abandon its rite. On **2106**, a supply ship set sail and two towns made an alliance. Simulation changes, the time you awaken the Pantheon and your own actions can lead to a different outcome.

## A name beneath a prayer

Residents now bring their own fears to the Pantheon. Hunger, flooding, danger and the loss of a relative can shape a petition. Some residents turn repeated silence into research. A forbidden name belongs to a particular speaker and a gathering needs actual followers. The account records the name, place, witness and decision.

An urgent meeting has its own turn. A blessing elsewhere can no longer silently displace it. A warning gives at least twelve ticks to respond, and a second breach cannot immediately follow the first. The account holds a short recent history. **Quiet the gods** ends these meetings. Ordinary councils and the effects of earlier interventions remain.

A breach brings an actual creature into the world. Watch Cindercoil bend along its path or Flintskitter work its legs around the town. Their moving parts reflect the encounter, including damage and broken sections. There is no guaranteed monster, day of arrival or victory.

## When enemies need each other

Threatened neighbors can negotiate a temporary truce. A shared fight, a continuing threat and adequate reserves may turn it into an alliance. A town can spend **12 timber and 16 stone** on defenses, send timber in exchange for stone, or dispatch a ship with **12 food** for an ally. A dispatch and a delivery are separate events. A blocked route can still cost the town its cargo.

After a nearby creature falls, survivors have a limited opportunity to recover. An allied port may send provisions. A town with enough to spare can spend two food on a new plot and assign a local farmer. The crop still has to grow. Poor conditions can destroy it, and a new attack can interrupt the work. These responses and the appeals below run while the Pantheon is listening in an eligible world.

## Deeds & titles

Open **Menu → Deeds & titles** to find living residents who have earned a name. Tap a deed to follow its author, or inspect a resident on the map. The account identifies the act and its tick. A new worker does not inherit the title of someone who died.

| Title | What earned it |
| --- | --- |
| Town Founder | Established a settlement |
| Hearthwright | Completed a home |
| Stone Courier | Returned with stone after an actual exchange |
| Breadrunner | Delivered food to another town |
| Wallbreaker | Breached a fort |
| Pact Keeper | Signed an alliance |
| Battle-scarred | Survived a recorded blow from a monster |

A courier who knows a former trading partner can appeal against a new war on that route. In a controlled test, Cind Soot brought stone home at tick 70. At 172 he was leading a march against that very partner. The appeal changed the order. His army turned around at 173 while a second war continued. Recognition follows retained records and can fade.

## A quieter way to watch

World tour follows real subjects. Choose **Across the world**, **Gardens & wildlife**, **Families & villages**, **Ships & caravans** or **Armies & monsters**. Press Play to travel. The camera widens on long crossings, follows moving subjects and changes course if someone leaves. A peaceful route does not cut away to show a battle. Use **Find & follow** to stay with one person.

Garden visits use the renderer’s soil, temperature, water, canopy and plant rules. The camera skips roads, roofs and crops. A frozen world may have no available garden. A world with no matching subjects stays in free observation. Pan, pinch, double-tap or use Fit to take over.

## Light, water and equipment

- Wave highlights and foam now reach more islands, including southern coastlines that could miss out when the detail budget filled up. The effect fades across zoom thresholds.
- Reflections break up beneath moving hulls and sails. Weather, shoreline and wake detail change as the voyage progresses.
- Look for helmets, shield profiles, crests and different weapons among the cultures. Leaders and commanders have their own details. Equipment reflects the town’s actual workshop tier. A wounded soldier can show bandages.
- The fullscreen map keeps its observation label for screen readers. The speaker list distinguishes one circle from several and separates witnesses from the meeting time.

## What we observed

**Android 15 emulator · software Vulkan.** On development revision 7ca62af, the 584 game recorded a discovery at 72, four followers at 88 and the breach at 104. A separate run on a0c0fcb followed seed 2106 from 20 residents in four towns to 752 residents in 44 towns at tick 375. The exported journal recorded six paid forts, two trade missions, a supply ship, an alliance and two truces. These are earlier preview observations from the actual Android player.

**Windows host.** An eight-world survey at a0c0fcb ran each seed to tick 640. Four worlds needed no emergency response. Across the other four, councils ordered 21 forts, 13 truces, five alliances, three trade missions and one food ship. Every journal and full simulation snapshot matched after reopening. Separately, controlled recovery trials included a harvest of eight food and an allied delivery of twelve. Those trials exercised specific conditions.

**Desktop Vulkan.** The controlled equipment comparison rendered identical campaign inputs twice. The 288-frame march used four to nine additional drawing quads per frame, with a median of five. The wider view stayed at 2,808. The game state and command history matched. The film is paced for viewing. These counts do not measure phone frame rate.

## Install, upgrade and restore

Sign in to GitHub for the private repository. Download **AETHERB0X-v0.7.0-arm64.apk** on an ARM64 Android device with Vulkan. Android 8 or newer is required. This is the same application ID and production identity as First Light and Rise of Empires. Export important portable worlds before updating. Install over the existing application. Keep the existing installation and its data if Android reports a conflict.

The first chapter uses existing journal commands for decisions and recovery. The Pantheon’s listening state, petitions and camera are local to the session. Awaken it again after opening a world. Actions already recorded in the journal stay in the world. The first replay of an older large world can take minutes. A compatible local checkpoint can shorten subsequent loads. Portable journals still have finite limits. Private rolling worlds can continue across checkpoints and stay on this installation. Do not clear storage or uninstall to troubleshoot.

## Included with the release

- **Player Guide** opens offline in a browser. **Playable-worlds.zip** includes the two Android exports. Extract them and use **World → Import world backup as new slot**.
- **Android-gameplay.mp4**, **Android-unfolded.mp4** and **Desktop-Vulkan.mp4** show separately labeled captures. The qualification archive distinguishes controlled scenes, ordinary seeds and release checks.
- **Screenshots.zip**, **Qualification.zip**, the complete source archive, these notes, a release manifest and **SHA256SUMS.txt** accompany the signed APK.

## Limits of this chapter

The map is finite. Late populations and crowded battles can slow the game. The display may reduce fine detail under pressure. Not every world produces a rite or an alliance. The family and title views depend on available evidence. Workshop equipment does not yet provide a personal inventory. Persistent religions, deeper magic, full historical legacies and railways remain in development. The Android emulator runs x86_64 code with a separate QA signature. The production APK is ARM64. Physical Fold performance, battery use and sustained thermal behavior remain unmeasured.

**AETHERB0X · EIDOLITH · Shameless Abyss**
