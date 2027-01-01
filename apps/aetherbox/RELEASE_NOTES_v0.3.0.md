# AETHERB0X v0.3.0 · Living Worlds

**Build 4 · Android ARM64 · Android 8.0+ (API 26) · Vulkan**  
**Engine:** EIDOLITH v0.8.0 ETHELIA; unchanged engine and stock SDK.

## What’s new

- **A livelier bestiary.** Verdant Stags, Abyss Shoals, Crystal Grazers, and
  Cinder Shells have new procedural close-up sprites, with distinct younger
  or older appearances where supported. On ordinary maps, use **Land →
  Shale Step** for Crystal Grazer habitat and **Land → Cinderwash** for
  Cinder Shell habitat, then select the creature under **Life**.
- **A grove you can grow.** Rooted Sprouts remain stationary. Paused
  **Life → Awaken Grove** spends 40 vegetation from an eligible tile
  and matures the same grove. Guide Wildlife can move an eligible selected
  animal one tile when its habitat and destination allow it.
- **Clearer weather and water.** Drag Rain or Snow to aim a front. Native
  rain and drying brush drags, joined shoreline waves, and moving cascades
  make changes easier to see. Inspect can pan even with brush drag enabled.
- **Kingdoms are easier to read.** Paid building sites progress from
  foundation to completed housing. Fort damage has a visual cue. A harbor
  briefly shows provisions after a real delivery, not at departure. A new
  dispute can appear briefly on the normal map and disappears when peace returns.
- **Sound without choosing between score and effects.** Accepted game sounds
  can play over the live procedural score on the same Android audio track.
  The game’s sound level remains independent of the Android media volume.
- **Snapshots.** World tools can export a PNG map; the live inspector can
  export PNG portraits of individual creatures.

## Saves and verification

The regular world-creation fix from v0.2.1 is preserved. A world that
successfully uses Awaken Grove writes ABJ9; do not assume it can be reopened
on an older build. Keep a separate portable backup before updating.
Long-session rollover tests are not an enabled Android feature, and the limits
on normal world sizes have not increased.

Host tests exercised ordinary Life tools in generated worlds, exact save
replay in the tested scenarios, accepted weather and diplomacy actions, and
procedural audio mixing. Software Vulkan captures verified the new creature
sprites. The full six-milestone validation matrix and physical Fold
performance are not claimed for this release.
